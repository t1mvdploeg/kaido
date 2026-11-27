//! The Windows side of the Sidekicks window: what is in front, and showing, moving and click-through
//! without ever activating the window.
//!
//! Why not Tauri's show(), set_position() and set_ignore_cursor_events() once the window is up: tao re-applies
//! its own window flags on each of those, and that ends in ShowWindow(SW_SHOW) (which activates) or, while tao
//! thinks the window is hidden, in ShowWindow(SW_HIDE). So tao keeps believing the window is hidden, and these
//! calls change the window directly. tao's own hide() still works (SW_HIDE).

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

pub struct Front { pub hwnd: isize, pub rect: [i32; 4] } // left, top, right, bottom

/// The desktop and the taskbars: in front, but never "an app in full screen".
pub fn is_shell(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

/// The foreground window; None when there is none, when it is Kaido's own or when it is the shell.
pub fn front() -> Option<Front> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() { return None }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() { return None }
        let mut buf = [0u16; 64];
        let len = GetClassNameW(h, &mut buf);
        if is_shell(&String::from_utf16_lossy(&buf[..len.max(0) as usize])) { return None }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        Some(Front { hwnd: h.0 as isize, rect: [r.left, r.top, r.right, r.bottom] })
    }
}

/// Show without taking the focus.
pub fn show_quietly(hwnd: isize) {
    let h = HWND(hwnd as _);
    unsafe {
        // A tool window stays out of Alt+Tab; set on every show because tao may rewrite the styles.
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_TOOLWINDOW.0 as isize);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
}

/// Whether the window is on screen, asked of Windows: after show_quietly tao still thinks it is hidden.
pub fn is_shown(hwnd: isize) -> bool { unsafe { IsWindowVisible(HWND(hwnd as _)).as_bool() } }

/// Hide directly: tao's hide() does nothing while it believes the window is hidden already.
pub fn hide(hwnd: isize) { unsafe { let _ = ShowWindow(HWND(hwnd as _), SW_HIDE); } }

/// Move the top-left corner to (x, y) in screen pixels; size, z-order and focus stay.
pub fn place(hwnd: isize, x: i32, y: i32) {
    unsafe { let _ = SetWindowPos(HWND(hwnd as _), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
}

/// Move and resize in one step, in screen pixels; z-order and focus stay.
pub fn bounds(hwnd: isize, x: i32, y: i32, w: u32, h: u32) {
    unsafe { let _ = SetWindowPos(HWND(hwnd as _), None, x, y, w as i32, h as i32, SWP_NOZORDER | SWP_NOACTIVATE); }
}

/// Clicks fall through to what is below (true) or land in the window (false); the same bits tao sets.
pub fn pass_through(hwnd: isize, on: bool) {
    let h = HWND(hwnd as _);
    let bits = (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as isize;
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let _ = SetWindowLongPtrW(h, GWL_EXSTYLE, if on { ex | bits } else { ex & !bits });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn shell_windows_are_not_apps() {
        assert!(is_shell("Progman") && is_shell("WorkerW") && is_shell("Shell_TrayWnd"));
        assert!(!is_shell("Chrome_WidgetWin_1") && !is_shell(""));
    }
}
