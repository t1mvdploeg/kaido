use serde::Serialize;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Limit { pub percent: u8, pub resets_ms: u64 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Limits { pub claude_five: Option<Limit>, pub claude_week: Option<Limit>, pub codex_week: Option<Limit> }

fn window(v: &Value, now_ms: u64) -> Option<Limit> {
    let used = v["used_percentage"].as_f64()?;
    let resets_ms = (v["resets_at"].as_f64()? * 1000.0) as u64;
    // Past its reset the reading is old.
    (resets_ms > now_ms).then(|| Limit { percent: used.round().clamp(0.0, 100.0) as u8, resets_ms })
}

/// (five hour, seven day) from `<claude dir>/usage-limits.json`; `resets_at` there is in seconds.
pub fn read_claude(claude_dir: &Path, now_ms: u64) -> (Option<Limit>, Option<Limit>) {
    let v: Value = std::fs::read_to_string(claude_dir.join("usage-limits.json")).ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
    let rl = &v["rate_limits"];
    (window(&rl["five_hour"], now_ms), window(&rl["seven_day"], now_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kaido-test-limits-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test] fn reads_usage_limits() {
        let d = temp("ok");
        std::fs::write(d.join("usage-limits.json"), r#"{"bijgewerkt":1,"rate_limits":{"five_hour":{"used_percentage":23.6,"resets_at":2000},"seven_day":{"used_percentage":14,"resets_at":900}}}"#).unwrap();
        // The week reading is past its reset: old.
        assert_eq!(read_claude(&d, 1_000_000), (Some(Limit { percent: 24, resets_ms: 2_000_000 }), None));
        std::fs::write(d.join("usage-limits.json"), r#"{"rate_limits":{"five_hour":{"used_percentage":130,"resets_at":2000}}}"#).unwrap();
        assert_eq!(read_claude(&d, 0).0.unwrap().percent, 100);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test] fn missing_or_broken_limits_are_none() {
        let d = temp("bad");
        assert_eq!(read_claude(&d, 0), (None, None));
        std::fs::write(d.join("usage-limits.json"), "{").unwrap();
        assert_eq!(read_claude(&d, 0), (None, None));
        std::fs::write(d.join("usage-limits.json"), r#"{"bijgewerkt":1}"#).unwrap();
        assert_eq!(read_claude(&d, 0), (None, None));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
