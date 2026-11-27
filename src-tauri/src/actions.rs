//! Quick actions from the main window's detail (a session's folder in Explorer or VS Code), and fitting the main window to its screen.
use crate::{win, Shared};
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, PhysicalPosition, PhysicalSize, State};

/// `how`: "folder" opens the session's folder in Explorer, "vscode" in VS Code.
/// The folder comes from the board by pid, never from the page.
#[tauri::command]
pub(crate) fn open_path(pid: u32, how: String, shared: State<Arc<Shared>>) -> Result<(), String> {
    let cwd = shared.board.lock().unwrap().session(pid).map(|s| if cfg!(windows) { s.cwd.replace('/', "\\") } else { s.cwd.clone() }).ok_or("This session has ended.")?;
    if !Path::new(&cwd).is_dir() { return Err(format!("The folder no longer exists: {cwd}")) }
    let ok = match how.as_str() {
        "folder" => win::link::open(&cwd),
        #[cfg(target_os = "macos")]
        "vscode" => std::process::Command::new("open").args(["-a", "Visual Studio Code"]).arg(&cwd).status().is_ok_and(|s| s.success()),
        #[cfg(not(target_os = "macos"))]
        "vscode" => {
            let var = |k| std::env::var(k).ok();
            let code = code_candidates(&var("PATH").unwrap_or_default(), var("LOCALAPPDATA"), var("ProgramFiles")).into_iter().find(|p| p.is_file())
                .ok_or("VS Code was not found. Install it, or add its code command to PATH.")?;
            win::open::with_args(&code, &quote(&cwd))
        }
        _ => return Err(format!("Unknown action: {how}")),
    };
    if ok { Ok(()) } else { Err(format!("{} could not open it.", if cfg!(target_os = "macos") { "macOS" } else { "Windows" })) }
}

#[cfg(windows)]
/// Where Code.exe may be: next to the bin folder of each `code.cmd` on PATH, then the two default installs.
pub fn code_candidates(path: &str, local: Option<String>, program_files: Option<String>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = path.split(';').filter(|d| !d.trim().is_empty())
        .filter(|d| Path::new(d.trim()).join("code.cmd").is_file())
        .filter_map(|d| Path::new(d.trim()).parent().map(|install| install.join("Code.exe"))).collect();
    all.extend([local.map(|l| Path::new(&l).join("Programs").join("Microsoft VS Code")), program_files.map(|p| Path::new(&p).join("Microsoft VS Code"))]
        .into_iter().flatten().map(|d| d.join("Code.exe")));
    all
}

#[cfg(windows)]
/// One command-line argument: in quotes, with a trailing backslash doubled so it does not escape the closing quote.
/// Windows paths cannot contain `"`.
pub fn quote(arg: &str) -> String {
    let tail = arg.len() - arg.trim_end_matches('\\').len();
    format!("\"{arg}{}\"", "\\".repeat(tail))
}

/// The main window's new outer size and position when it does not fit the work area (x, y, width, height), else None.
/// `outer` includes the title bar; the size is shrunk to the work area and the window centred in it.
pub fn fit(work: (i32, i32, u32, u32), pos: (i32, i32), outer: (u32, u32)) -> Option<((u32, u32), (i32, i32))> {
    let (wx, wy, ww, wh) = work;
    let inside = pos.0 >= wx && pos.1 >= wy && pos.0 + outer.0 as i32 <= wx + ww as i32 && pos.1 + outer.1 as i32 <= wy + wh as i32;
    if inside { return None }
    let size = (outer.0.min(ww), outer.1.min(wh));
    Some((size, (wx + (ww - size.0) as i32 / 2, wy + (wh - size.1) as i32 / 2)))
}

/// Before the main window is shown: on a small or scaled screen (1080p at 150%) it must not reach under the taskbar.
pub(crate) fn fit_main(app: &tauri::App) {
    let Some(main) = app.get_webview_window("main") else { return };
    let Ok(Some(screen)) = main.current_monitor().map(|m| m.or_else(|| main.primary_monitor().ok().flatten())) else { return };
    let (Ok(pos), Ok(outer), Ok(inner)) = (main.outer_position(), main.outer_size(), main.inner_size()) else { return };
    let work = screen.work_area();
    let Some(((w, h), (x, y))) = fit((work.position.x, work.position.y, work.size.width, work.size.height), (pos.x, pos.y), (outer.width, outer.height)) else { return };
    // set_size sets the inner size: take off what the frame and title bar add
    let _ = main.set_size(PhysicalSize::new(inner.width.saturating_sub(outer.width - w), inner.height.saturating_sub(outer.height - h)));
    let _ = main.set_position(PhysicalPosition::new(x, y));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test] fn quotes_one_argument() {
        assert_eq!(quote(r"C:\work\kaido"), r#""C:\work\kaido""#);
        assert_eq!(quote(r"C:\"), r#""C:\\""#);
        assert_eq!(quote(r"D:\my files\a & b"), r#""D:\my files\a & b""#);
    }
    #[cfg(windows)]
    #[test] fn code_falls_back_to_the_default_installs() {
        let all = code_candidates(r"C:\nowhere-kaido-test;;", Some(r"C:\Users\t\AppData\Local".into()), Some(r"C:\Program Files".into()));
        assert_eq!(all, vec![PathBuf::from(r"C:\Users\t\AppData\Local\Programs\Microsoft VS Code\Code.exe"), PathBuf::from(r"C:\Program Files\Microsoft VS Code\Code.exe")]);
        assert!(code_candidates("", None, None).is_empty());
    }
    #[test] fn fits_the_work_area() {
        let work = (0, 0, 1920, 1008); // 1080p at 150%, taskbar below
        assert_eq!(fit(work, (100, 80), (1905, 1116)), Some(((1905, 1008), (7, 0))));
        assert_eq!(fit(work, (100, 80), (1400, 900)), None);
        assert_eq!(fit(work, (100, 200), (1400, 900)), Some(((1400, 900), (260, 54)))); // fits, but its bottom was under the taskbar
        assert_eq!(fit((1920, 0, 1280, 680), (1950, 20), (1300, 700)), Some(((1280, 680), (1920, 0)))); // second screen
    }
}
