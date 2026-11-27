#[cfg(windows)] pub mod terminal;
#[cfg(windows)] pub mod foreground;

/// Brings the window (and tab) of a session to the front.
/// Call from a worker thread: UI Automation initializes COM (MTA) on the calling thread.
#[cfg(windows)]
pub fn focus_session(pid: u32, cwd: &str, title: Option<&str>) {
    if let Some(hwnd) = terminal::host_window(pid) {
        // Select the tab first, so the window does not show the wrong tab when it comes forward.
        if let Some(t) = title { terminal::select_tab(hwnd, t); }
        foreground::bring_to_front(hwnd);
        return;
    }
    // VS Code: its extension picks the terminal; the window it names comes forward.
    if let Some(root) = crate::win::vscode::show_terminal(&terminal::ancestors_of(pid)).and_then(|s| s.root) {
        if let Some(hwnd) = foreground::editor_window(&root) {
            foreground::bring_to_front(hwnd);
            return;
        }
    }
    focus_editor(cwd);
}

/// Opens the session in the Claude desktop app and brings the app forward when it did not come by itself.
/// Call from a worker thread: it waits up to 1.5 s.
#[cfg(windows)]
pub fn focus_desktop(session_id: &str) {
    let Some(url) = crate::launch::desktop_link(session_id) else { return };
    if !crate::win::link::open(&url) { return }
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(150));
        if let Some(hwnd) = foreground::app_window("Claude.exe") {
            if foreground::foreground_window() != hwnd { foreground::bring_to_front(hwnd); }
            return;
        }
    }
}

/// Brings a Codex session forward. In a terminal: the first Windows Terminal window with a Codex CLI
/// where the tab `tab` could be selected, else the only such window without choosing a tab.
/// With several windows and no tab match the guess could be wrong: fall back to the editor.
/// Call from a worker thread, like `focus_session`.
#[cfg(windows)]
pub fn focus_codex(cwd: &str, terminal: bool, tab: Option<&str>) {
    if !terminal {
        return focus_editor(cwd);
    }
    let hosts = terminal::codex_hosts();
    let hit = tab.and_then(|t| hosts.iter().copied().find(|&h| terminal::select_tab(h, t)));
    match hit.or(if hosts.len() == 1 { Some(hosts[0]) } else { None }) {
        Some(hwnd) => { foreground::bring_to_front(hwnd); }
        None => focus_editor(cwd),
    }
}

/// Whether the Claude session is what the user is looking at: its terminal window (and tab, when
/// `title` is known) is in front, or its editor window, or for the desktop app any `Claude.exe` window.
/// Read-only. Call from a worker thread, like `focus_session`.
#[cfg(windows)]
pub fn claude_in_front(pid: u32, cwd: &str, title: Option<&str>, desktop: bool) -> bool {
    let front = foreground::foreground_window();
    if desktop {
        return foreground::exe_of(front).is_some_and(|e| e.eq_ignore_ascii_case("Claude.exe"));
    }
    match terminal::host_window(pid) {
        // Window check first: UI Automation only runs when the window is already in front.
        Some(hwnd) => hwnd == front && title.is_none_or(|t| terminal::tab_is(terminal::selected_tab(hwnd).as_deref(), t)),
        None => foreground::editor_window(folder(cwd)) == Some(front),
    }
}

/// Whether the Codex session is in front. In a terminal only with a known `tab`: without it the deck is safer.
/// Read-only. Call from a worker thread, like `focus_session`.
#[cfg(windows)]
pub fn codex_in_front(cwd: &str, terminal: bool, tab: Option<&str>) -> bool {
    let front = foreground::foreground_window();
    if !terminal {
        return foreground::editor_window(folder(cwd)) == Some(front);
    }
    tab.is_some_and(|t| terminal::codex_hosts().contains(&front) && terminal::tab_is(terminal::selected_tab(front).as_deref(), t))
}

/// The editor window whose title names the last folder of `cwd`.
#[cfg(windows)]
fn focus_editor(cwd: &str) {
    if let Some(hwnd) = foreground::editor_window(folder(cwd)) {
        foreground::bring_to_front(hwnd);
    }
}

#[cfg(windows)]
fn folder(cwd: &str) -> &str {
    cwd.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or("")
}

#[cfg(target_os = "macos")] pub mod mac;

/// Terminal tab of the session, else VS Code (its extension), else the folder in VS Code.
#[cfg(target_os = "macos")]
pub fn focus_session(pid: u32, cwd: &str, _title: Option<&str>) {
    if let Some(tty) = mac::tty_of(pid) {
        if mac::select_terminal_tab(&tty) { return }
    }
    if let Some(shown) = crate::win::vscode::show_terminal(&mac::ancestors_of(pid)) {
        // The extension picked the terminal; the window it names still has to come forward.
        mac::editor_window(shown.root.as_deref().unwrap_or(""));
        return;
    }
    let _ = std::process::Command::new("open").args(["-a", "Visual Studio Code", cwd]).status();
}
/// Opens the session in the Claude app and activates the app when it is not in front after 1.5 s.
#[cfg(target_os = "macos")]
pub fn focus_desktop(session_id: &str) {
    let Some(url) = crate::launch::desktop_link(session_id) else { return };
    if !std::process::Command::new("open").arg(&url).status().is_ok_and(|s| s.success()) { return }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    if mac::front_app().as_deref() != Some(mac::CLAUDE_APP) { mac::activate(mac::CLAUDE_APP); }
}
/// Codex: Terminal tab of the `codex` process in `cwd`, the VS Code window, or the Codex app (no deep link known).
#[cfg(target_os = "macos")]
pub fn focus_codex(cwd: &str, host: mac::CodexHost) {
    match host {
        // Same path as a Claude session: Terminal.app tab, else the VS Code terminal via the extension.
        mac::CodexHost::Terminal => match mac::codex_pid(cwd) { Some(pid) => focus_session(pid, cwd, None), None => { mac::editor_window(folder(cwd)); } },
        mac::CodexHost::Editor => { mac::editor_window(folder(cwd)); }
        mac::CodexHost::App => { mac::activate(mac::CODEX_APP); }
    }
}
#[cfg(target_os = "macos")]
fn folder(cwd: &str) -> &str { cwd.trim_end_matches('/').rsplit('/').next().unwrap_or("") }
/// Terminal in front with the session's tty selected, or the editor window of the folder. Read-only.
#[cfg(target_os = "macos")]
pub fn claude_in_front(pid: u32, cwd: &str, _title: Option<&str>, desktop: bool) -> bool {
    if desktop { return mac::front_app().as_deref() == Some(mac::CLAUDE_APP) }
    match mac::tty_of(pid) {
        // A session in Terminal.app is never "in front" through its editor, like a terminal window on Windows.
        Some(t) if mac::in_terminal_app(pid) => mac::front_app().as_deref() == Some("com.apple.Terminal") && mac::front_terminal_tty().as_deref() == Some(&t),
        // Like Windows: the editor window titled with the folder, not the terminal inside it.
        _ => mac::editor_in_front(folder(cwd)),
    }
}
#[cfg(target_os = "macos")]
pub fn codex_in_front(cwd: &str, host: mac::CodexHost) -> bool {
    match host {
        mac::CodexHost::Terminal => mac::codex_pid(cwd).is_some_and(|pid| claude_in_front(pid, cwd, None, false)),
        mac::CodexHost::Editor => mac::editor_in_front(folder(cwd)),
        mac::CodexHost::App => mac::front_app().as_deref() == Some(mac::CODEX_APP),
    }
}
