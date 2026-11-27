use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Record {
    pub pid: u32,
    pub session_id: String,
    pub cwd: String,
    pub proc_start: String,
    pub entrypoint: String,
    pub status: String,
    pub status_updated_at: Option<u64>,
    pub started_at: Option<u64>,
}

pub(crate) fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

pub fn parse(json: &str) -> Option<Record> {
    let v: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let session_id = s("sessionId").filter(|id| is_uuid(id))?;
    Some(Record {
        pid: u32::try_from(v.get("pid")?.as_u64()?).ok()?,
        session_id,
        cwd: s("cwd").filter(|c| !c.is_empty())?,
        proc_start: s("procStart").filter(|c| !c.is_empty())?,
        entrypoint: s("entrypoint").unwrap_or_default(),
        status: s("status").unwrap_or_default(),
        status_updated_at: v.get("statusUpdatedAt").and_then(Value::as_u64),
        started_at: v.get("startedAt").and_then(Value::as_u64),
    })
}
