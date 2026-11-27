pub mod registry; pub mod transcript; pub mod process; pub mod details; pub mod codex; pub mod limits; pub mod git;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent { Claude, Codex }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State { Busy, Waiting, Done, Unknown }

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    pub agent: Agent,
    pub pid: u32,
    pub cwd: String,
    pub project: String,
    /// Display name: the custom title when the session was renamed, otherwise the project.
    pub name: String,
    pub state: State,
    pub since_ms: u64,
    pub started_ms: u64,
}

/// Last path segment; for a worktree under `.claude\worktrees` the project that owns it.
pub fn project_name(cwd: &str) -> String {
    let p = cwd.replace('\\', "/");
    let mut p = p.trim_end_matches('/');
    if let Some(i) = p.find("/.claude/worktrees") {
        p = &p[..i];
    }
    match p.rsplit('/').next() {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => "?".to_string(),
    }
}

pub fn deck_state(status: &str, ends_with_question: bool) -> State {
    match status {
        // "shell": a shell command (a build, a test run) is running
        "busy" | "shell" => State::Busy,
        "waiting" => State::Waiting,
        "idle" if ends_with_question => State::Waiting,
        "idle" => State::Done,
        _ => State::Unknown,
    }
}

/// User home: USERPROFILE on Windows, HOME elsewhere.
pub fn home_dir() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    PathBuf::from(std::env::var_os(var).unwrap_or_default())
}

pub fn claude_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    home_dir().join(".claude")
}

pub struct ClaudeSource {
    dir: PathBuf,
    alive: fn(u32, &str) -> bool,
    last_good: HashMap<u32, registry::Record>,
    paths: HashMap<String, PathBuf>,
    tails: HashMap<String, (u64, transcript::Tail)>,
    customs: HashMap<String, String>,
    last: Vec<Session>,
    reader: Option<(String, PathBuf, details::DetailReader)>,
    subs: HashMap<PathBuf, details::DetailReader>,
    /// One reader per session for the context bar in the lists; main transcript only.
    contexts: HashMap<String, details::DetailReader>,
    /// Failed transcript lookups and file-based window sizes, remembered for `RETRY` so a tick does not rescan the disk per session.
    missing: HashMap<String, Instant>,
    windows: HashMap<String, (Instant, Option<u64>)>,
}

const RETRY: Duration = Duration::from_secs(5);

impl ClaudeSource {
    pub fn new(claude_dir: PathBuf, alive: fn(pid: u32, proc_start: &str) -> bool) -> Self {
        Self { dir: claude_dir, alive, last_good: HashMap::new(), paths: HashMap::new(), tails: HashMap::new(), customs: HashMap::new(), last: Vec::new(), reader: None, subs: HashMap::new(), contexts: HashMap::new(), missing: HashMap::new(), windows: HashMap::new() }
    }

    /// Numbers for one session; the reader is kept for the last asked id and restarts for another.
    pub fn details(&mut self, session_id: &str) -> Option<details::Details> {
        if self.reader.as_ref().is_none_or(|(id, ..)| id != session_id) {
            self.reader = None;
            self.subs.clear();
            let path = transcript::find(&self.dir, session_id)?;
            self.reader = Some((session_id.to_string(), path.clone(), details::DetailReader::new(path)));
        }
        let (_, path, reader) = self.reader.as_mut()?;
        let mut d = reader.refresh().clone();
        // Subagent usage lives in <session id>/subagents/agent-*.jsonl; it adds tokens only (model and context stay the main thread's).
        if let Ok(rd) = std::fs::read_dir(path.with_extension("").join("subagents")) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if !(n.starts_with("agent-") && n.ends_with(".jsonl")) { continue }
                let p = e.path();
                let s = self.subs.entry(p.clone()).or_insert_with(|| details::DetailReader::new(p)).refresh();
                d.input_tokens += s.input_tokens;
                d.output_tokens += s.output_tokens;
            }
        }
        d.context_window = details::window_for(&self.dir, session_id, d.context_tokens);
        Some(d)
    }

    /// Context numbers of one session, read incrementally (new bytes only); `None` while the transcript is not found.
    pub fn context(&mut self, session_id: &str) -> Option<details::Details> { self.context_at(session_id, Instant::now()) }

    fn context_at(&mut self, session_id: &str, now: Instant) -> Option<details::Details> {
        if !self.contexts.contains_key(session_id) {
            if self.missing.get(session_id).is_some_and(|t| now.saturating_duration_since(*t) < RETRY) { return None }
            let Some(path) = transcript::find(&self.dir, session_id) else { self.missing.insert(session_id.to_string(), now); return None };
            self.missing.remove(session_id);
            self.contexts.insert(session_id.to_string(), details::DetailReader::new(path));
        }
        let mut d = self.contexts.get_mut(session_id)?.refresh().clone();
        let file = match self.windows.get(session_id) {
            Some((t, w)) if now.saturating_duration_since(*t) < RETRY => *w,
            _ => { let w = details::window_file(&self.dir, session_id); self.windows.insert(session_id.to_string(), (now, w)); w }
        };
        d.context_window = file.unwrap_or(if d.context_tokens > 200_000 { 1_000_000 } else { 200_000 });
        Some(d)
    }

    pub fn keep_contexts(&mut self, ids: &[&str]) {
        self.contexts.retain(|id, _| ids.contains(&id.as_str()));
        self.missing.retain(|id, _| ids.contains(&id.as_str()));
        self.windows.retain(|id, _| ids.contains(&id.as_str()));
    }

    pub fn scan(&mut self) -> Vec<Session> {
        let mut seen = Vec::new();
        let mut out = Vec::new();
        // An unreadable directory says nothing about the sessions: keep the previous result.
        let Ok(rd) = std::fs::read_dir(self.dir.join("sessions")) else { return self.last.clone() };
        let entries = rd.flatten().collect::<Vec<_>>();
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".json") else { continue };
            if stem.is_empty() || !stem.bytes().all(|b| b.is_ascii_digit()) { continue }
            let Ok(file_pid) = stem.parse::<u32>() else { continue };
            // Only a missing file removes the session; any other read error or bad content keeps the last good record.
            let bytes = match std::fs::read(e.path()) {
                Ok(b) => b,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => Vec::new(),
            };
            if let Some(r) = registry::parse(&String::from_utf8_lossy(&bytes)) {
                self.last_good.insert(file_pid, r);
            }
            seen.push(file_pid);
            let Some(r) = self.last_good.get(&file_pid).cloned() else { continue };
            if !matches!(r.entrypoint.as_str(), "cli" | "claude-desktop" | "claude-vscode") { continue }
            if !(self.alive)(r.pid, &r.proc_start) { continue }
            let question = self.tail(&r.session_id) && r.status == "idle";
            let project = project_name(&r.cwd);
            out.push(Session {
                state: deck_state(&r.status, question),
                name: self.customs.get(&r.session_id).cloned().unwrap_or_else(|| project.clone()),
                project,
                since_ms: r.status_updated_at.or(r.started_at).unwrap_or(0),
                started_ms: r.started_at.unwrap_or(0),
                id: r.session_id,
                agent: Agent::Claude,
                pid: r.pid,
                cwd: r.cwd,
            });
        }
        self.last_good.retain(|pid, _| seen.contains(pid));
        let ids: Vec<&String> = out.iter().map(|s| &s.id).collect();
        self.paths.retain(|id, _| ids.contains(&id));
        self.tails.retain(|id, _| ids.contains(&id));
        self.customs.retain(|id, _| ids.contains(&id));
        out.sort_by_key(|s| s.pid);
        self.last = out.clone();
        out
    }

    /// Last line of the last answer, from the tail `scan` keeps.
    pub fn last_line(&self, session_id: &str) -> Option<String> { self.tails.get(session_id)?.1.last_line.clone() }

    /// Reads the tail when the transcript changed; remembers a custom title, and reports whether the last answer is a question.
    fn tail(&mut self, id: &str) -> bool {
        if !self.paths.get(id).is_some_and(|p| p.exists()) {
            match transcript::find(&self.dir, id) {
                Some(p) => { self.paths.insert(id.to_string(), p); }
                None => { self.paths.remove(id); return false }
            }
        }
        let path = &self.paths[id];
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if self.tails.get(id).is_none_or(|(l, _)| *l != len) {
            // The first time a session is seen, look further back for an old rename.
            let first = !self.tails.contains_key(id);
            let Some(t) = transcript::read_tail(path, first) else { return false };
            if let Some(c) = &t.custom { self.customs.insert(id.to_string(), c.clone()); }
            self.tails.insert(id.to_string(), (len, t));
        }
        self.tails[id].1.question
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use process::{creation_filetime, is_live_claude};
    use registry::parse;
    use std::path::Path;
    use transcript::{read_tail, tail_facts, Tail};

    #[test] fn context_remembers_missing_transcript() {
        let dir = std::env::temp_dir().join(format!("kaido-test-ctx-{}", std::process::id()));
        let proj = dir.join("projects").join("p");
        std::fs::create_dir_all(&proj).unwrap();
        let mut s = ClaudeSource::new(dir.clone(), |_, _| false);
        let t0 = Instant::now();
        assert!(s.context_at("abc", t0).is_none());
        std::fs::write(proj.join("abc.jsonl"), "").unwrap();
        assert!(s.context_at("abc", t0 + Duration::from_secs(2)).is_none(), "retry only after RETRY");
        assert!(s.context_at("abc", t0 + Duration::from_secs(6)).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test] fn states() {
        assert_eq!(deck_state("busy", false), State::Busy);
        assert_eq!(deck_state("shell", true), State::Busy);
        assert_eq!(deck_state("waiting", false), State::Waiting);
        assert_eq!(deck_state("idle", false), State::Done);
        assert_eq!(deck_state("idle", true), State::Waiting);
        assert_eq!(deck_state("whatever", true), State::Unknown);
    }
    #[test] fn project_names() {
        assert_eq!(project_name(r"C:\Users\alex\work\personal\kaido"), "kaido");
        assert_eq!(project_name(r"C:\Users\alex\work\personal\kaido\"), "kaido");
        assert_eq!(project_name("C:/Users/alex/work/clients/acme/acme-shop"), "acme-shop");
        assert_eq!(project_name(r"C:\Users\alex\work\personal\kaido\.claude\worktrees\fix-x"), "kaido");
        assert_eq!(project_name(r"C:\Users\alex"), "alex");
        assert_eq!(project_name(r"C:\"), "C:");
        assert_eq!(project_name(""), "?");
    }
    #[test] fn registry_parse() {
        let ok = r#"{"pid":984,"sessionId":"01a1c53e-678f-7460-85fa-a7a94f8a9d80","cwd":"C:\\x\\kaido","procStart":"134387961630782863","entrypoint":"cli","status":"busy","statusUpdatedAt":1794318960634,"startedAt":1794318000000}"#;
        let r = parse(ok).unwrap();
        assert_eq!((r.pid, r.status.as_str(), r.status_updated_at), (984, "busy", Some(1794318960634)));
        assert!(parse(&format!("\u{feff}{ok}")).is_some());
        assert!(parse(r#"{"pid":984,"cwd":"C:\\x"}"#).is_none());
        assert!(parse(r#"{"pid":984,"sessionId":"not-a-uuid","cwd":"C:\\x","procStart":"1"}"#).is_none());
        assert!(parse("{\"pid\":98").is_none());
    }
    #[test] fn tail_question_and_title() {
        let lines = [
            r#"{"type":"ai-title","aiTitle":"Deck driver"}"#,
            r#"{"type":"assistant","isSidechain":true,"message":{"id":"s","stop_reason":"end_turn","content":[{"type":"text","text":"Sub?"}]}}"#,
            r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"Done.\n\nShall I run the tests?**"}]}}"#,
        ];
        assert_eq!(tail_facts(lines.iter().copied()), Tail { question: true, title: Some("Deck driver".into()), custom: None, last_line: Some("Shall I run the tests?**".into()) });
        let answered = lines.iter().copied().chain([r#"{"type":"user","message":{"content":"yes"}}"#]);
        assert!(!tail_facts(answered).question);
        let statement = [r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"All done."}]}}"#];
        assert!(!tail_facts(statement.iter().copied()).question);
        let tool = [r#"{"type":"assistant","message":{"id":"a","stop_reason":"tool_use","content":[{"type":"text","text":"Why?"}]}}"#];
        assert!(!tail_facts(tool.iter().copied()).question);
    }

    #[test] fn tail_picks_up_the_last_custom_title() {
        let lines = [
            r#"{"type":"custom-title","customTitle":"first","sessionId":"x"}"#,
            r#"{"type":"custom-title","customTitle":"  Deck work  ","sessionId":"x"}"#,
        ];
        assert_eq!(tail_facts(lines.iter().copied()).custom.as_deref(), Some("Deck work"));
        let cleared = lines.iter().copied().chain([r#"{"type":"custom-title","customTitle":" ","sessionId":"x"}"#]);
        assert_eq!(tail_facts(cleared).custom, None);
        let long = format!(r#"{{"type":"custom-title","customTitle":"{}"}}"#, "x".repeat(300));
        assert_eq!(tail_facts([long.as_str()].into_iter()).custom.unwrap().len(), 240);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kaido-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test] fn read_tail_survives_big_file_and_broken_lines() {
        let d = temp("tail");
        let f = d.join("t.jsonl");
        let reply = r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"Ready?"}]}}"#;
        let mut data = "x".repeat(3 * 1024 * 1024);
        data.push('\n');
        data.push_str(reply);
        data.push_str("\n{\"type\":\"assistant\",\"mess");
        std::fs::write(&f, data).unwrap();
        let t = read_tail(&f, false).unwrap();
        assert!(t.question);
        // A title followed by more than 64 KB of assistant lines is still found when asked for.
        let title = r#"{"type":"ai-title","aiTitle":"Old title"}"#;
        let filler = format!("{}\n", reply).repeat(1000);
        std::fs::write(&f, format!("{title}\n{filler}")).unwrap();
        assert_eq!(read_tail(&f, true).unwrap().title.as_deref(), Some("Old title"));
        assert_eq!(read_tail(&f, false).unwrap().title, None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    const U1: &str = "00000000-0000-4000-8000-000000000001";
    const U2: &str = "00000000-0000-4000-8000-000000000002";

    fn reg(d: &Path, pid: u32, uuid: &str, entry: &str, status: &str) {
        let j = format!(r#"{{"pid":{pid},"sessionId":"{uuid}","cwd":"C:\\w\\proj{pid}","procStart":"1","entrypoint":"{entry}","status":"{status}","statusUpdatedAt":5,"startedAt":3}}"#);
        std::fs::write(d.join("sessions").join(format!("{pid}.json")), j).unwrap();
    }

    #[test] fn scan_rules() {
        let d = temp("scan");
        std::fs::create_dir_all(d.join("sessions")).unwrap();
        std::fs::create_dir_all(d.join("projects").join("some-proj")).unwrap();
        std::fs::write(d.join("projects").join("some-proj").join(format!("{U2}.jsonl")),
            r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"Continue?"}]}}"#).unwrap();
        reg(&d, 100, U1, "cli", "busy");
        reg(&d, 200, U2, "cli", "idle");
        reg(&d, 300, "00000000-0000-4000-8000-000000000003", "sdk", "busy");
        std::fs::write(d.join("sessions").join("100.abc.key"), "k").unwrap();
        reg(&d, 400, "00000000-0000-4000-8000-000000000004", "cli", "busy");
        reg(&d, 500, "00000000-0000-4000-8000-000000000005", "claude-vscode", "busy");
        let mut src = ClaudeSource::new(d.clone(), |pid, _| pid != 400);
        let s = src.scan();
        assert_eq!(s.len(), 3);
        assert_eq!((s[0].pid, s[0].state, s[0].project.as_str()), (100, State::Busy, "proj100"));
        assert_eq!((s[1].pid, s[1].state, s[1].project.as_str()), (200, State::Waiting, "proj200"));
        assert_eq!(s[2].pid, 500);
        std::fs::write(d.join("sessions").join("100.json"), "{").unwrap();
        let s = src.scan();
        assert_eq!(s.len(), 3);
        assert_eq!((s[0].pid, s[0].state), (100, State::Busy));
        std::fs::remove_file(d.join("sessions").join("100.json")).unwrap();
        let s = src.scan();
        assert!(s.iter().all(|x| x.pid != 100));
        // The sessions directory becomes unreadable (here: replaced by a file): keep the previous result.
        std::fs::remove_dir_all(d.join("sessions")).unwrap();
        std::fs::write(d.join("sessions"), "x").unwrap();
        assert_eq!(src.scan(), s);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn source_gives_the_last_line() {
        let d = temp("lastline");
        std::fs::create_dir_all(d.join("sessions")).unwrap();
        std::fs::create_dir_all(d.join("projects").join("p")).unwrap();
        std::fs::write(d.join("projects").join("p").join(format!("{U1}.jsonl")),
            r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"Ready.\nPush now?"}]}}"#).unwrap();
        reg(&d, 100, U1, "cli", "idle");
        let mut src = ClaudeSource::new(d.clone(), |_, _| true);
        assert_eq!(src.last_line(U1), None);
        src.scan();
        assert_eq!(src.last_line(U1).as_deref(), Some("Push now?"));
        assert_eq!(src.last_line(U2), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn custom_name_shows_and_sticks() {
        let d = temp("custom");
        std::fs::create_dir_all(d.join("sessions")).unwrap();
        let p = d.join("projects").join("p");
        std::fs::create_dir_all(&p).unwrap();
        let reply = r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"Ready."}]}}"#;
        let f = p.join(format!("{U1}.jsonl"));
        // The rename is further back than the 64 KB tail.
        std::fs::write(&f, format!("{}
{}", r#"{"type":"custom-title","customTitle":"My rename","sessionId":"x"}"#, format!("{reply}
").repeat(1000))).unwrap();
        reg(&d, 100, U1, "cli", "busy");
        reg(&d, 200, U2, "cli", "busy");
        let mut src = ClaudeSource::new(d.clone(), |_, _| true);
        let s = src.scan();
        assert_eq!((s[0].name.as_str(), s[0].project.as_str()), ("My rename", "proj100"));
        assert_eq!((s[1].name.as_str(), s[1].project.as_str()), ("proj200", "proj200"));
        // The transcript grows; the normal tail no longer holds the rename, the name stays.
        let mut file = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        std::io::Write::write_all(&mut file, format!("{reply}
").as_bytes()).unwrap();
        assert_eq!(src.scan()[0].name, "My rename");
        // A newer rename replaces it.
        std::io::Write::write_all(&mut file, b"{\"type\":\"custom-title\",\"customTitle\":\"Newer\"}
").unwrap();
        assert_eq!(src.scan()[0].name, "Newer");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[cfg(windows)]
    #[test] fn own_process_has_creation_time() {
        assert!(creation_filetime(std::process::id()).unwrap() > 130_000_000_000_000_000);
        assert!(!is_live_claude(std::process::id(), "1"));
        assert!(!is_live_claude(4_000_000, "134387961630782863"));
    }
}
