//! Permission questions from the hooks of Claude Code and Codex, answered from the deck.
pub mod server; pub mod summary;

use crate::sessions::Agent;
use serde_json::Value;

/// Fixed port of Kaido.
pub const PORT: u16 = 5182;
/// How long a hook waits for a press before the normal prompt appears.
pub const WAIT_MS: u64 = 30_000;

/// One permission question, as the hook sent it on stdin.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub agent: Agent,
    pub session_id: String,
    pub transcript_path: String,
    pub tool_name: String,
    pub tool_input: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision { Allow, Deny }

/// The hook's stdout for a decision (same shape for Claude Code and Codex).
pub fn decision_json(d: Decision) -> String {
    let decision = match d {
        Decision::Allow => serde_json::json!({ "behavior": "allow" }),
        Decision::Deny => serde_json::json!({ "behavior": "deny", "message": "Denied from Kaido", "interrupt": false }),
    };
    serde_json::json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn decisions() {
        let allow: Value = serde_json::from_str(&decision_json(Decision::Allow)).unwrap();
        assert_eq!(allow, serde_json::json!({"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}));
        let deny: Value = serde_json::from_str(&decision_json(Decision::Deny)).unwrap();
        assert_eq!(deny["hookSpecificOutput"]["decision"]["behavior"], "deny");
        assert_eq!(deny["hookSpecificOutput"]["decision"]["message"], "Denied from Kaido");
    }
}
