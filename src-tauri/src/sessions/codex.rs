use super::details::Details;
use super::transcript::ends_with_question;
use super::{project_name, Agent, Session, State};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const GRACE_MS: u64 = 5000;
/// A finished chat in the Codex app that long without a new task leaves Kaido (the app keeps every chat open; Tim, 27 November).
const IDLE_APP_MS: u64 = 30 * 60_000;

pub fn codex_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CODEX_HOME").filter(|d| !d.is_empty()) { return PathBuf::from(d) }
    super::home_dir().join(".codex")
}

/// A Codex thread is no process: a stable fake pid for the deck, with bit 31 set so it never meets a real one.
pub fn session_key(thread_id: &str) -> u32 {
    let h = thread_id.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    (h & 0x7FFF_FFFF) | 0x8000_0000
}

/// "2026-11-10T16:12:00.239Z" -> epoch ms. Only this format (UTC, 'Z', optional fraction).
pub fn iso_ms(s: &str) -> Option<u64> {
    let s = s.strip_suffix('Z')?;
    let (dt, frac) = s.split_once('.').unwrap_or((s, ""));
    if !frac.bytes().all(|b| b.is_ascii_digit()) { return None }
    let ms: i64 = format!("{:0<3}", &frac[..frac.len().min(3)]).parse().ok()?;
    let (date, time) = dt.split_once('T')?;
    let n = |p: &str, sep: char| -> Option<[i64; 3]> {
        let v: Vec<i64> = p.split(sep).map(|x| if x.len() == 2 || x.len() == 4 { x.parse().ok() } else { None }).collect::<Option<_>>()?;
        v.try_into().ok()
    };
    let ([y, m, day], [h, mi, sec]) = (n(date, '-')?, n(time, ':')?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || h > 23 || mi > 59 || sec > 60 { return None }
    // Days since 1970-01-01 (civil-from-days algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from(((days * 24 + h) * 60 + mi) * 60_000 + sec * 1000 + ms).ok()
}

fn sorted_names(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort_by(|a, b| b.cmp(a));
    v
}

/// The rollout lives in sessions\yyyy\mm\dd\rollout-<time>-<id>.jsonl; newest days first.
// shortcut: a thread without rollout rescans the day folders on every scan; cache negative results if that ever shows.
pub fn find_rollout(codex_dir: &Path, thread_id: &str) -> Option<PathBuf> {
    let suffix = format!("-{thread_id}.jsonl");
    sorted_names(&codex_dir.join("sessions")).iter()
        .flat_map(|y| sorted_names(y)).flat_map(|m| sorted_names(&m)).flat_map(|d| sorted_names(&d))
        .find(|f| f.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&suffix)))
}

fn strip_verbatim(cwd: &str) -> &str { cwd.strip_prefix(r"\\?\").unwrap_or(cwd) }

fn first_meta(path: &Path) -> Option<Value> {
    let mut line = String::new();
    std::io::BufReader::new(std::fs::File::open(path).ok()?).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// (is terminal, tab title "<thread name> | <folder>"); None without a rollout.
pub fn focus_hint(codex_dir: &Path, thread_id: &str) -> Option<(bool, Option<String>)> {
    let meta = first_meta(&find_rollout(codex_dir, thread_id)?)?;
    let p = &meta["payload"];
    let terminal = p["originator"] == "codex-tui";
    let name = std::fs::read_to_string(codex_dir.join("session_index.jsonl")).ok().and_then(|t| {
        t.lines().filter(|l| l.contains(thread_id)).filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["id"] == thread_id).filter_map(|v| v["thread_name"].as_str().map(str::to_string)).filter(|n| !n.is_empty()).last()
    });
    let folder = strip_verbatim(p["cwd"].as_str().unwrap_or("")).split(['\\', '/']).filter(|s| !s.is_empty()).last().map(str::to_string);
    Some((terminal, name.zip(folder).map(|(n, f)| format!("{n} | {f}"))))
}

/// The originator of a thread's rollout (Mac: tells terminal, VS Code and the app apart).
#[cfg(target_os = "macos")]
pub fn originator(codex_dir: &Path, thread_id: &str) -> Option<String> {
    first_meta(&find_rollout(codex_dir, thread_id)?)?["payload"]["originator"].as_str().map(str::to_string)
}

#[derive(Default)]
struct Facts {
    originator: Option<String>,
    cwd: String,
    subagent: bool,
    state: Option<State>,
    since: Option<u64>,
    details: Details,
    last_line: Option<String>,
    /// (used percent, resets at in ms, measured at in ms)
    limit: Option<(u8, u64, u64)>,
}

/// Reads one rollout incrementally, like `DetailReader`: only new bytes, up to the last complete line.
struct Reader { path: PathBuf, offset: u64, facts: Facts }

impl Reader {
    fn new(path: PathBuf) -> Self { Self { path, offset: 0, facts: Facts::default() } }

    fn line(&mut self, line: &str) {
        // Rollout lines are big and mostly not ours: look before parsing.
        if !["session_meta", "turn_context", "task_started", "task_complete", "turn_aborted", "token_count"].iter().any(|k| line.contains(k)) { return }
        let Ok(e) = serde_json::from_str::<Value>(line) else { return };
        let (p, f) = (&e["payload"], &mut self.facts);
        let ts = e["timestamp"].as_str().and_then(iso_ms);
        match (e["type"].as_str(), p["type"].as_str()) {
            (Some("session_meta"), _) => {
                f.originator = p["originator"].as_str().map(str::to_string);
                f.cwd = strip_verbatim(p["cwd"].as_str().unwrap_or("")).to_string();
                f.subagent = p["thread_source"] == "subagent" || p["source"].get("subagent").is_some();
            }
            (Some("turn_context"), _) => {
                f.details.model = p["model"].as_str().map(str::to_string).or(f.details.model.take());
                f.details.effort = p["effort"].as_str().map(str::to_string).or(f.details.effort.take());
            }
            (Some("event_msg"), Some(kind @ ("task_started" | "task_complete" | "turn_aborted"))) => {
                f.state = Some(match kind {
                    "task_started" => State::Busy,
                    "task_complete" if p["last_agent_message"].as_str().is_some_and(ends_with_question) => State::Waiting,
                    _ => State::Done,
                });
                f.since = ts.or(f.since);
                f.last_line = if kind == "task_complete" { p["last_agent_message"].as_str().and_then(super::transcript::last_line) } else { None };
            }
            (Some("event_msg"), Some("token_count")) => {
                let n = |v: &Value| v.as_u64().unwrap_or(0);
                let info = &p["info"];
                if info.is_object() {
                    f.details.context_tokens = n(&info["last_token_usage"]["input_tokens"]);
                    f.details.context_window = n(&info["model_context_window"]);
                    f.details.input_tokens = n(&info["total_token_usage"]["input_tokens"]);
                    f.details.output_tokens = n(&info["total_token_usage"]["output_tokens"]);
                }
                // The weekly window (10080 min); primary when no window says so.
                let rl = &p["rate_limits"];
                let week = ["primary", "secondary"].iter().map(|k| &rl[k]).find(|w| w["window_minutes"] == 10080).unwrap_or(&rl["primary"]);
                if let Some(used) = week["used_percent"].as_f64() {
                    f.limit = Some((used.round().min(100.0) as u8, n(&week["resets_at"]) * 1000, ts.unwrap_or(0)));
                }
            }
            _ => {}
        }
    }

    fn refresh(&mut self) -> &Facts {
        let Ok(mut f) = std::fs::File::open(&self.path) else { return &self.facts };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < self.offset { self.offset = 0; self.facts = Facts::default(); }
        let mut buf = Vec::new();
        if f.seek(SeekFrom::Start(self.offset)).is_err() || (&mut f).take(len - self.offset).read_to_end(&mut buf).is_err() { return &self.facts }
        // A half-written last line waits for the next refresh.
        let Some(end) = buf.iter().rposition(|b| *b == b'\n') else { return &self.facts };
        self.offset += end as u64 + 1;
        for l in String::from_utf8_lossy(&buf[..end]).split('\n') { self.line(l.trim()); }
        &self.facts
    }
}

pub struct CodexSource {
    dir: PathBuf,
    /// Whether a lock file is held by a process (Codex leaves stale lock files behind; seen 10 November).
    held: fn(&Path) -> bool,
    rollouts: HashMap<String, PathBuf>,
    readers: HashMap<String, Reader>,
    /// Open sessions as last seen, with the `now_ms` of the last scan that saw their lock file.
    seen: HashMap<String, (Session, u64)>,
    last: Vec<Session>,
    limit: Option<(u8, u64, u64)>,
}

impl CodexSource {
    pub fn new(codex_dir: PathBuf, held: fn(&Path) -> bool) -> Self {
        Self { dir: codex_dir, held, rollouts: HashMap::new(), readers: HashMap::new(), seen: HashMap::new(), last: Vec::new(), limit: None }
    }

    /// Refreshes the reader of a thread (making it when the rollout exists) and keeps the newest limit reading.
    fn reader(&mut self, id: &str) -> Option<&Facts> {
        if !self.rollouts.get(id).is_some_and(|p| p.exists()) {
            let p = find_rollout(&self.dir, id)?;
            self.rollouts.insert(id.to_string(), p.clone());
            self.readers.insert(id.to_string(), Reader::new(p));
        }
        let facts = self.readers.get_mut(id)?.refresh();
        if let Some(l) = facts.limit.filter(|l| self.limit.is_none_or(|b| l.2 >= b.2)) { self.limit = Some(l); }
        Some(facts)
    }

    pub fn scan(&mut self, now_ms: u64) -> Vec<Session> {
        let locks = self.dir.join("thread-writer-locks");
        // A missing directory means no Codex (or no open sessions); an unreadable one says nothing: keep the previous result.
        // A missing directory reads as empty, so open sessions still get their grace time.
        let rd = match std::fs::read_dir(&locks) {
            Ok(rd) => Some(rd),
            Err(_) if locks.exists() => return self.last.clone(),
            Err(_) => None,
        };
        let mut present = Vec::new();
        for e in rd.into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".lock").filter(|i| !i.is_empty() && !name.starts_with('.')) else { continue };
            // A lock file nobody holds is left over from a closed session.
            if !(self.held)(&e.path()) { continue }
            present.push(id.to_string());
            let started_ms = e.metadata().and_then(|m| m.created()).ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            let Some(f) = self.reader(id) else { continue };
            // The Codex app counts on the Mac only; on Windows its chats stay off the board.
            let app_chat = cfg!(target_os = "macos") && f.originator.as_deref() == Some("Codex Desktop");
            let allowed = (matches!(f.originator.as_deref(), Some("codex-tui" | "codex_vscode")) || app_chat) && !f.subagent;
            let (state, since_ms) = (f.state.unwrap_or(State::Done), f.since.unwrap_or(started_ms));
            let idle_app_chat = app_chat && state == State::Done && now_ms.saturating_sub(since_ms) > IDLE_APP_MS;
            if !allowed || idle_app_chat { self.seen.remove(id); continue }
            let project = project_name(&f.cwd);
            let s = Session {
                id: id.to_string(), agent: Agent::Codex, pid: session_key(id), cwd: f.cwd.clone(), name: project.clone(), project,
                state, since_ms, started_ms,
            };
            self.seen.insert(id.to_string(), (s, now_ms));
        }
        self.seen.retain(|id, (_, at)| present.contains(id) || now_ms.saturating_sub(*at) <= GRACE_MS);
        self.readers.retain(|id, _| self.seen.contains_key(id) || present.contains(id));
        self.rollouts.retain(|id, _| self.readers.contains_key(id));
        let mut out: Vec<Session> = self.seen.values().map(|(s, _)| s.clone()).collect();
        out.sort_by(|a, b| (a.started_ms, &a.id).cmp(&(b.started_ms, &b.id)));
        self.last = out.clone();
        out
    }

    pub fn details(&mut self, thread_id: &str) -> Option<Details> { self.reader(thread_id).map(|f| f.details.clone()) }

    /// Last line of the last answer; none once a new task has started. Fresh after `scan`.
    pub fn last_line(&self, thread_id: &str) -> Option<String> { self.readers.get(thread_id)?.facts.last_line.clone() }

    /// (used percent, resets at in ms) of the newest reading.
    pub fn limit(&self) -> Option<(u8, u64)> { self.limit.map(|(p, r, _)| (p, r)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::io::Write;

    const T: &str = "019a0000-0000-7000-8000-000000000001";
    const V: &str = "019a0000-0000-7000-8000-000000000002";
    const E: &str = "019a0000-0000-7000-8000-000000000003";
    const S: &str = "019a0000-0000-7000-8000-000000000004";
    const N: &str = "019a0000-0000-7000-8000-000000000005";

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kaido-test-codex-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("thread-writer-locks")).unwrap();
        d
    }
    fn lock(d: &Path, id: &str) { std::fs::write(d.join("thread-writer-locks").join(format!("{id}.lock")), "").unwrap(); }
    fn rollout_path(d: &Path, id: &str) -> PathBuf {
        let dir = d.join("sessions").join("2026").join("11").join("10");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("rollout-2026-11-10T17-12-00-{id}.jsonl"))
    }
    fn text(lines: &[Value]) -> String { lines.iter().map(|l| format!("{l}\n")).collect() }
    fn rollout(d: &Path, id: &str, lines: &[Value]) { std::fs::write(rollout_path(d, id), text(lines)).unwrap(); }
    fn append(d: &Path, id: &str, s: &str) {
        write!(std::fs::OpenOptions::new().append(true).open(rollout_path(d, id)).unwrap(), "{s}").unwrap();
    }
    fn meta(originator: &str, cwd: &str, thread_source: &str) -> Value {
        json!({"timestamp":"2026-11-10T16:12:00.239Z","type":"session_meta","payload":{"id":"x","originator":originator,"cwd":cwd,"thread_source":thread_source}})
    }
    fn ev(ts: &str, payload: Value) -> Value { json!({"timestamp":ts,"type":"event_msg","payload":payload}) }
    fn tokens(ts: &str, total_in: u64, percent: u64) -> Value {
        ev(ts, json!({"type":"token_count",
            "info":{"last_token_usage":{"input_tokens":23210},"model_context_window":475000,"total_token_usage":{"input_tokens":total_in,"output_tokens":248}},
            "rate_limits":{"primary":{"used_percent":percent,"resets_at":1794557154}}}))
    }

    #[test] fn keys_and_times() {
        assert_eq!(session_key(T), session_key(T));
        assert_ne!(session_key(T), session_key(V));
        assert!(session_key(T) & 0x8000_0000 != 0 && session_key(V) & 0x8000_0000 != 0);
        assert_eq!(iso_ms("2026-11-10T16:12:00.239Z"), Some(1_794_327_120_239));
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("gisteren"), None);
    }

    #[test] fn scan_shows_only_tims_open_sessions() {
        let d = temp("scan");
        for (id, o, src) in [(T, "codex-tui", "user"), (V, "codex_vscode", "user"), (E, "codex_exec", "user"), (S, "codex-tui", "subagent")] {
            lock(&d, id);
            rollout(&d, id, &[meta(o, r"\\?\C:\w\kaido", src)]);
        }
        lock(&d, N);
        std::fs::write(d.join("thread-writer-locks").join(".coordination.lock"), "").unwrap();
        let mut src = CodexSource::new(d.clone(), |_| true);
        let got = src.scan(0);
        let mut ids: Vec<&str> = got.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, [T, V]);
        let t = got.iter().find(|s| s.id == T).unwrap();
        assert_eq!((t.agent, t.pid, t.cwd.as_str(), t.project.as_str(), t.name.as_str()), (Agent::Codex, session_key(T), r"C:\w\kaido", "kaido", "kaido"));
        rollout(&d, N, &[meta("codex-tui", r"C:\w\late", "user")]);
        assert_eq!(src.scan(10).len(), 3);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn state_follows_the_last_task_event() {
        let d = temp("state");
        lock(&d, T);
        let m = meta("codex-tui", r"C:\w\kaido", "user");
        let (a, b, c) = ("2026-11-10T16:13:00.000Z", "2026-11-10T16:14:00.000Z", "2026-11-10T16:15:00.000Z");
        rollout(&d, T, &[m, ev(a, json!({"type":"task_started"}))]);
        let mut src = CodexSource::new(d.clone(), |_| true);
        let s = src.scan(0);
        assert_eq!((s[0].state, s[0].since_ms), (State::Busy, iso_ms(a).unwrap()));
        append(&d, T, &text(&[ev(b, json!({"type":"task_complete","last_agent_message":"Klaar."}))]));
        assert_eq!(src.scan(0)[0].state, State::Done);
        append(&d, T, &text(&[ev(b, json!({"type":"task_started"})), ev(c, json!({"type":"task_complete","last_agent_message":"Zal ik pushen?"}))]));
        let s = src.scan(0);
        assert_eq!((s[0].state, s[0].since_ms), (State::Waiting, iso_ms(c).unwrap()));
        append(&d, T, &text(&[ev(b, json!({"type":"task_started"})), ev(c, json!({"type":"turn_aborted"}))]));
        assert_eq!(src.scan(0)[0].state, State::Done);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn codex_last_line_from_task_complete() {
        let d = temp("lastline");
        lock(&d, T);
        let (a, b) = ("2026-11-10T16:13:00.000Z", "2026-11-10T16:14:00.000Z");
        rollout(&d, T, &[meta("codex-tui", r"C:\w\kaido", "user"), ev(a, json!({"type":"task_complete","last_agent_message":"Klaar.\nZal ik pushen?"}))]);
        let mut src = CodexSource::new(d.clone(), |_| true);
        src.scan(0);
        assert_eq!(src.last_line(T).as_deref(), Some("Zal ik pushen?"));
        append(&d, T, &text(&[ev(b, json!({"type":"task_started"}))]));
        src.scan(1);
        assert_eq!(src.last_line(T), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn reads_only_new_lines_and_numbers() {
        let d = temp("numbers");
        lock(&d, T);
        let ts = "2026-11-10T16:13:00.000Z";
        let ctx = json!({"timestamp":ts,"type":"turn_context","payload":{"model":"gpt-6.1-sol","effort":"high"}});
        let line = tokens(ts, 50000, 7).to_string();
        let (head, tail) = line.split_at(line.len() / 2);
        rollout(&d, T, &[meta("codex-tui", r"C:\w\kaido", "user"), ctx]);
        append(&d, T, head);
        let mut src = CodexSource::new(d.clone(), |_| true);
        src.scan(0);
        // Nothing of the half-written line counts yet.
        let got = src.details(T).unwrap();
        assert_eq!((got.model.as_deref(), got.effort.as_deref(), got.input_tokens, src.limit()), (Some("gpt-6.1-sol"), Some("high"), 0, None));
        // Finish the line: only now it is read, once.
        append(&d, T, &format!("{tail}
"));
        let got = src.details(T).unwrap();
        assert_eq!((got.context_tokens, got.context_window, got.input_tokens, got.output_tokens), (23210, 475000, 50000, 248));
        assert_eq!(src.limit(), Some((7, 1_794_557_154_000)));
        assert_eq!(src.details(T).unwrap(), got);
        // No info, but a new limit: numbers stay, limit moves.
        append(&d, T, &format!("{}\n", ev("2026-11-10T16:14:00.000Z", json!({"type":"token_count","info":null,"rate_limits":{"primary":{"used_percent":9,"resets_at":1794557154}}}))));
        assert_eq!(src.details(T).unwrap(), got);
        assert_eq!(src.limit(), Some((9, 1_794_557_154_000)));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn grace_after_the_lock_disappears() {
        let d = temp("grace");
        lock(&d, T);
        rollout(&d, T, &[meta("codex-tui", r"C:\w\kaido", "user")]);
        let mut src = CodexSource::new(d.clone(), |_| true);
        assert_eq!(src.scan(1000).len(), 1);
        std::fs::remove_file(d.join("thread-writer-locks").join(format!("{T}.lock"))).unwrap();
        assert_eq!(src.scan(5900).len(), 1);
        assert_eq!(src.scan(6001).len(), 0);
        // the whole lock directory vanishing gets the same grace time
        lock(&d, T);
        assert_eq!(src.scan(10_000).len(), 1);
        std::fs::remove_dir_all(d.join("thread-writer-locks")).unwrap();
        assert_eq!(src.scan(14_000).len(), 1);
        assert_eq!(src.scan(15_001).len(), 0);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn a_lock_nobody_holds_is_a_closed_session() {
        let d = temp("stale");
        lock(&d, T);
        rollout(&d, T, &[meta("codex-tui", r"C:\w\kaido", "user")]);
        let mut src = CodexSource::new(d.clone(), |_| false);
        assert!(src.scan(1000).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test] fn idle_app_chat_hides_until_the_next_task() {
        let d = temp("idle");
        lock(&d, T);
        let a = "2026-11-10T16:00:00.000Z";
        let at = iso_ms(a).unwrap();
        rollout(&d, T, &[meta("Codex Desktop", "/w/kaido", "user"), ev(a, json!({"type":"task_complete","last_agent_message":"Klaar."}))]);
        let mut src = CodexSource::new(d.clone(), |_| true);
        assert_eq!(src.scan(at + IDLE_APP_MS).len(), 1);
        assert_eq!(src.scan(at + IDLE_APP_MS + 1).len(), 0);
        // typing in the chat again starts a task: back at once
        append(&d, T, &text(&[ev("2026-11-10T17:00:00.000Z", json!({"type":"task_started"}))]));
        assert_eq!(src.scan(at + IDLE_APP_MS + 60_000).len(), 1);
        // a question to Tim stays however long it waits; a terminal session is not an app chat
        append(&d, T, &text(&[ev(a, json!({"type":"task_complete","last_agent_message":"Zal ik pushen?"}))]));
        assert_eq!(src.scan(at + 10 * IDLE_APP_MS).len(), 1);
        rollout(&d, T, &[meta("codex-tui", "/w/kaido", "user"), ev(a, json!({"type":"task_complete","last_agent_message":"Klaar."}))]);
        assert_eq!(CodexSource::new(d.clone(), |_| true).scan(at + 10 * IDLE_APP_MS).len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test] fn codex_desktop_counts() {
        let d = temp("desktop");
        lock(&d, T);
        rollout(&d, T, &[meta("Codex Desktop", "/w/kaido", "user")]);
        let mut src = CodexSource::new(d.clone(), |_| true);
        assert_eq!(src.scan(1000).len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(windows)]
    #[test] fn held_means_another_handle_is_open() {
        let d = temp("held");
        let f = d.join("x.lock");
        let open = std::fs::File::create(&f).unwrap();
        assert!(crate::sessions::process::is_held(&f));
        drop(open);
        assert!(!crate::sessions::process::is_held(&f));
        assert!(!crate::sessions::process::is_held(&d.join("missing.lock")));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn missing_codex_dir_is_empty() {
        let mut src = CodexSource::new(std::env::temp_dir().join(format!("kaido-test-codex-missing-{}", std::process::id())), |_| true);
        assert!(src.scan(0).is_empty());
        assert_eq!(src.limit(), None);
        assert!(src.details("x").is_none());
    }

    #[test] fn focus_hint_rules() {
        let d = temp("focus");
        lock(&d, T);
        rollout(&d, T, &[meta("codex-tui", r"\\?\C:\Users\alex", "user")]);
        rollout(&d, V, &[meta("codex_vscode", r"\\?\C:\Users\alex\work\personal\kaido", "user")]);
        std::fs::write(d.join("session_index.jsonl"), text(&[
            json!({"id":T,"thread_name":"Old"}), json!({"id":V,"thread_name":""}), json!({"id":T,"thread_name":"Fix it"}),
        ])).unwrap();
        assert_eq!(focus_hint(&d, T), Some((true, Some("Fix it | alex".to_string()))));
        assert_eq!(focus_hint(&d, V), Some((false, None)));
        assert_eq!(focus_hint(&d, "unknown"), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
