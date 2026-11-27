//! The setup checklist: what a new install still misses (deck, permission hooks, projects, API key). Reads only.
use crate::Shared;
use crate::sessions::{claude_dir, codex::codex_dir};
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;
use tauri::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Hook { On, Off, Unreadable }

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SetupStatus {
    pub deck: bool,
    pub claude_hook: Hook,
    /// None: Codex is not installed (no `~/.codex`).
    pub codex_hook: Option<Hook>,
    pub projects: usize,
    pub api_key: bool,
    /// The `PermissionRequest` block to paste, the same lines `scripts/kaido-hook.mjs install` writes.
    pub claude_fix: String,
    pub codex_fix: String,
}

/// Like `isKaido` in scripts/kaido-hook.mjs: a PermissionRequest handler whose command posts to Kaido's port.
pub fn hook_in(text: &str) -> Hook {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else { return Hook::Unreadable };
    let port = format!("127.0.0.1:{}", crate::asks::PORT);
    let on = json.pointer("/hooks/PermissionRequest").and_then(|g| g.as_array()).into_iter().flatten()
        .filter_map(|g| g.get("hooks")?.as_array()).flatten()
        .any(|h| h.get("command").and_then(|c| c.as_str()).is_some_and(|c| c.contains(&port)));
    if on { Hook::On } else { Hook::Off }
}

/// A missing file is a hook that is not there yet.
fn hook_file(path: &Path) -> Hook { std::fs::read_to_string(path).map_or(Hook::Off, |t| hook_in(&t)) }

/// The handler from kaido-hook.mjs (`curl()` and `KAIDO`), as a `"PermissionRequest": […]` entry for under `"hooks"`.
pub fn fix(codex: bool) -> String {
    let url = format!("http://127.0.0.1:{}/permission?agent={}", crate::asks::PORT, if codex { "codex" } else { "claude" });
    // Codex runs hooks through PowerShell: `; exit 0` there, `|| exit 0` for Claude.
    let command = format!(r#"curl -s -m 35 -X POST -H "Content-Type: application/json" --data-binary "@-" "{url}"{}"#, if codex { "; exit 0" } else { " || exit 0" });
    let mut handler = serde_json::json!({ "type": "command", "command": command, "timeout": 40 });
    if codex { handler["statusMessage"] = "Waiting for your answer on the deck (Kaido)".into(); }
    let block = serde_json::json!([{ "hooks": [handler] }]);
    format!("\"PermissionRequest\": {}", serde_json::to_string_pretty(&block).unwrap_or_default())
}

#[tauri::command(async)]
pub(crate) fn setup_status(shared: State<Arc<Shared>>) -> SetupStatus {
    let settings = shared.settings.lock().unwrap().clone();
    let codex = codex_dir();
    SetupStatus {
        deck: shared.connected.load(std::sync::atomic::Ordering::Relaxed),
        claude_hook: hook_file(&claude_dir().join("settings.json")),
        codex_hook: codex.is_dir().then(|| hook_file(&codex.join("hooks.json"))),
        projects: std::env::home_dir().map_or(0, |h| crate::projects::current(&settings, &h).len()),
        api_key: settings.own_key().is_some() || crate::asks::summary::api_key().is_some(),
        claude_fix: fix(false),
        codex_fix: fix(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KAIDO: &str = r#"{"hooks":{"PermissionRequest":[{"hooks":[{"type":"command","command":"curl -s \"http://127.0.0.1:5182/permission?agent=claude\" || exit 0"}]}]}}"#;

    #[test]
    fn finds_the_kaido_handler() {
        assert_eq!(hook_in(KAIDO), Hook::On);
        // Next to other handlers and in a later group.
        assert_eq!(hook_in(r#"{"hooks":{"PermissionRequest":[{"hooks":[{"command":"other-hook.exe"}]},{"matcher":"*","hooks":[{"command":"x"},{"command":"curl http://127.0.0.1:5182/permission"}]}]}}"#), Hook::On);
    }

    #[test]
    fn other_hooks_only_or_none_is_off() {
        assert_eq!(hook_in(r#"{"hooks":{"PermissionRequest":[{"hooks":[{"type":"command","command":"other-hook.exe PermissionRequest"}]}]}}"#), Hook::Off);
        // The port in another event does not count.
        assert_eq!(hook_in(r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"curl http://127.0.0.1:5182/permission"}]}]}}"#), Hook::Off);
        assert_eq!(hook_in(r#"{"hooks":{"PermissionRequest":[{"hooks":[{"command":"curl http://127.0.0.1:5183/x"}]}]}}"#), Hook::Off);
        assert_eq!(hook_in("{}"), Hook::Off);
        assert_eq!(hook_in(r#"{"hooks":{"PermissionRequest":{"hooks":[]}}}"#), Hook::Off); // wrong shape
        assert_eq!(hook_in(r#"{"hooks":{"PermissionRequest":[{"hooks":[{"command":5182}]}]}}"#), Hook::Off);
    }

    #[test]
    fn broken_json_is_unreadable() {
        assert_eq!(hook_in(""), Hook::Unreadable);
        assert_eq!(hook_in(r#"{"hooks": {"PermissionRequest": [}"#), Hook::Unreadable);
        assert_eq!(hook_file(Path::new("Z:/no/such/settings.json")), Hook::Off);
    }

    #[test]
    fn the_fix_is_detected_once_pasted() {
        for codex in [false, true] {
            let pasted = format!("{{\"hooks\": {{{}}}}}", fix(codex));
            assert_eq!(hook_in(&pasted), Hook::On, "{pasted}");
        }
        // JSON-escaped quotes: the ending that matches the shell each agent runs hooks in.
        assert!(fix(false).contains(r#"agent=claude\" || exit 0""#) && !fix(false).contains("statusMessage"));
        assert!(fix(true).contains(r#"agent=codex\"; exit 0""#) && fix(true).contains("statusMessage"));
    }
}
