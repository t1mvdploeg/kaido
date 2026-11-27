use serde::Serialize;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Project { pub name: String, pub title: String, pub path: String, #[serde(skip)] pub dir: PathBuf }

/// The link that opens a session in the Claude desktop app; only for a UUID, so nothing else gets into the link.
pub fn desktop_link(session_id: &str) -> Option<String> {
    crate::sessions::registry::is_uuid(session_id).then(|| format!("claude://code/continue?session={session_id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn desktop_link_only_for_a_session_id() {
        let id = "01a1c53e-678f-7460-85fa-a7a94f8a9d80";
        assert_eq!(desktop_link(id), Some(format!("claude://code/continue?session={id}")));
        for bad in ["last", "", "01a1c53e-678f-7460-85fa-a7a94f8a9d80&x=1", "01a1c53e-678f-7460-85fa-a7a94f8a9d8\"", "01a1c53e-678f-7460-85fa-a7a94f8a9d8 "] {
            assert_eq!(desktop_link(bad), None, "{bad}");
        }
    }
}
