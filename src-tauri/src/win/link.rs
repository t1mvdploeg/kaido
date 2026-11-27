//! Opens a link with the program Windows has registered for it.

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

/// ShellExecuteW "open"; true when Windows accepted the link (a result above 32).
pub fn open(url: &str) -> bool {
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    result.0 as isize > 32
}
