//! Projects from a root folder the user picked: a tree to show, and the flat list to start sessions in.
use crate::launch::Project;
use crate::settings::{FolderRole, Settings};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MARKERS: [&str; 5] = ["package.json", "Cargo.toml", "CLAUDE.md", "pyproject.toml", "go.mod"];
const MAX_DEPTH: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Node { pub path: String, pub name: String, pub role: FolderRole, pub guessed: bool, pub children: Vec<Node> }

/// `~` and `~/x` mean the home folder.
pub fn expand(root: &str, home: &Path) -> PathBuf {
    let r = root.trim();
    match r.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with(['/', '\\']) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(r),
    }
}

fn guess(dir: &Path) -> FolderRole {
    if dir.join(".git").exists() || MARKERS.iter().any(|m| dir.join(m).is_file()) { FolderRole::Project } else { FolderRole::Group }
}

fn scan_dir(dir: &Path, prefix: &str, depth: usize, folders: &BTreeMap<String, FolderRole>) -> Vec<Node> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && n != "node_modules" && n != "target").collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.into_iter().map(|name| {
        let path = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        let own = folders.get(&path).copied();
        let role = own.unwrap_or_else(|| guess(&dir.join(&name)));
        let children = if role == FolderRole::Group && depth < MAX_DEPTH { scan_dir(&dir.join(&name), &path, depth + 1, folders) } else { Vec::new() };
        Node { path, name, role, guessed: own.is_none(), children }
    }).collect()
}

/// The tree under `root`; an ignored folder stays in it (so it can be turned back on) but has no children.
pub fn scan(root: &Path, folders: &BTreeMap<String, FolderRole>) -> Result<Vec<Node>, String> {
    if !root.is_dir() { return Err(format!("Folder not found: {}", root.display())) }
    Ok(scan_dir(root, "", 1, folders))
}

fn collect<'a>(nodes: &'a [Node], out: &mut Vec<&'a Node>) {
    for n in nodes {
        match n.role { FolderRole::Project => out.push(n), FolderRole::Group => collect(&n.children, out), FolderRole::Ignore => {} }
    }
}

/// Folder name; on a clash `parent/name` (or the whole path when that clashes too). A `;` would split the `wt` command.
pub fn project_list(root: &Path, nodes: &[Node]) -> Vec<Project> {
    let mut all = Vec::new();
    collect(nodes, &mut all);
    all.retain(|n| !n.path.contains(';') && !root.to_string_lossy().contains(';'));
    let mut count: HashMap<&str, usize> = HashMap::new();
    for n in &all { *count.entry(n.name.as_str()).or_default() += 1; }
    let mut out: Vec<Project> = Vec::new();
    for n in &all {
        let parts: Vec<&str> = n.path.split('/').collect();
        let cands = if count[n.name.as_str()] > 1 { vec![parts[parts.len().saturating_sub(2)..].join("/"), n.path.clone()] } else { vec![n.name.clone()] };
        if let Some(name) = cands.into_iter().find(|c| !out.iter().any(|p| &p.name == c)) {
            out.push(Project { title: n.name.clone(), name, path: n.path.clone(), dir: root.join(&n.path) });
        }
    }
    out
}

fn touched(dir: &Path) -> SystemTime {
    let m = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    m(dir.to_path_buf()).into_iter().chain(m(dir.join(".git"))).max().unwrap_or(SystemTime::UNIX_EPOCH)
}

/// The list to start sessions in, most recently touched first: from the project root (empty without one).
pub fn current(settings: &Settings, home: &Path) -> Vec<Project> {
    let mut v = match &settings.project_root {
        Some(r) => { let root = expand(r, home); scan(&root, &settings.project_folders).map(|n| project_list(&root, &n)).unwrap_or_default() }
        None => Vec::new(),
    };
    v.sort_by_cached_key(|p| std::cmp::Reverse(touched(&p.dir)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kaido-projects-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn mk(root: &Path, rel: &str) { fs::create_dir_all(root.join(rel)).unwrap(); }
    fn proj(root: &Path, rel: &str) { mk(root, rel); fs::write(root.join(rel).join("package.json"), "").unwrap(); }
    fn find<'a>(n: &'a [Node], path: &str) -> &'a Node {
        n.iter().find_map(|x| if x.path == path { Some(x) } else if path.starts_with(&format!("{}/", x.path)) { Some(find(&x.children, path)) } else { None }).unwrap()
    }
    fn roles(pairs: &[(&str, FolderRole)]) -> BTreeMap<String, FolderRole> { pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect() }

    #[test] fn guesses_roles_and_skips_noise() {
        let r = tmp("guess");
        mk(&r, "app/.git"); mk(&r, "clients/acme/.git"); mk(&r, ".hidden"); mk(&r, "node_modules"); mk(&r, "target"); proj(&r, "tool");
        let t = scan(&r, &BTreeMap::new()).unwrap();
        assert_eq!(t.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["app", "clients", "tool"]);
        assert_eq!((find(&t, "app").role, find(&t, "app").guessed), (FolderRole::Project, true));
        assert_eq!(find(&t, "tool").role, FolderRole::Project);
        assert_eq!(find(&t, "clients").role, FolderRole::Group);
        assert_eq!(find(&t, "clients/acme").role, FolderRole::Project);
        assert!(scan(&r.join("nope"), &BTreeMap::new()).unwrap_err().starts_with("Folder not found"));
        fs::remove_dir_all(&r).unwrap();
    }

    #[test] fn own_roles_win_and_ignore_removes_everything_under() {
        let r = tmp("own");
        proj(&r, "clients/acme"); proj(&r, "clients/beta"); proj(&r, "old/x");
        let t = scan(&r, &roles(&[("old", FolderRole::Ignore), ("clients/beta", FolderRole::Ignore)])).unwrap();
        assert!(!find(&t, "old").guessed && find(&t, "old").children.is_empty());
        assert_eq!(find(&t, "clients/beta").role, FolderRole::Ignore);
        assert_eq!(project_list(&r, &t).into_iter().map(|p| p.name).collect::<Vec<_>>(), ["acme"]);
        let t = scan(&r, &roles(&[("clients", FolderRole::Project)])).unwrap();
        assert!(find(&t, "clients").children.is_empty()); // a project has no children
        fs::remove_dir_all(&r).unwrap();
    }

    #[test] fn groups_nest_three_levels() {
        let r = tmp("depth");
        mk(&r, "a/b/c/d/e");
        let t = scan(&r, &BTreeMap::new()).unwrap();
        assert_eq!(find(&t, "a/b/c").role, FolderRole::Group);
        assert!(find(&t, "a/b/c").children.is_empty()); // level 4 is not listed
        fs::remove_dir_all(&r).unwrap();
    }

    #[test] fn name_clashes_and_semicolons() {
        let r = tmp("clash");
        for p in ["clients/acme/site", "clients/globex/site", "solo", "odd;one"] { proj(&r, p); }
        let list = project_list(&r, &scan(&r, &roles(&[("clients", FolderRole::Group), ("clients/acme", FolderRole::Group), ("clients/globex", FolderRole::Group)])).unwrap());
        let mut names: Vec<_> = list.iter().map(|p| p.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["acme/site", "globex/site", "solo"]);
        assert_eq!(list.iter().find(|p| p.name == "solo").unwrap().dir, r.join("solo"));
        fs::remove_dir_all(&r).unwrap();
    }

    #[test] fn newest_first_and_empty_without_a_root() {
        let home = tmp("home");
        let root = home.join("work");
        proj(&root, "old");
        std::thread::sleep(std::time::Duration::from_millis(50));
        proj(&root, "new");
        let mut s = Settings { project_root: Some("~/work".into()), ..Settings::default() };
        let names = |s: &Settings| current(s, &home).into_iter().map(|p| p.name).collect::<Vec<_>>();
        assert_eq!(names(&s), ["new", "old"]);
        s.project_root = None;
        assert!(names(&s).is_empty());
        fs::remove_dir_all(&home).unwrap();
    }
}
