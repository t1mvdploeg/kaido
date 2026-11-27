//! Local HTTP listener that receives the permission hooks (plain `std::net`, one thread per connection).
use super::{decision_json, Ask, Decision};
use crate::sessions::Agent;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const MAX_BODY: usize = 1_000_000;
const READ_LIMIT: Duration = Duration::from_secs(5);

/// Starts the listener on its own thread. `handler` runs on the connection's own thread and may block (up to WAIT_MS);
/// its second argument tells whether the hook is still waiting (false once it hung up, e.g. the turn was interrupted).
pub fn spawn(port: u16, handler: impl Fn(Ask, &dyn Fn() -> bool) -> Option<Decision> + Send + Sync + 'static) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let handler = Arc::new(handler);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let handler = handler.clone();
            thread::spawn(move || { let _ = serve(stream, &*handler); });
        }
    });
    Ok(())
}

/// True while the peer has not closed the connection. Peeks without blocking; the request is already read.
fn alive(s: &TcpStream) -> bool {
    if s.set_nonblocking(true).is_err() { return false }
    let r = s.peek(&mut [0u8; 1]);
    let _ = s.set_nonblocking(false);
    match r { Ok(0) => false, Ok(_) => true, Err(e) => e.kind() == std::io::ErrorKind::WouldBlock }
}

fn serve(mut s: TcpStream, handler: &dyn Fn(Ask, &dyn Fn() -> bool) -> Option<Decision>) -> std::io::Result<()> {
    let deadline = Instant::now() + READ_LIMIT;
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        if let Some(end) = header_end(&raw) {
            let line = String::from_utf8_lossy(&raw[..end]).lines().next().unwrap_or("").to_string();
            if !matches!(line.as_str(), "POST /permission?agent=claude HTTP/1.1" | "POST /permission?agent=codex HTTP/1.1") {
                return respond(&mut s, 404, "");
            }
            if let Some((path, body)) = parse_request(&raw) {
                let probe = s.try_clone()?;
                let out = ask_from(&path, &body).and_then(|a| handler(a, &|| alive(&probe))).map(decision_json).unwrap_or_default();
                return respond(&mut s, 200, &out);
            }
            // Missing or too large Content-Length: answer empty so the normal prompt appears.
            if declared_len(&raw).is_none_or(|n| n > MAX_BODY) { return respond(&mut s, 200, ""); }
        } else if raw.len() > 16_384 {
            return respond(&mut s, 200, "");
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() { return respond(&mut s, 200, ""); }
        s.set_read_timeout(Some(left))?;
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return Ok(()),
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
    }
}

fn respond(s: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = if status == 200 { "OK" } else { "Not Found" };
    write!(s, "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

fn header_end(raw: &[u8]) -> Option<usize> { raw.windows(4).position(|w| w == b"\r\n\r\n") }

fn declared_len(raw: &[u8]) -> Option<usize> {
    let head = std::str::from_utf8(&raw[..header_end(raw)?]).ok()?;
    head.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok())?
    })
}

pub fn parse_request(raw: &[u8]) -> Option<(String, Vec<u8>)> {
    let end = header_end(raw)?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    let mut parts = head.lines().next()?.split(' ');
    let (_method, path) = (parts.next()?, parts.next()?);
    let len = declared_len(raw).filter(|n| *n <= MAX_BODY)?;
    let body = raw.get(end + 4..end + 4 + len)?;
    Some((path.to_string(), body.to_vec()))
}

pub fn ask_from(path: &str, body: &[u8]) -> Option<Ask> {
    let agent = match path {
        "/permission?agent=claude" => Agent::Claude,
        "/permission?agent=codex" => Agent::Codex,
        _ => return None,
    };
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from);
    Some(Ask {
        agent,
        session_id: text("session_id")?,
        tool_name: text("tool_name")?,
        tool_input: v.get("tool_input").cloned().unwrap_or(serde_json::Value::Null),
        transcript_path: text("transcript_path").unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free_port() -> u16 { TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() }

    fn send(port: u16, raw: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(raw.as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let status = out.split(' ').nth(1).unwrap().parse().unwrap();
        (status, out.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
    }

    fn post(port: u16, body: &str) -> (u16, String) {
        send(port, &format!("POST /permission?agent=claude HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{}", body.len(), body))
    }

    #[test] fn parses_a_complete_request_only() {
        let full = b"POST /permission?agent=claude HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n{}";
        assert_eq!(parse_request(full), Some(("/permission?agent=claude".to_string(), b"{}".to_vec())));
        assert_eq!(parse_request(&full[..full.len() - 1]), None);
        assert_eq!(parse_request(b"POST /permission HTTP/1.1\r\nContent-Length: 2\r\n"), None);
    }

    #[test] fn ask_from_body() {
        let body = br#"{"session_id":"s1","tool_name":"Bash","tool_input":{"command":"ls"},"transcript_path":"C:\\x\\rollout-1-abc.jsonl"}"#;
        let ask = ask_from("/permission?agent=codex", body).unwrap();
        assert_eq!(ask, Ask {
            agent: Agent::Codex, session_id: "s1".into(), tool_name: "Bash".into(),
            tool_input: serde_json::json!({"command":"ls"}), transcript_path: "C:\\x\\rollout-1-abc.jsonl".into(),
        });
        let min = ask_from("/permission?agent=claude", br#"{"session_id":"s","tool_name":"Edit"}"#).unwrap();
        assert_eq!((min.agent, min.transcript_path.as_str(), min.tool_input), (Agent::Claude, "", serde_json::Value::Null));
        assert!(ask_from("/permission?agent=claude", br#"{"tool_name":"Bash"}"#).is_none());
        assert!(ask_from("/permission?agent=claude", br#"{"session_id":"","tool_name":"Bash"}"#).is_none());
        assert!(ask_from("/permission?agent=claude", br#"{"session_id":"s"}"#).is_none());
        assert!(ask_from("/permission?agent=claude", b"nope").is_none());
        assert!(ask_from("/permission?agent=other", br#"{"session_id":"s","tool_name":"Bash"}"#).is_none());
        assert!(ask_from("/other?agent=claude", br#"{"session_id":"s","tool_name":"Bash"}"#).is_none());
    }

    #[test] fn answers_over_a_real_socket() {
        let port = free_port();
        let ran = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let r = ran.clone();
        spawn(port, move |a, alive| { assert!(alive()); r.fetch_add(1, std::sync::atomic::Ordering::SeqCst); (a.tool_name == "Bash").then_some(Decision::Allow) }).unwrap();

        let (st, body) = post(port, r#"{"session_id":"s","tool_name":"Bash"}"#);
        assert_eq!((st, body), (200, decision_json(Decision::Allow)));
        let (st, body) = post(port, r#"{"session_id":"s","tool_name":"Edit"}"#);
        assert_eq!((st, body.as_str()), (200, ""));
        assert_eq!(send(port, "GET / HTTP/1.1\r\nHost: x\r\n\r\n").0, 404);
        assert_eq!(ran.load(std::sync::atomic::Ordering::SeqCst), 2);

        let (st, body) = send(port, "POST /permission?agent=claude HTTP/1.1\r\nContent-Length: 2000000\r\n\r\n");
        assert_eq!((st, body.as_str()), (200, ""));
        assert_eq!(ran.load(std::sync::atomic::Ordering::SeqCst), 2);

        drop(TcpStream::connect(("127.0.0.1", port)).map(|mut s| s.write_all(b"POST /permission?agent=claude HTTP/1.1\r\n")));
        assert_eq!(post(port, r#"{"session_id":"s","tool_name":"Bash"}"#).0, 200);

        // a Content-Length that would overflow is too large, not a panic
        let (st, body) = send(port, "POST /permission?agent=claude HTTP/1.1\r\nContent-Length: 18446744073709551615\r\n\r\n{}");
        assert_eq!((st, body.as_str()), (200, ""));

        assert!(spawn(port, |_, _| None).is_err());
    }

    #[test] fn handler_sees_the_hook_hang_up() {
        let port = free_port();
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(port, move |_, alive| {
            let start = Instant::now();
            while alive() && start.elapsed() < Duration::from_secs(3) { thread::sleep(Duration::from_millis(20)); }
            let _ = tx.send(start.elapsed() < Duration::from_secs(3));
            None
        }).unwrap();
        let body = r#"{"session_id":"s","tool_name":"Bash"}"#;
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(format!("POST /permission?agent=claude HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
        thread::sleep(Duration::from_millis(200));
        drop(s);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
    }
}
