use std::path::{Path, PathBuf};

/// Branch of the repo around `cwd` (a short hash when detached), read from `HEAD`; no git process.
pub fn branch(cwd: &Path) -> Option<String> {
    let dot = cwd.ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    let git_dir: PathBuf = if dot.is_dir() { dot } else {
        // A worktree: `.git` is a file with `gitdir: <path>`.
        let t = std::fs::read_to_string(&dot).ok()?;
        let p = Path::new(t.trim().strip_prefix("gitdir:")?.trim());
        if p.is_absolute() { p.to_path_buf() } else { dot.parent()?.join(p) }
    };
    let head = std::fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(name) if !name.is_empty() => Some(name.to_string()),
        Some(_) => None,
        None if head.len() >= 7 && head.bytes().all(|b| b.is_ascii_hexdigit()) => Some(head[..7].to_string()),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn branch_of_repo_worktree_and_detached() {
        let d = std::env::temp_dir().join(format!("kaido-test-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let repo = d.join("repo");
        std::fs::create_dir_all(repo.join(".git").join("worktrees").join("wt")).unwrap();
        std::fs::create_dir_all(repo.join("src").join("deep")).unwrap();
        std::fs::write(repo.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(branch(&repo.join("src").join("deep")), Some("main".into()));
        let wt = d.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        let gitdir = repo.join(".git").join("worktrees").join("wt");
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
        std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/fase-3-app\n").unwrap();
        assert_eq!(branch(&wt), Some("fase-3-app".into()));
        std::fs::write(repo.join(".git").join("HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        assert_eq!(branch(&repo), Some("0123456".into()));
        let loose = d.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        assert_eq!(branch(&loose), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
