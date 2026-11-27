use serde_json::Value;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub context_tokens: u64,
    pub context_window: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Reads a transcript incrementally: only the bytes added since the last refresh, up to the last complete line.
pub struct DetailReader {
    path: PathBuf,
    offset: u64,
    seen: HashSet<String>,
    details: Details,
}

fn num(v: &Value, key: &str) -> u64 { v.get(key).and_then(Value::as_u64).unwrap_or(0) }

impl DetailReader {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0, seen: HashSet::new(), details: Details::default() }
    }

    fn reset(&mut self) {
        self.offset = 0;
        self.seen.clear();
        self.details = Details::default();
    }

    fn line(&mut self, line: &str) {
        // Most lines are big and not ours: look before parsing.
        if !line.contains("\"type\":\"assistant\"") { return }
        let Ok(e) = serde_json::from_str::<Value>(line) else { return };
        if e["type"] != "assistant" { return }
        let m = &e["message"];
        // Placeholder answers (API errors, usage limit) carry no real model or usage.
        if m["model"] == "<synthetic>" { return }
        let usage = &m["usage"];
        let input = num(usage, "input_tokens") + num(usage, "cache_creation_input_tokens") + num(usage, "cache_read_input_tokens");
        let id = m.get("id").and_then(Value::as_str).filter(|s| !s.is_empty());
        if id.is_none_or(|id| self.seen.insert(id.to_string())) {
            self.details.input_tokens += input;
            self.details.output_tokens += num(usage, "output_tokens");
        }
        let main = !e.get("isSidechain").is_some_and(|v| !v.is_null() && v != false)
            && e.get("agentId").is_none_or(|v| v.is_null() || v == "");
        if main {
            self.details.model = m.get("model").and_then(Value::as_str).map(str::to_string).or(self.details.model.take());
            let effort = e.get("effort").and_then(Value::as_str).or(e.get("perTurnEffort").and_then(Value::as_str));
            self.details.effort = effort.map(str::to_string).or(self.details.effort.take());
            self.details.context_tokens = input;
        }
    }

    pub fn refresh(&mut self) -> &Details {
        let Ok(mut f) = std::fs::File::open(&self.path) else { return &self.details };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < self.offset { self.reset(); }
        let mut buf = Vec::new();
        if f.seek(SeekFrom::Start(self.offset)).is_err() || (&mut f).take(len - self.offset).read_to_end(&mut buf).is_err() { return &self.details }
        // A half-written last line waits for the next refresh.
        let Some(end) = buf.iter().rposition(|b| *b == b'\n') else { return &self.details };
        self.offset += end as u64 + 1;
        for l in String::from_utf8_lossy(&buf[..end]).split('\n') { self.line(l.trim()); }
        &self.details
    }
}

/// "claude-opus-5-5" -> "Opus 5.5"; anything else comes back unchanged.
pub fn model_label(model: &str) -> String {
    let Some(rest) = model.strip_prefix("claude-") else { return model.to_string() };
    let rest = match rest.rsplit_once('-') {
        Some((head, d)) if d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => rest,
    };
    let mut parts = rest.split('-');
    let name = parts.next().unwrap_or("");
    let nums: Vec<&str> = parts.collect();
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic())
        && !nums.is_empty() && nums.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !ok { return model.to_string() }
    let mut c = name.chars();
    let first = c.next().unwrap().to_ascii_uppercase();
    format!("{first}{} {}", c.as_str(), nums.join("."))
}

pub fn tokens_label(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{}k", n / 1000),
        _ => { let t = n / 100_000; format!("{}.{}M", t / 10, t % 10) }
    }
}

pub fn effort_blocks(effort: &str) -> u8 {
    match effort { "low" => 1, "medium" => 2, "high" => 3, "xhigh" | "max" => 4, _ => 0 }
}

/// The context window size an optional hook wrote for this session, if any.
pub fn window_file(claude_dir: &Path, session_id: &str) -> Option<u64> {
    std::fs::read_to_string(claude_dir.join("overseer").join("context").join(format!("{session_id}.json"))).ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        .map(|v| num(&v, "window")).filter(|w| *w > 0)
}

pub fn window_for(claude_dir: &Path, session_id: &str, tokens: u64) -> u64 {
    window_file(claude_dir, session_id).unwrap_or(if tokens > 200_000 { 1_000_000 } else { 200_000 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::ClaudeSource;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kaido-test-details-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test] fn labels() {
        assert_eq!(model_label("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(model_label("claude-fable-5-2"), "Fable 5.2");
        assert_eq!(model_label("claude-haiku-5-5-20261001"), "Haiku 5.5");
        assert_eq!(model_label("gpt-6.1-sol"), "gpt-6.1-sol");
        assert_eq!(tokens_label(850), "850");
        assert_eq!(tokens_label(124_000), "124k");
        assert_eq!(tokens_label(999_999), "999k");
        assert_eq!(tokens_label(1_240_000), "1.2M");
        assert_eq!((effort_blocks("low"), effort_blocks("medium"), effort_blocks("high"), effort_blocks("xhigh"), effort_blocks("max"), effort_blocks("?")), (1, 2, 3, 4, 4, 0));
    }

    #[test] fn reads_usage_once_per_message_and_only_new_lines() {
        let d = temp("usage");
        let f = d.join("t.jsonl");
        let l1 = r#"{"type":"assistant","isSidechain":false,"effort":"high","message":{"id":"a","model":"claude-opus-5-5","usage":{"input_tokens":10,"cache_creation_input_tokens":20,"cache_read_input_tokens":70,"output_tokens":5}}}"#;
        let l3 = r#"{"type":"assistant","isSidechain":true,"message":{"id":"s","model":"claude-haiku-5-5","usage":{"input_tokens":1000,"output_tokens":100}}}"#;
        let l4 = r#"{"type":"assistant","isSidechain":false,"perTurnEffort":"low","message":{"id":"b","model":"claude-opus-5-5","usage":{"input_tokens":200,"output_tokens":7}}}"#;
        let (head, tail) = l4.split_at(30);
        std::fs::write(&f, format!("{l1}\n{l1}\n{l3}\n{head}")).unwrap();
        let mut r = DetailReader::new(f.clone());
        let got = r.refresh().clone();
        assert_eq!((got.input_tokens, got.output_tokens, got.context_tokens), (1100, 105, 100));
        assert_eq!((got.model.as_deref(), got.effort.as_deref()), (Some("claude-opus-5-5"), Some("high")));
        let mut file = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        write!(file, "{tail}\n").unwrap();
        let got = r.refresh().clone();
        assert_eq!((got.input_tokens, got.output_tokens, got.context_tokens), (1300, 112, 200));
        assert_eq!(got.effort.as_deref(), Some("low"));
        assert_eq!(r.refresh(), &got);
        let synthetic = r#"{"type":"assistant","message":{"id":"z","model":"<synthetic>","usage":{"input_tokens":0,"output_tokens":0}}}"#;
        write!(file, "{synthetic}\n").unwrap();
        assert_eq!(r.refresh(), &got);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn window_rules() {
        let d = temp("window");
        assert_eq!((window_for(&d, "x", 150_000), window_for(&d, "x", 250_000)), (200_000, 1_000_000));
        let dir = d.join("overseer").join("context");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.json"), r#"{"window":1000000,"tokens":1}"#).unwrap();
        assert_eq!(window_for(&d, "x", 150_000), 1_000_000);
        std::fs::write(dir.join("x.json"), "{broken").unwrap();
        assert_eq!((window_for(&d, "x", 150_000), window_for(&d, "x", 250_000)), (200_000, 1_000_000));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn details_include_subagent_files() {
        let d = temp("subs");
        let p = d.join("projects").join("p");
        std::fs::create_dir_all(&p).unwrap();
        let line = |id: &str, n: u32| format!(r#"{{"type":"assistant","isSidechain":true,"message":{{"id":"{id}","model":"claude-haiku-5-5","usage":{{"input_tokens":{n},"output_tokens":2}}}}}}"#) + "\n";
        std::fs::write(p.join("A.jsonl"), r#"{"type":"assistant","message":{"id":"m","model":"claude-opus-5-5","usage":{"input_tokens":100,"output_tokens":1}}}"#.to_string() + "\n").unwrap();
        let mut src = ClaudeSource::new(d.clone(), |_, _| true);
        assert_eq!(src.details("A").unwrap().input_tokens, 100);
        let subs = p.join("A").join("subagents");
        std::fs::create_dir_all(&subs).unwrap();
        std::fs::write(subs.join("agent-x.jsonl"), line("s1", 1000) + &line("s1", 1000)).unwrap();
        std::fs::write(subs.join("notes.txt"), "ignored").unwrap();
        let a = src.details("A").unwrap();
        assert_eq!((a.input_tokens, a.output_tokens, a.context_tokens, a.model.as_deref()), (1100, 3, 100, Some("claude-opus-5-5")));
        std::fs::write(subs.join("agent-y.jsonl"), line("s2", 50)).unwrap();
        let mut f = std::fs::OpenOptions::new().append(true).open(subs.join("agent-x.jsonl")).unwrap();
        write!(f, "{}", line("s3", 10)).unwrap();
        let a = src.details("A").unwrap();
        assert_eq!((a.input_tokens, a.output_tokens), (1160, 7));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn context_percent_per_session() {
        let d = temp("context");
        let p = d.join("projects").join("p");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("A.jsonl"), r#"{"type":"assistant","message":{"id":"a","model":"claude-opus-5-5","usage":{"input_tokens":82000,"output_tokens":1}}}"#.to_string() + "
").unwrap();
        let mut src = ClaudeSource::new(d.clone(), |_, _| true);
        let a = src.context("A").unwrap();
        assert_eq!((a.context_tokens, a.context_window), (82_000, 200_000));
        assert!(src.context("missing").is_none());
        src.keep_contexts(&[]);
        assert!(src.contexts.is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn source_details_follow_the_session_id() {
        let d = temp("source");
        let p = d.join("projects").join("p");
        std::fs::create_dir_all(&p).unwrap();
        let line = |id: &str, n: u32| format!(r#"{{"type":"assistant","message":{{"id":"{id}","model":"claude-opus-5-5","usage":{{"input_tokens":{n},"output_tokens":1}}}}}}"#) + "\n";
        std::fs::write(p.join("A.jsonl"), line("a", 100)).unwrap();
        std::fs::write(p.join("B.jsonl"), line("b", 300_000)).unwrap();
        let mut src = ClaudeSource::new(d.clone(), |_, _| true);
        let a = src.details("A").unwrap();
        assert_eq!((a.input_tokens, a.context_window), (100, 200_000));
        let b = src.details("B").unwrap();
        assert_eq!((b.input_tokens, b.context_window), (300_000, 1_000_000));
        assert_eq!(src.details("A").unwrap().input_tokens, 100);
        assert!(src.details("missing").is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
