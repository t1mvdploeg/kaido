use crate::sessions::Agent;
use std::path::Path;

pub fn args(dir: &Path, agent: Agent) -> Vec<String> {
    // The variable stops cmd from running a planted claude.bat/codex.exe from the project folder itself.
    let cmd = match agent { Agent::Claude => "set NoDefaultCurrentDirectoryInExePath=1& claude", Agent::Codex => "set NoDefaultCurrentDirectoryInExePath=1& codex" };
    ["-w", "0", "nt", "-d", &dir.to_string_lossy(), "cmd", "/k", cmd].map(String::from).to_vec()
}

/// New tab in the existing Windows Terminal window; does not wait.
pub fn open(dir: &Path, agent: Agent) -> std::io::Result<()> {
    let mut wt = std::process::Command::new("wt.exe");
    wt.args(args(dir, agent));
    // Kaido started from inside a Claude session (npm run dev) carries its markers; the new tab gets them too
    // and then counts as a child session without transcripts. None of these are set by the user (checked 11 nov).
    for (k, _) in std::env::vars_os() { if k.to_string_lossy().starts_with("CLAUDE") { wt.env_remove(k); } }
    wt.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn terminal_args() {
        assert_eq!(args(std::path::Path::new("C:\\w\\harbor tool"), Agent::Codex), ["-w", "0", "nt", "-d", "C:\\w\\harbor tool", "cmd", "/k", "set NoDefaultCurrentDirectoryInExePath=1& codex"]);
        assert!(args(std::path::Path::new("C:\\w"), Agent::Claude).last().unwrap().ends_with("=1& claude"));
    }
}
