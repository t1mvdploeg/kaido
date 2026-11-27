use crate::sessions::Agent;
use std::path::{Path, PathBuf};

/// POSIX single-quote: `'` becomes `'\''`.
fn sh_quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }

/// AppleScript for a new Terminal window: cd to `dir`, run `exe` (both shell-quoted, then escaped for the AppleScript string).
pub fn script(dir: &Path, exe: &Path) -> String {
    let cmd = format!("cd {} && {}", sh_quote(&dir.to_string_lossy()), sh_quote(&exe.to_string_lossy()));
    let cmd = cmd.replace('\\', "\\\\").replace('"', "\\\"");
    // A Terminal that is not running opens a window of its own on launch: run in that one instead of a second.
    format!("set fresh to not (application \"Terminal\" is running)\ntell application \"Terminal\"\nactivate\nif fresh then\ndo script \"{cmd}\" in window 1\nelse\ndo script \"{cmd}\"\nend if\nend tell")
}

/// What to tell the user when macOS refused Automation (-1743) or Accessibility (-25211) to osascript.
pub fn permission_hint(stderr: &str) -> Option<&'static str> {
    if stderr.contains("-1743") { Some("macOS blocked Kaido from controlling other apps. Allow it in System Settings › Privacy & Security › Automation.") }
    else if stderr.contains("-25211") { Some("macOS blocked Kaido from raising windows. Allow it in System Settings › Privacy & Security › Accessibility.") }
    else { None }
}

/// PATH plus the usual install folders of `claude` and `codex`: a Kaido started from Finder or at login has a bare PATH.
fn search_path(path: &str, home: &str) -> String {
    format!("{path}:{home}/.local/bin:/opt/homebrew/bin:/usr/local/bin")
}

/// First absolute PATH entry outside `dir` that holds an executable `name`.
fn find_exe(name: &str, path: &str, dir: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    path.split(':').map(Path::new).filter(|d| d.is_absolute() && !d.starts_with(dir))
        .map(|d| d.join(name)).find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// New Terminal.app window in `dir` running the agent; waits for osascript only, not for the session.
pub fn open(dir: &Path, agent: Agent) -> std::io::Result<()> {
    let name = match agent { Agent::Claude => "claude", Agent::Codex => "codex" };
    let exe = find_exe(name, &search_path(&std::env::var("PATH").unwrap_or_default(), &std::env::home_dir().unwrap_or_default().to_string_lossy()), dir)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, format!("{name} was not found on PATH")))?;
    let mut osa = std::process::Command::new("osascript");
    osa.arg("-e").arg(script(dir, &exe));
    // A Terminal that is not running yet starts with osascript's environment, so the Claude markers of a Kaido
    // started from a Claude session (npm run dev) would reach the new session (27 nov: "inherited CLAUDE_CODE_CHILD_SESSION").
    for (k, _) in std::env::vars_os() { if k.to_string_lossy().starts_with("CLAUDE") { osa.env_remove(k); } }
    let out = osa.output()?;
    if out.status.success() { Ok(()) } else { let e = String::from_utf8_lossy(&out.stderr); Err(std::io::Error::other(permission_hint(&e).map_or_else(|| e.trim().to_string(), str::to_string))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn script_quotes_safely() {
        let s = script(Path::new("/Users/t/work/it's a \"test\" $HOME"), Path::new("/opt/homebrew/bin/claude"));
        assert!(s.contains(r#"cd '/Users/t/work/it'\\''s a \"test\" $HOME'"#));
        assert!(s.contains("do script"));
        assert!(s.contains("&& '/opt/homebrew/bin/claude'"));
    }
    #[test] fn permission_hints() {
        assert!(permission_hint("Not authorized to send Apple events to Terminal. (-1743)").is_some_and(|h| h.contains("Automation")));
        assert!(permission_hint("not allowed assistive access. (-25211)").is_some_and(|h| h.contains("Accessibility")));
        assert_eq!(permission_hint("syntax error (-2741)"), None);
    }
    #[test] fn search_path_adds_install_folders() {
        let p = search_path("/usr/bin", "/Users/t");
        assert!(p.starts_with("/usr/bin:") && p.contains("/Users/t/.local/bin") && p.contains("/opt/homebrew/bin") && p.ends_with("/usr/local/bin"));
    }
    #[test] fn exe_not_from_project_dir() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = std::env::temp_dir().join(format!("kaido-exe-{}", std::process::id()));
        let (dir, bin) = (tmp.join("proj"), tmp.join("bin"));
        std::fs::create_dir_all(&dir).unwrap(); std::fs::create_dir_all(&bin).unwrap();
        for d in [&dir, &bin] {
            let f = d.join("claude"); std::fs::write(&f, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = format!(".::{}:{}", dir.display(), bin.display());
        assert_eq!(find_exe("claude", &path, &dir), Some(bin.join("claude")));
        assert_eq!(find_exe("claude", ".:", &dir), None);
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
