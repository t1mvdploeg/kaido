//! Asks the Kaido extension in each VS Code window to show the terminal of a session.
//! Protocol: one JSON line each way over the named pipe `kaido-vscode-<pid of the extension host>`.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::channel;
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub struct Shown { pub root: Option<String> }

/// The request line: the session's pid and its ancestors, at most the first 64.
pub fn request(pids: &[u32]) -> String {
    let list: Vec<String> = pids.iter().take(64).map(u32::to_string).collect();
    format!("{{\"v\":1,\"show\":[{}]}}\n", list.join(","))
}

/// `Some` only for `"ok": true`; `root` counts only as a text of 1 to 200 characters.
pub fn parse_reply(line: &str) -> Option<Shown> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    if v.get("ok")? != &serde_json::Value::Bool(true) { return None }
    let root = v.get("root").and_then(|r| r.as_str()).filter(|r| (1..=200).contains(&r.chars().count())).map(str::to_string);
    Some(Shown { root })
}

/// Full paths of the extension pipes among `names`: only `kaido-vscode-<digits>`.
pub fn pipes(names: impl Iterator<Item = String>) -> Vec<String> {
    names
        .filter(|n| n.strip_prefix("kaido-vscode-").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())))
        .map(|n| format!(r"\\.\pipe\{n}"))
        .collect()
}

/// Asks each pipe in turn; the first that answers ok wins.
/// shortcut: a hanging extension leaves its thread behind until VS Code closes the pipe; add cancellation if that piles up.
pub fn show_terminal(pids: &[u32]) -> Option<Shown> {
    let names = std::fs::read_dir(r"\\.\pipe\").ok()?.filter_map(|e| e.ok()?.file_name().into_string().ok());
    let line = request(pids);
    for path in pipes(names) {
        let (tx, rx) = channel();
        let line = line.clone();
        std::thread::spawn(move || {
            let _ = tx.send(ask(&path, &line));
        });
        if let Ok(Some(shown)) = rx.recv_timeout(Duration::from_millis(700)) { return Some(shown) }
    }
    None
}

fn ask(path: &str, line: &str) -> Option<Shown> {
    let mut pipe = std::fs::OpenOptions::new().read(true).write(true).open(path).ok()?;
    pipe.write_all(line.as_bytes()).ok()?;
    let mut reply = String::new();
    BufReader::new(pipe.take(4096)).read_line(&mut reply).ok()?; // a reply is one short line; cap what a rogue pipe can send
    parse_reply(&reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn request_shape() {
        assert_eq!(request(&[4711, 3840]), "{\"v\":1,\"show\":[4711,3840]}\n");
        let many: Vec<u32> = (0..100).collect();
        assert_eq!(request(&many).matches(',').count(), 64); // 63 between 64 pids plus the one after "v":1
    }
    #[test] fn reply_only_counts_when_ok() {
        assert_eq!(parse_reply(r#"{"ok":true,"root":"harbor-tool"}"#), Some(Shown { root: Some("harbor-tool".into()) }));
        assert_eq!(parse_reply(r#"{"ok":true}"#), Some(Shown { root: None }));
        assert_eq!(parse_reply(r#"{"ok":true,"root":7}"#), Some(Shown { root: None }));
        let long = format!(r#"{{"ok":true,"root":"{}"}}"#, "x".repeat(300));
        assert_eq!(parse_reply(&long), Some(Shown { root: None }));
        for bad in [r#"{"ok":false,"root":"x"}"#, "nope", "", "[]"] { assert_eq!(parse_reply(bad), None, "{bad}") }
    }
    #[test] fn only_kaido_pipes() {
        let names = ["kaido-vscode-123", "kaido-vscode-", "kaido-vscode-12a", "mojo.1", "kaido-vscode-9"].map(String::from);
        assert_eq!(pipes(names.into_iter()), vec![r"\\.\pipe\kaido-vscode-123", r"\\.\pipe\kaido-vscode-9"]);
    }
}
