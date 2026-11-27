//! Short labels for permission requests: a local fallback and a Haiku summary.
use super::Ask;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_LABEL: usize = 60;

fn tidy(s: &str) -> String {
    let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= MAX_LABEL { return one; }
    let mut cut: String = one.chars().take(MAX_LABEL - 1).collect();
    cut.push('…');
    cut
}

/// Own short text, used until (or instead of) the Haiku summary.
pub fn fallback(tool_name: &str, tool_input: &Value) -> String {
    let str_of = |k: &str| tool_input.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
    let text = match tool_name {
        "Bash" => str_of("description").or(str_of("command")).map(str::to_string),
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => str_of("file_path")
            .and_then(|p| p.rsplit(['/', '\\']).next())
            .map(|f| format!("edit {f}")),
        "WebFetch" => str_of("url").and_then(|u| {
            let rest = u.split_once("://").map_or(u, |(_, r)| r);
            rest.split(['/', '?', '#']).next().map(str::to_string)
        }),
        _ => None,
    };
    tidy(&text.filter(|t| !t.is_empty()).unwrap_or_else(|| tool_name.to_string()))
}

const MAX_COMMAND: usize = 4000; // the boxes scroll; only a huge request is cut, in the middle, so the end (`&& git push --force`) stays visible

/// The literal request: the command, path or url; otherwise the input as cut-off JSON.
pub fn command(tool_name: &str, tool_input: &Value) -> String {
    let str_of = |k: &str| tool_input.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
    let text = match tool_name {
        "Bash" => str_of("command"),
        "Edit" | "Write" | "Read" | "MultiEdit" | "NotebookEdit" => str_of("file_path"),
        "WebFetch" => str_of("url"),
        _ => None,
    }.map(str::to_string).unwrap_or_else(|| if tool_input.is_null() { String::new() } else { tool_input.to_string() });
    let text = text.trim();
    let n = text.chars().count();
    if n <= MAX_COMMAND { return text.to_string() }
    let (head, tail) = ((MAX_COMMAND - 1) / 2, MAX_COMMAND - 1 - (MAX_COMMAND - 1) / 2);
    let mut cut: String = text.chars().take(head).collect();
    cut.push('…');
    cut.extend(text.chars().skip(n - tail));
    cut
}

/// Fallback when the app has no key setting: ANTHROPIC_API_KEY or a .env.
pub fn api_key() -> Option<String> {
    if let Some(k) = std::env::var("ANTHROPIC_API_KEY").ok().filter(|k| !k.trim().is_empty()) { return Some(k); }
    let cwd = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    [cwd, exe].into_iter().flatten().find_map(|d| key_in(&d))
}

/// First `.env` in `start` or up to three parents; its `ANTHROPIC_API_KEY=` line.
fn key_in(start: &Path) -> Option<String> {
    let dir: Option<PathBuf> = start.ancestors().take(4).find(|d| d.join(".env").is_file()).map(Path::to_path_buf);
    let text = std::fs::read_to_string(dir?.join(".env")).ok()?;
    text.lines().find_map(|l| {
        let v = l.trim().strip_prefix("ANTHROPIC_API_KEY=")?.trim().trim_matches(['"', '\'']).trim();
        (!v.is_empty()).then(|| v.to_string())
    })
}

pub fn request_body(ask: &Ask, model: &str) -> Value {
    let input: String = ask.tool_input.to_string().chars().take(2000).collect();
    json!({
        "model": model,
        "max_tokens": 1024,
        "output_config": { "effort": "low" },
        "system": "You label permission requests from a coding agent for a tiny button. Reply with at most 5 plain English words that say what the action does. No punctuation at the end, no quotes.",
        "messages": [{ "role": "user", "content": format!("Tool: {}\nInput: {}", ask.tool_name, input) }],
    })
}

pub fn text_of(response: &Value) -> Option<String> {
    if response["stop_reason"] == "refusal" { return None; }
    let raw = response["content"].as_array()?.iter().find(|b| b["type"] == "text")?["text"].as_str()?;
    let t = raw.trim().trim_matches('"').trim_end_matches('.').trim();
    (!t.is_empty()).then(|| tidy(t))
}

/// Blocks at most 8 s. Any failure gives None; the key never ends up in a message.
pub fn summarize(ask: &Ask, api_key: &str, model: &str) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent.post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .send(request_body(ask, model).to_string())
        .ok()?;
    if resp.status().as_u16() != 200 { return None; }
    let body = resp.body_mut().read_to_string().ok()?;
    text_of(&serde_json::from_str(&body).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Agent;

    fn bash(input: Value) -> Ask {
        Ask { agent: Agent::Claude, session_id: "s".into(), transcript_path: String::new(), tool_name: "Bash".into(), tool_input: input }
    }

    #[test] fn fallback_texts() {
        assert_eq!(fallback("Bash", &json!({"description":"List files","command":"ls"})), "List files");
        assert_eq!(fallback("Bash", &json!({"command":"git   status\n -sb"})), "git status -sb");
        assert_eq!(fallback("Write", &json!({"file_path":"C:\\w\\kaido\\src\\lib.rs"})), "edit lib.rs");
        assert_eq!(fallback("Edit", &json!({"file_path":"/a/b/c.txt"})), "edit c.txt");
        assert_eq!(fallback("WebFetch", &json!({"url":"https://example.com/a"})), "example.com");
        assert_eq!(fallback("mcp__x__y", &json!({"q":1})), "mcp__x__y");
        let long = fallback("Bash", &json!({"command":"x".repeat(200)}));
        assert_eq!(long.chars().count(), 60);
        assert!(long.ends_with('…'));
    }

    #[test] fn command_texts() {
        assert_eq!(command("Bash", &json!({"description":"x","command":"ls -la"})), "ls -la");
        assert_eq!(command("Edit", &json!({"file_path":"C:\\w\\a.rs","old_string":"x"})), "C:\\w\\a.rs");
        assert_eq!(command("Read", &json!({"file_path":"/a/b"})), "/a/b");
        assert_eq!(command("WebFetch", &json!({"url":"https://example.com/a"})), "https://example.com/a");
        assert_eq!(command("mcp__x__y", &json!({"q":1})), "{\"q\":1}");
        assert_eq!(command("Bash", &Value::Null), "");
        let long = command("Bash", &json!({"command":"x".repeat(MAX_COMMAND + 1000)}));
        assert_eq!(long.chars().count(), MAX_COMMAND);
        assert!(long.contains('…'));
        assert_eq!(command("Bash", &json!({"command":"x".repeat(1000)})).chars().count(), 1000); // no longer cut at 300
    }

    #[test] fn a_long_command_keeps_its_tail() {
        let cmd = format!("{}é{} && git push --force", "ä".repeat(MAX_COMMAND), "x".repeat(MAX_COMMAND));
        let cut = command("Bash", &json!({"command": cmd}));
        assert_eq!(cut.chars().count(), MAX_COMMAND);
        assert!(cut.ends_with("&& git push --force"));
        assert!(cut.starts_with("äää"));
    }

    #[test] fn request_body_shape() {
        let b = request_body(&bash(json!({"command":"ls"})), "claude-haiku-5-5");
        assert_eq!(b["model"], "claude-haiku-5-5");
        assert_eq!(b["output_config"]["effort"], "low");
        assert_eq!(b["max_tokens"], 1024);
        assert!(b.get("temperature").is_none());
        assert!(b.get("thinking").is_none());
        assert!(b["system"].as_str().unwrap().starts_with("You label permission requests"));
        assert!(b["messages"][0]["content"].as_str().unwrap().starts_with("Tool: Bash\nInput: "));
        let big = request_body(&bash(json!({"command":"x".repeat(10_000)})), "claude-haiku-5-5");
        assert!(big["messages"][0]["content"].as_str().unwrap().chars().count() < 2100);
    }

    #[test] fn request_body_uses_the_model() {
        assert_eq!(request_body(&bash(json!({})), "claude-sonnet-5-5")["model"], "claude-sonnet-5-5");
    }

    #[test] fn text_from_response() {
        let ok = json!({"content":[{"type":"thinking","thinking":""},{"type":"text","text":" \"Run the tests.\" "}],"stop_reason":"end_turn"});
        assert_eq!(text_of(&ok).as_deref(), Some("Run the tests"));
        assert_eq!(text_of(&json!({"content":[],"stop_reason":"refusal"})), None);
        assert_eq!(text_of(&json!({"content":[{"type":"text","text":"  "}]})), None);
    }

    #[test] fn key_from_dot_env() {
        let root = std::env::temp_dir().join(format!("kaido-summary-test-{}", std::process::id()));
        let deep = root.join("a").join("b");
        let far = root.join("c").join("d").join("e").join("f").join("g");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(&far).unwrap();
        std::fs::write(root.join(".env"), "OTHER=1\nANTHROPIC_API_KEY=\"sk-test\"\n").unwrap();
        assert_eq!(key_in(&deep).as_deref(), Some("sk-test"));
        assert_eq!(key_in(&far), None); // .env is more than 4 levels up
        std::fs::remove_file(root.join(".env")).unwrap();
        assert_eq!(key_in(&deep), None);
        std::fs::remove_dir_all(&root).ok();
    }
}
