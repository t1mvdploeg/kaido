use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Default, Debug, PartialEq)]
pub struct Tail { pub question: bool, pub title: Option<String>, pub custom: Option<String>, pub last_line: Option<String> }

/// Last non-empty line, trimmed, at most 240 characters.
pub fn last_line(text: &str) -> Option<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).last().map(|l| l.chars().take(240).collect())
}

fn is_parent(e: &Value) -> bool {
    e.is_object() && !e.get("isSidechain").is_some_and(|v| !v.is_null() && v != false) && e.get("agentId").is_none_or(|v| v.is_null() || v == "")
}

fn typed(e: &Value) -> bool {
    if e.get("isMeta").is_some_and(|v| v == true) { return false }
    match e.pointer("/message/content") {
        Some(Value::String(s)) => !s.trim().is_empty(),
        Some(Value::Array(a)) => a.iter().any(|b| b["type"] == "text" && b["text"].as_str().is_some_and(|t| !t.trim().is_empty())),
        _ => false,
    }
}

/// Returns the facts and whether a parent-conversation assistant entry was seen.
fn facts(entries: impl Iterator<Item = Value>) -> (Tail, bool) {
    let (mut title, mut custom, mut stop, mut reply_id, mut text, mut user_after, mut seen) = (None, None, None, None::<Value>, None::<String>, false, false);
    for e in entries.filter(is_parent) {
        if e["type"] == "ai-title" {
            if let Some(t) = e["aiTitle"].as_str() { title = Some(t.chars().take(240).collect()); }
        }
        if e["type"] == "custom-title" {
            if let Some(t) = e["customTitle"].as_str() { custom = Some(t.trim().chars().take(240).collect::<String>()).filter(|t| !t.is_empty()); }
        }
        if e["type"] == "assistant" && e["message"].is_object() {
            seen = true;
            let m = &e["message"];
            let id = m.get("id").cloned().filter(|v| !v.is_null() && v != "");
            if id.is_none() || id != reply_id || user_after { text = None; }
            reply_id = id;
            stop = m.get("stop_reason").and_then(Value::as_str).map(str::to_string);
            user_after = false;
            for b in m["content"].as_array().into_iter().flatten() {
                if b["type"] == "text" { if let Some(t) = b["text"].as_str() { text = Some(t.to_string()); } }
            }
        } else if e["type"] == "user" && typed(&e) {
            user_after = true;
        }
    }
    let question = stop.as_deref() == Some("end_turn") && !user_after && text.as_deref().is_some_and(ends_with_question);
    (Tail { question, title, custom, last_line: text.as_deref().and_then(last_line) }, seen)
}

/// Whether the last non-empty line of an answer is a question (ignoring trailing markdown and quotes).
pub fn ends_with_question(text: &str) -> bool {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).last()
        .map(|l| l.trim_end_matches(|c: char| c.is_whitespace() || "*_)\"'".contains(c)))
        .is_some_and(|l| l.ends_with('?'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn ends_with_question_rule() {
        assert!(ends_with_question("Done.\n\nShall I run the tests?**"));
        assert!(!ends_with_question("All done."));
        assert!(!ends_with_question(""));
    }

    #[test] fn tail_keeps_the_last_line() {
        assert_eq!(last_line("Done.\n\nShall I run the tests?\n  "), Some("Shall I run the tests?".into()));
        assert_eq!(last_line(""), None);
        assert_eq!(last_line(&"x".repeat(300)).unwrap().chars().count(), 240);
        let l = [r#"{"type":"assistant","message":{"id":"a","stop_reason":"end_turn","content":[{"type":"text","text":"Done.\n\nShall I push?"}]}}"#];
        assert_eq!(tail_facts(l.iter().copied()).last_line.as_deref(), Some("Shall I push?"));
    }
}

pub fn tail_facts<'a>(lines: impl Iterator<Item = &'a str>) -> Tail {
    facts(lines.filter_map(|l| serde_json::from_str(l).ok())).0
}

pub fn find(claude_dir: &Path, session_id: &str) -> Option<PathBuf> {
    let name = format!("{session_id}.jsonl");
    std::fs::read_dir(claude_dir.join("projects")).ok()?.flatten()
        .map(|d| d.path().join(&name)).find(|p| p.is_file())
}

const START: u64 = 64 * 1024;
const MAX: u64 = 1024 * 1024;

/// `need_title`: keep widening until a title (ai or custom) is found too (it is written only now and then).
pub fn read_tail(path: &Path, need_title: bool) -> Option<Tail> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut size = START;
    loop {
        let start = len.saturating_sub(size);
        f.seek(SeekFrom::Start(start)).ok()?;
        let mut buf = Vec::new();
        (&mut f).take(len - start).read_to_end(&mut buf).ok()?;
        let text = String::from_utf8_lossy(&buf);
        // The first line is cut off unless we read from the start of the file.
        let skip = usize::from(start > 0);
        let (tail, seen) = facts(text.split('\n').skip(skip).filter_map(|l| serde_json::from_str(l.trim()).ok()));
        if (seen && (!need_title || tail.title.is_some() || tail.custom.is_some())) || start == 0 || size >= MAX { return Some(tail) }
        size *= 2;
    }
}

pub fn title_of(claude_dir: &Path, session_id: &str) -> Option<String> {
    let t = read_tail(&find(claude_dir, session_id)?, true)?;
    t.custom.or(t.title)
}
