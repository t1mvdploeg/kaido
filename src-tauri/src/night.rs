//! Night mode: the quiet window and the deck brightness inside it. The clock is the only Windows call.
use crate::settings::Settings;

const NIGHT_PCT: u8 = 10;
const RAMP_MIN: u32 = 5;

/// `minute`, `start`, `end`: minutes after midnight. Crosses midnight when start > end; start == end is never.
pub fn inside(minute: u16, start: u16, end: u16) -> bool {
    let (m, s, e) = (minute % 1440, start % 1440, end % 1440);
    if s == e { false } else if s < e { (s..e).contains(&m) } else { m >= s || m < e }
}

/// Brightness to send: dims over the first 5 minutes of the window, climbs back over the 5 after it.
pub fn brightness(user: u8, minute: u16, start: u16, end: u16) -> u8 {
    let low = NIGHT_PCT.min(user) as i32;
    let (user_i, m, s, e) = (user as i32, minute as i32 % 1440, start as i32 % 1440, end as i32 % 1440);
    if s == e { return user; }
    let (since_start, len, since_end) = ((m - s).rem_euclid(1440), (e - s).rem_euclid(1440), (m - e).rem_euclid(1440));
    let step = |n: i32| (user_i - low) * n.min(RAMP_MIN as i32) / RAMP_MIN as i32;
    let v = if since_start < len { user_i - step(since_start) } else if since_end < RAMP_MIN as i32 { low + step(since_end) } else { user_i };
    v.clamp(low, user_i) as u8
}

pub fn active(s: &Settings) -> bool { s.night && inside(crate::win::clock::local_minute(), s.night_start_min, s.night_end_min) }

/// What the deck should get now.
pub fn effective_brightness(s: &Settings) -> u8 {
    if s.night { brightness(s.brightness, crate::win::clock::local_minute(), s.night_start_min, s.night_end_min) } else { s.brightness }
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: u16 = 60;

    #[test]
    fn window_within_a_day() {
        assert!(!inside(9 * H - 1, 9 * H, 17 * H));
        assert!(inside(9 * H, 9 * H, 17 * H));
        assert!(inside(17 * H - 1, 9 * H, 17 * H));
        assert!(!inside(17 * H, 9 * H, 17 * H));
    }

    #[test]
    fn window_across_midnight() {
        let (s, e) = (23 * H, 7 * H);
        assert!(!inside(23 * H - 1, s, e));
        assert!(inside(23 * H, s, e));
        assert!(inside(0, s, e));
        assert!(inside(7 * H - 1, s, e));
        assert!(!inside(7 * H, s, e));
        assert!(!inside(12 * H, s, e));
    }

    #[test]
    fn equal_times_never() {
        assert!(!inside(0, 5 * H, 5 * H));
        assert!(!inside(5 * H, 5 * H, 5 * H));
        assert_eq!(brightness(80, 5 * H, 5 * H, 5 * H), 80);
    }

    #[test]
    fn ramps_down_and_up() {
        let (s, e) = (23 * H, 7 * H);
        assert_eq!(brightness(80, 22 * H, s, e), 80);
        assert_eq!(brightness(80, s, s, e), 80);
        assert_eq!(brightness(80, s + 1, s, e), 66);
        assert_eq!(brightness(80, s + 4, s, e), 24);
        assert_eq!(brightness(80, s + 5, s, e), 10);
        assert_eq!(brightness(80, 3 * H, s, e), 10);
        assert_eq!(brightness(80, e - 1, s, e), 10);
        assert_eq!(brightness(80, e, s, e), 10);
        assert_eq!(brightness(80, e + 1, s, e), 24);
        assert_eq!(brightness(80, e + 5, s, e), 80);
    }

    #[test]
    fn never_outside_user_value_and_floor() {
        for user in [0u8, 5, 10, 11, 100] {
            for m in 0..1440u16 {
                let b = brightness(user, m, 23 * H, 7 * H);
                assert!(b <= user && b >= NIGHT_PCT.min(user), "{user} {m} {b}");
            }
        }
    }
}
