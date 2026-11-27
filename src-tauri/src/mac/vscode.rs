//! Asks the Kaido extension in each VS Code window to show the terminal of a session.
//! Protocol: one JSON line each way over the Unix socket `$TMPDIR/kaido-vscode-<pid of the extension host>.sock`.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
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

/// The extension sockets in `dir`: only `kaido-vscode-<digits>.sock`.
fn sockets(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix("kaido-vscode-").and_then(|r| r.strip_suffix(".sock"))
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|e| e.path())
        .collect()
}

fn ask(path: &Path, line: &str) -> Option<Shown> {
    // A dead socket refuses at once, so connecting needs no thread; a hanging extension is cut off by the timeouts.
    let mut s = UnixStream::connect(path).ok()?;
    let t = Some(Duration::from_millis(500));
    s.set_read_timeout(t).ok()?;
    s.set_write_timeout(t).ok()?;
    s.write_all(line.as_bytes()).ok()?;
    let mut reply = String::new();
    BufReader::new(s.take(4096)).read_line(&mut reply).ok()?; // a reply is one short line; cap what a rogue socket can send
    parse_reply(&reply)
}

fn show_terminal_in(dir: &Path, pids: &[u32]) -> Option<Shown> {
    let line = request(pids);
    sockets(dir).iter().find_map(|p| ask(p, &line))
}

/// Asks each socket in turn; the first that answers ok wins.
pub fn show_terminal(pids: &[u32]) -> Option<Shown> {
    show_terminal_in(&std::env::temp_dir(), pids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test] fn request_shape() {
        assert_eq!(request(&[4711, 3840]), "{\"v\":1,\"show\":[4711,3840]}\n");
        let many: Vec<u32> = (0..100).collect();
        assert_eq!(request(&many).matches(',').count(), 64);
    }
    #[test] fn reply_only_counts_when_ok() {
        assert_eq!(parse_reply(r#"{"ok":true,"root":"harbor-tool"}"#), Some(Shown { root: Some("harbor-tool".into()) }));
        assert_eq!(parse_reply(r#"{"ok":true}"#), Some(Shown { root: None }));
        assert_eq!(parse_reply(r#"{"ok":true,"root":7}"#), Some(Shown { root: None }));
        for bad in [r#"{"ok":false,"root":"x"}"#, "nope", "", "[]"] { assert_eq!(parse_reply(bad), None, "{bad}") }
    }
    fn serve(path: PathBuf, reply: &'static str) {
        let l = UnixListener::bind(path).unwrap();
        std::thread::spawn(move || for s in l.incoming() {
            let mut s = s.unwrap();
            let mut got = String::new();
            BufReader::new(&s).read_line(&mut got).unwrap();
            if reply != "hang" { s.write_all(reply.as_bytes()).unwrap() } else { std::thread::sleep(Duration::from_secs(2)) }
        });
    }
    #[test] fn show_terminal_asks_the_sockets_in_a_dir() {
        let dir = std::env::temp_dir().join(format!("kaido-vs-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kaido-vscode-1.sock"), "").unwrap(); // stale file: connect fails, next one tried
        std::fs::write(dir.join("other.sock"), "").unwrap();
        serve(dir.join("kaido-vscode-2.sock"), "hang");
        serve(dir.join("kaido-vscode-3.sock"), "{\"ok\":false}\n");
        serve(dir.join("kaido-vscode-4.sock"), "{\"ok\":true,\"root\":\"kaido\"}\n");
        let t = std::time::Instant::now();
        assert_eq!(show_terminal_in(&dir, &[7, 1]), Some(Shown { root: Some("kaido".into()) }));
        assert!(t.elapsed() < Duration::from_millis(1500));
        assert_eq!(show_terminal_in(&dir.join("missing"), &[7]), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
