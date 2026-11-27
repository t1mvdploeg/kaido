//! One Kaido at a time: a named mutex that Windows releases when the process ends.
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// Holds the mutex; dropping it lets the next Kaido start.
pub struct Claim(HANDLE);

impl Drop for Claim {
    fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } }
}

/// None when another process (or an earlier claim here) already holds `name`.
pub fn claim(name: &str) -> Option<Claim> {
    let handle = unsafe { CreateMutexW(None, false, &HSTRING::from(name)) }.ok()?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { let _ = CloseHandle(handle); }
        return None;
    }
    Some(Claim(handle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_claim_fails() {
        let name = format!("Local\\Kaido-test-{}", std::process::id());
        let first = claim(&name);
        assert!(first.is_some());
        assert!(claim(&name).is_none());
        drop(first);
        assert!(claim(&name).is_some());
    }
}
