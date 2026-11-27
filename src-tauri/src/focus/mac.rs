//! Mac: find the Terminal.app tab of a session by its tty and bring it forward. All through `ps` and `osascript`.
use std::process::Command;

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

static NOTIFY: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();
/// Where permission hints are shown (a system notification).
pub fn set_notifier(app: tauri::AppHandle) { let _ = NOTIFY.set(app); }

/// Like `run("osascript")`, but a refused Automation/Accessibility permission is shown to the user.
fn osa(script: &str) -> Option<String> {
    let out = Command::new("osascript").args(["-e", script]).output().ok()?;
    if !out.status.success() {
        if let Some(hint) = crate::win::terminal::permission_hint(&String::from_utf8_lossy(&out.stderr)) { notify(hint) }
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

// At most one notification a minute: every click would otherwise repeat it.
fn notify(text: &str) {
    use tauri_plugin_notification::NotificationExt;
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed().as_secs() < 60) { return }
    *last = Some(std::time::Instant::now());
    if let Some(app) = NOTIFY.get() { let _ = app.notification().builder().title("Kaido").body(text).show(); }
}

/// Parent chain of `pid`, itself first (stops at pid 1 or after 32 steps).
pub fn ancestors_of(pid: u32) -> Vec<u32> {
    let mut v = vec![pid];
    while v.len() < 32 {
        let Some(p) = run("ps", &["-o", "ppid=", "-p", &v[v.len() - 1].to_string()]).and_then(|s| s.parse::<u32>().ok()) else { break };
        if p <= 1 { break }
        v.push(p);
    }
    v
}

/// `/dev/ttysNNN` of the pid, or of the nearest ancestor that has one.
pub fn tty_of(pid: u32) -> Option<String> {
    ancestors_of(pid).into_iter().find_map(|p| {
        let t = run("ps", &["-o", "tty=", "-p", &p.to_string()])?;
        t.starts_with("ttys").then(|| format!("/dev/{t}"))
    })
}

fn valid_tty(tty: &str) -> bool {
    tty.strip_prefix("/dev/ttys").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

// `index of w` misfires (w is a by-index reference that shifts), so the window goes by id.
fn select_script(tty: &str) -> String {
    format!("if not (application \"Terminal\" is running) then return \"\"\ntell application \"Terminal\"\nrepeat with w in windows\nrepeat with t in tabs of w\nif tty of t is \"{tty}\" then\nset wid to id of w\nset selected of t to true\nset index of window id wid to 1\nactivate\nreturn \"ok\"\nend if\nend repeat\nend repeat\nreturn \"\"\nend tell")
}

/// Whether Terminal.app is an ancestor of `pid` (a session in the VS Code terminal has a tty too).
pub fn in_terminal_app(pid: u32) -> bool {
    ancestors_of(pid).into_iter().any(|p| run("ps", &["-o", "comm=", "-p", &p.to_string()]).is_some_and(|c| c.ends_with("/Terminal.app/Contents/MacOS/Terminal")))
}

/// Selects the Terminal tab with this tty, puts its window in front and activates Terminal.
pub fn select_terminal_tab(tty: &str) -> bool {
    valid_tty(tty) && osa(&select_script(tty)).is_some()
}

/// Bundle id of the frontmost application.
pub fn front_app() -> Option<String> {
    osa("tell application \"System Events\" to bundle identifier of first application process whose frontmost is true")
}

/// tty of the selected tab of Terminal's front window.
pub fn front_terminal_tty() -> Option<String> {
    osa("tell application \"Terminal\" to tty of selected tab of front window")
}

const VSCODE: &str = "com.microsoft.VSCode";

/// VS Code titles look like `file — folder — Visual Studio Code`; match the folder as a whole segment (same rule as Windows).
fn title_has_folder(title: &str, folder: &str) -> bool {
    title.split(" — ").flat_map(|p| p.split(" - ")).any(|p| p == folder)
}

/// Titles of the VS Code windows, one per line, in window order.
fn editor_titles() -> Vec<String> {
    osa("tell application \"System Events\" to tell process \"Code\"\nset o to \"\"\nrepeat with w in windows\nset o to o & (name of w) & linefeed\nend repeat\nreturn o\nend tell")
        .map(|o| o.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// The 1-based index of the only title that has `folder` as a segment.
fn only_match(titles: &[String], folder: &str) -> Option<usize> {
    if folder.is_empty() { return None }
    let mut hits = titles.iter().enumerate().filter(|(_, t)| title_has_folder(t, folder));
    match (hits.next(), hits.next()) { (Some((i, _)), None) => Some(i + 1), _ => None }
}

/// Brings the VS Code window whose title has `root` as a segment forward (AXRaise needs the Accessibility permission);
/// without exactly one match or without permission, activates VS Code, which shows its last-used window.
pub fn editor_window(root: &str) -> bool {
    if let Some(n) = only_match(&editor_titles(), root) {
        let _ = osa(&format!("tell application \"System Events\" to tell process \"Code\" to perform action \"AXRaise\" of window {n}"));
    }
    osa(&format!("tell application id \"{VSCODE}\" to activate")).is_some()
}

/// Whether the front VS Code window has `folder` as a title segment. Read-only.
pub fn editor_in_front(folder: &str) -> bool {
    !folder.is_empty() && front_app().as_deref() == Some(VSCODE)
        && osa("tell application \"System Events\" to name of front window of process \"Code\"").is_some_and(|n| title_has_folder(&n, folder))
}

pub const CLAUDE_APP: &str = "com.anthropic.claudefordesktop";
pub const CODEX_APP: &str = "com.openai.codex";

/// Brings an app forward by bundle id.
pub fn activate(bundle: &str) -> bool { osa(&format!("tell application id \"{bundle}\" to activate")).is_some() }

#[derive(Debug, PartialEq)]
pub enum CodexHost { Terminal, Editor, App }

/// Where a Codex thread runs, by the originator in its rollout.
pub fn codex_host(originator: &str) -> CodexHost {
    match originator { "codex-tui" => CodexHost::Terminal, "codex_vscode" => CodexHost::Editor, _ => CodexHost::App }
}

/// Pids of `codex` processes with a real tty; the app-server daemons (tty `??`) never count.
fn codex_candidates(ps: &str) -> Vec<u32> {
    ps.lines().filter_map(|l| { let mut f = l.split_whitespace(); Some((f.next()?.parse::<u32>().ok()?, f.next()?, f.next()?)) })
        .filter(|(_, tty, comm)| tty.starts_with("ttys") && comm.rsplit('/').next() == Some("codex")).map(|(p, _, _)| p).collect()
}

/// Pid of a `codex` process started in `cwd`.
// shortcut: with several codex processes in one folder the first one wins, upgrade when the rollout names a pid.
pub fn codex_pid(cwd: &str) -> Option<u32> {
    codex_candidates(&run("ps", &["-axo", "pid=,tty=,comm="])?).into_iter()
        .find(|p| run("lsof", &["-a", "-d", "cwd", "-p", &p.to_string(), "-Fn"]).is_some_and(|o| o.lines().any(|l| l.strip_prefix('n') == Some(cwd))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn script_names_the_tty() { assert!(select_script("/dev/ttys004").contains("\"/dev/ttys004\"")); }
    #[test] fn only_real_ttys_pass() {
        assert!(valid_tty("/dev/ttys004"));
        for bad in ["/dev/ttys", "/dev/ttys4x", "/dev/tty", "ttys004", "/dev/ttys4\" & (do shell script \"x\")"] {
            assert!(!valid_tty(bad), "{bad}");
            assert!(!select_terminal_tab(bad));
        }
    }
    #[test] fn own_pid_has_a_tty_in_a_terminal() {
        if !std::io::IsTerminal::is_terminal(&std::io::stdin()) && run("ps", &["-o", "tty=", "-p", &std::process::id().to_string()]).is_none_or(|t| !t.starts_with("ttys")) { return }
        assert!(tty_of(std::process::id()).is_some_and(|t| valid_tty(&t)));
    }
    #[test] fn codex_host_by_originator() {
        assert_eq!(codex_host("codex-tui"), CodexHost::Terminal);
        assert_eq!(codex_host("codex_vscode"), CodexHost::Editor);
        assert_eq!(codex_host("Codex Desktop"), CodexHost::App);
        assert_eq!(codex_host(""), CodexHost::App);
    }
    #[test] fn folder_must_be_a_whole_segment() {
        assert!(title_has_folder("kaido — Visual Studio Code", "kaido"));
        assert!(title_has_folder("main.rs — kaido — Visual Studio Code", "kaido"));
        assert!(title_has_folder("main.rs - kaido - Visual Studio Code", "kaido"));
        assert!(!title_has_folder("kaido-private — Visual Studio Code", "kaido"));
        assert!(!title_has_folder("kaido-notes.md — other — Visual Studio Code", "kaido"));
    }
    #[test] fn one_match_only() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(only_match(&t(&["a — Code", "kaido — Code"]), "kaido"), Some(2));
        assert_eq!(only_match(&t(&["kaido — Code", "x — kaido — Code"]), "kaido"), None);
        assert_eq!(only_match(&t(&["a — Code"]), ""), None);
    }
    #[test] fn terminal_script_checks_running_first() { assert!(select_script("/dev/ttys004").starts_with("if not (application \"Terminal\" is running)")); }
    #[test] fn codex_needs_a_real_tty() {
        let ps = "  7166 ??       /Users/t/.codex/bin/codex\n  900 ttys003  /opt/homebrew/bin/codex\n  901 ttys004  /usr/bin/vim\n";
        assert_eq!(codex_candidates(ps), vec![900]);
    }
}
