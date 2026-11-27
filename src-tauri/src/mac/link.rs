/// `open <url>`: true when macOS accepted the link.
pub fn open(url: &str) -> bool {
    std::process::Command::new("open").arg(url).status().is_ok_and(|s| s.success())
}
