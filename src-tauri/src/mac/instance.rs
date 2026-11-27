//! One Kaido at a time: an flock on `<app-data>/kaido.lock` that the OS releases when the process ends.
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::PathBuf;

/// Holds the lock; dropping it lets the next Kaido start.
pub struct Claim(#[allow(dead_code)] File);

/// Tests lock in a temp folder, not in the real app data.
fn dir() -> PathBuf {
    if cfg!(test) { return std::env::temp_dir().join("kaido-test-claims") }
    std::env::home_dir().unwrap_or_else(std::env::temp_dir).join("Library/Application Support/com.timvdploeg.kaido")
}

/// None when another process (or an earlier claim here) already holds `name`.
pub fn claim(name: &str) -> Option<Claim> {
    let dir = dir();
    std::fs::create_dir_all(&dir).ok()?;
    let name = name.strip_prefix("Local\\").unwrap_or(name).to_lowercase();
    let file = File::create(dir.join(format!("{name}.lock"))).ok()?;
    // Per open file, so a second claim in this process is refused too.
    (unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(Claim(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn second_claim_fails() {
        let a = claim("kaido-test-claim");
        assert!(a.is_some());
        assert!(claim("kaido-test-claim").is_none());
        drop(a);
        assert!(claim("kaido-test-claim").is_some());
    }
}
