//! Brings a window to the foreground past the Windows foreground lock, without changing any system setting.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FLASHW_ALL, FLASHW_TIMERNOFG, FLASHWINFO, FlashWindowEx, GW_OWNER, GetForegroundWindow,
    GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};

use super::terminal::{process_table, top_windows};

/// Restore, Alt tap, SetForegroundWindow; then the AttachThreadInput variant; then flash and return false.
pub fn bring_to_front(hwnd: isize) -> bool {
    let h = HWND(hwnd as _);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        tap_alt();
        let _ = SetForegroundWindow(h);
        if GetForegroundWindow() == h {
            return true;
        }

        let foreground_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        if foreground_thread != 0
            && foreground_thread != me
            && AttachThreadInput(me, foreground_thread, true).as_bool()
        {
            let _ = SetForegroundWindow(h);
            let _ = BringWindowToTop(h);
            let _ = AttachThreadInput(me, foreground_thread, false);
        }
        if GetForegroundWindow() == h {
            return true;
        }

        let flash = FLASHWINFO {
            cbSize: size_of::<FLASHWINFO>() as u32,
            hwnd: h,
            dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG,
            uCount: 0,
            dwTimeout: 0,
        };
        let _ = FlashWindowEx(&flash);
        false
    }
}

/// Alt down and up as injected input, so this process counts as having received the last input.
fn tap_alt() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MENU, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    let size = size_of::<INPUT>() as i32;
    unsafe {
        // Never leave Alt held down: if only the press got through, send the release on its own.
        if SendInput(&inputs, size) == 1 {
            SendInput(&inputs[1..], size);
        }
    }
}

/// The current foreground window (0 when there is none). Read-only.
pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Exe name of the process that owns `hwnd`.
pub fn exe_of(hwnd: isize) -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(hwnd as _), Some(&mut pid)) };
    process_table().remove(&pid).map(|(_, exe)| exe)
}

/// VS Code titles look like `file - folder - Visual Studio Code`; match the folder as a whole segment.
fn title_has_folder(title: &str, folder: &str) -> bool {
    title.split(" - ").any(|p| p == folder)
}

/// The visible main window of `Code.exe` whose title has `folder` as a segment, only when exactly one matches.
pub fn editor_window(folder: &str) -> Option<isize> {
    if folder.is_empty() {
        return None;
    }
    let processes = process_table();
    let mut hits = top_windows().into_iter().filter(|&h| unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        IsWindowVisible(h).as_bool()
            && GetWindow(h, GW_OWNER).is_err()
            && processes.get(&pid).is_some_and(|(_, exe)| exe.eq_ignore_ascii_case("Code.exe"))
            && title_has_folder(&window_title(h), folder)
    });
    match (hits.next(), hits.next()) {
        (Some(h), None) => Some(h.0 as isize),
        _ => None,
    }
}

/// The first visible main window (no owner, with a title) of the program `exe`.
pub fn app_window(exe: &str) -> Option<isize> {
    let processes = process_table();
    top_windows().into_iter().find(|&h| unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        IsWindowVisible(h).as_bool()
            && GetWindow(h, GW_OWNER).is_err()
            && processes.get(&pid).is_some_and(|(_, e)| e.eq_ignore_ascii_case(exe))
            && !window_title(h).is_empty()
    }).map(|h| h.0 as isize)
}

fn window_title(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

#[cfg(test)]
mod tests {
    use super::title_has_folder;

    #[test] fn folder_matches_a_whole_title_segment() {
        assert!(title_has_folder("main.rs - kaido - Visual Studio Code", "kaido"));
        assert!(title_has_folder("kaido - Visual Studio Code", "kaido"));
        assert!(!title_has_folder("main.rs - kaido-private - Visual Studio Code", "kaido"));
    }
}
