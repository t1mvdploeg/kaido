//! Starts a program with arguments through the shell, without a console window.

use std::path::Path;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

/// ShellExecuteW "open" of `exe` with `args`; true when Windows started it (a result above 32).
pub fn with_args(exe: &Path, args: &str) -> bool {
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(exe.as_os_str()), &HSTRING::from(args), None, SW_SHOWNORMAL) };
    result.0 as isize > 32
}
