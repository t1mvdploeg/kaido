use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::GetTimeZoneInformation;

/// Local minute of the day (0..1440).
pub fn local_minute() -> u16 {
    let t = unsafe { GetLocalTime() };
    t.wMinute + t.wHour * 60
}

/// Local time minus UTC in milliseconds (includes daylight saving), from the zone's bias: one call, no race between two clocks.
pub fn local_offset_ms() -> i64 {
    let mut z = Default::default();
    let id = unsafe { GetTimeZoneInformation(&mut z) };
    let extra = match id { 1 => z.StandardBias, 2 => z.DaylightBias, _ => 0 }; // 1 = standard, 2 = daylight
    -(z.Bias + extra) as i64 * 60_000
}
