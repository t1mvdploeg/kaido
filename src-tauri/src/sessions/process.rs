#[cfg(windows)]
use windows::core::PWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[cfg(windows)]
fn open(pid: u32) -> Option<HANDLE> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok() }
}

#[cfg(windows)]
fn creation_of(h: HANDLE) -> Option<u64> {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).ok()? };
    Some(((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64)
}

#[cfg(windows)]
pub fn creation_filetime(pid: u32) -> Option<u64> {
    let h = open(pid)?;
    let t = creation_of(h);
    unsafe { let _ = CloseHandle(h); }
    t
}

/// True while some process holds `path` open (an exclusive open fails with a sharing violation).
/// Codex leaves lock files behind after a session closes; only a held one means the session is open.
/// shortcut: Windows only; macOS needs another check (flock or lsof) when Kaido goes there.
#[cfg(windows)]
pub fn is_held(path: &std::path::Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    match std::fs::OpenOptions::new().read(true).share_mode(0).open(path) {
        Ok(_) => false,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        // ERROR_SHARING_VIOLATION (32), or anything else that keeps us out: count it as held.
        Err(_) => true,
    }
}

/// True when the pid is a running claude.exe that started at exactly `proc_start` (FILETIME).
#[cfg(windows)]
pub fn is_live_claude(pid: u32, proc_start: &str) -> bool {
    let Ok(want) = proc_start.trim().parse::<u64>() else { return false };
    let Some(h) = open(pid) else { return false };
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let name_ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() }
        && String::from_utf16_lossy(&buf[..len as usize]).rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("claude.exe"));
    let ok = name_ok && creation_of(h) == Some(want);
    unsafe { let _ = CloseHandle(h); }
    ok
}

/// True while some process holds an flock on `path`. Codex leaves lock files behind after a session closes.
/// shortcut: assumes Codex locks with flock (std File::lock does on Unix); no open session on the Mac to confirm with lsof, check when one shows.
#[cfg(target_os = "macos")]
pub fn is_held(path: &std::path::Path) -> bool {
    use std::os::fd::AsRawFd;
    let Ok(f) = std::fs::File::open(path) else { return false };
    // Got the lock: nobody else held it (released when `f` drops). Refused: held.
    unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) != 0 }
}

/// Process name and start time (epoch seconds) of a pid.
#[cfg(target_os = "macos")]
fn proc_info(pid: u32) -> Option<(String, i64)> {
    let mut i: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let n = unsafe { libc::proc_pidinfo(pid as libc::c_int, libc::PROC_PIDTBSDINFO, 0, &mut i as *mut _ as *mut libc::c_void, size) };
    if n != size { return None }
    let raw = if i.pbi_name[0] != 0 { &i.pbi_name[..] } else { &i.pbi_comm[..] };
    let bytes: Vec<u8> = raw.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    Some((String::from_utf8_lossy(&bytes).into_owned(), i.pbi_start_tvsec as i64))
}

/// Epoch seconds as `ps` lstart in UTC: "Fri Nov 27 07:57:50 2026" (day padded with a space).
#[cfg(target_os = "macos")]
fn lstart_utc(epoch_s: i64) -> String {
    let (days, secs) = (epoch_s.div_euclid(86400), epoch_s.rem_euclid(86400));
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {} {:2} {:02}:{:02}:{:02} {}", DAYS[days.rem_euclid(7) as usize], MONTHS[(m - 1) as usize], d, secs / 3600, secs % 3600 / 60, secs % 60, y)
}

/// The app's bundled CLI is named `claude`; the native install runs `~/.local/share/claude/versions/<version>`.
#[cfg(target_os = "macos")]
fn is_claude_exe(name: &str, path: &str) -> bool {
    name == "claude" || path.ends_with(&format!("/claude/versions/{name}"))
}

#[cfg(target_os = "macos")]
fn exe_path(pid: u32) -> String {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let n = unsafe { libc::proc_pidpath(pid as libc::c_int, buf.as_mut_ptr() as *mut libc::c_void, buf.len() as u32) };
    String::from_utf8_lossy(&buf[..n.max(0) as usize]).into_owned()
}

/// True when the pid is a running `claude` process that started at `proc_start` (UTC, as in the session file).
#[cfg(target_os = "macos")]
pub fn is_live_claude(pid: u32, proc_start: &str) -> bool {
    proc_info(pid).is_some_and(|(name, start)| lstart_utc(start) == proc_start.trim() && is_claude_exe(&name, &exe_path(pid)))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    #[test] fn lstart_format() {
        assert_eq!(lstart_utc(1795766270), "Fri Nov 27 07:57:50 2026");
        assert_eq!(lstart_utc(1780300800), "Mon Jun  1 08:00:00 2026");
    }
    #[test] fn claude_by_name_or_versioned_binary() {
        assert!(is_claude_exe("claude", ""));
        assert!(is_claude_exe("2.1.332", "/Users/x/.local/share/claude/versions/2.1.332"));
        assert!(is_claude_exe("2.2.0", "/Users/x/.local/share/claude/versions/2.2.0")); // the name changes with every update
        assert!(!is_claude_exe("2.1.332", "/opt/other/2.1.332"));
        assert!(!is_claude_exe("node", "/usr/local/bin/node"));
    }
    #[test] fn own_process_is_not_claude() {
        let (name, start) = proc_info(std::process::id()).unwrap();
        assert_ne!(name, "claude");
        assert!(!is_live_claude(std::process::id(), &lstart_utc(start)));
        assert!(!is_live_claude(4_000_000, "Fri Nov 27 07:57:50 2026"));
        assert!(exe_path(std::process::id()).starts_with('/'));
    }
    #[test] fn held_lock() {
        use std::os::fd::AsRawFd;
        let p = std::env::temp_dir().join(format!("kaido-held-{}.lock", std::process::id()));
        let f = std::fs::File::create(&p).unwrap();
        assert!(unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } == 0);
        assert!(is_held(&p));
        drop(f);
        assert!(!is_held(&p));
        assert!(!is_held(&p.with_extension("missing")));
        std::fs::remove_file(&p).unwrap();
    }
}
