use std::path::Path;

/// `open -a <exe> <args>`; true when macOS started it.
/// shortcut: `args` is one (quoted) path, as the VS Code action passes; split it when other callers need more.
pub fn with_args(exe: &Path, args: &str) -> bool {
    std::process::Command::new("open").arg("-a").arg(exe).arg(args.trim_matches('"')).status().is_ok_and(|s| s.success())
}
