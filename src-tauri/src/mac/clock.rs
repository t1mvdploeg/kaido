fn local_now() -> libc::tm {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    }
}

/// Local minute of the day (0..1440).
pub fn local_minute() -> u16 {
    let tm = local_now();
    (tm.tm_hour * 60 + tm.tm_min) as u16
}

/// Local time minus UTC in milliseconds (includes daylight saving).
pub fn local_offset_ms() -> i64 {
    local_now().tm_gmtoff as i64 * 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn minute_is_in_range() { assert!(local_minute() < 1440); }
    #[test] fn offset_matches_libc() {
        let tm = local_now();
        assert_eq!(local_offset_ms(), tm.tm_gmtoff as i64 * 1000);
        assert!(local_offset_ms().abs() <= 14 * 3_600_000);
    }
}
