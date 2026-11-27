//! Finds the Windows Terminal window that hosts a process and selects its tab.

use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationSelectionItemPattern,
    TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_SelectionItemPatternId,
    UIA_TabItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowThreadProcessId,
};
use windows::core::{BOOL, Interface};

/// `pid` itself, then its parents. At most 32, and it stops at a cycle.
pub fn ancestors(parents: &HashMap<u32, u32>, pid: u32) -> Vec<u32> {
    let mut chain = vec![pid];
    while chain.len() < 32 {
        match parents.get(chain.last().unwrap()) {
            Some(p) if *p != 0 && !chain.contains(p) => chain.push(*p), // pid 0 is the idle process, not an ancestor
            _ => break,
        }
    }
    chain
}

/// `ancestors` with the real process table.
pub fn ancestors_of(pid: u32) -> Vec<u32> {
    ancestors(&parents(&process_table()), pid)
}

/// Walks up from `pid` through `parents` and returns the first owner window found.
/// At most 32 steps, so a cycle in stale parent data cannot hang.
pub fn ancestor_with_window(parents: &HashMap<u32, u32>, owners: &HashMap<u32, isize>, pid: u32) -> Option<isize> {
    let mut current = pid;
    for _ in 0..32 {
        if let Some(&owner) = owners.get(&current) {
            return Some(owner);
        }
        current = *parents.get(&current)?;
    }
    None
}

/// Drops Claude Code's spinner: the first word and the space after it, only when that word is one character.
pub fn strip_spinner(name: &str) -> &str {
    match name.split_once(' ') {
        Some((first, rest)) if first.chars().count() == 1 => rest,
        _ => name,
    }
}

/// Whether the tab name `name` is `title`, with or without spinner.
pub fn tab_is(name: Option<&str>, title: &str) -> bool {
    name.is_some_and(|n| n == title || strip_spinner(n) == title)
}

/// Index of the tab whose name is `title` (with or without spinner), only when exactly one matches.
pub fn pick_tab(names: &[String], title: &str) -> Option<usize> {
    let mut hits = names
        .iter()
        .enumerate()
        .filter(|(_, n)| tab_is(Some(n), title))
        .map(|(i, _)| i);
    match (hits.next(), hits.next()) {
        (Some(i), None) => Some(i),
        _ => None,
    }
}

/// The Windows Terminal window hosting `pid`: the owner of the `PseudoConsoleWindow`
/// that belongs to `pid` or its nearest ancestor (the shell that created the conpty).
pub fn host_window(pid: u32) -> Option<isize> {
    ancestor_with_window(&parents(&process_table()), &console_owners(), pid)
}

/// The Windows Terminal windows (without duplicates) hosting a Codex CLI.
pub fn codex_hosts() -> Vec<isize> {
    let table = process_table();
    let (parents, owners) = (parents(&table), console_owners());
    let mut hosts = Vec::new();
    for pid in codex_cli_pids(&table) {
        if let Some(h) = ancestor_with_window(&parents, &owners, pid) {
            if !hosts.contains(&h) { hosts.push(h); }
        }
    }
    hosts
}

/// Pids of Codex CLIs: `codex.exe` started by `node.exe` (codex.js). The app-server daemon has another parent.
pub fn codex_cli_pids(table: &HashMap<u32, (u32, String)>) -> Vec<u32> {
    let is = |pid: &u32, name: &str| table.get(pid).is_some_and(|(_, exe)| exe.eq_ignore_ascii_case(name));
    table.iter().filter(|(pid, (parent, _))| is(pid, "codex.exe") && is(parent, "node.exe")).map(|(&pid, _)| pid).collect()
}

fn parents(table: &HashMap<u32, (u32, String)>) -> HashMap<u32, u32> {
    table.iter().map(|(&p, &(parent, _))| (p, parent)).collect()
}

/// pid of each conpty client -> the Windows Terminal window that owns its `PseudoConsoleWindow`.
fn console_owners() -> HashMap<u32, isize> {
    top_windows()
        .into_iter()
        .filter(|&h| class_name(h) == "PseudoConsoleWindow")
        .filter_map(|h| {
            let owner = unsafe { GetWindow(h, GW_OWNER) }.ok()?;
            // Only Windows Terminal; other conpty hosts (VS Code) fall through to the editor lookup.
            if class_name(owner) != "CASCADIA_HOSTING_WINDOW_CLASS" {
                return None;
            }
            let mut console_pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut console_pid)) };
            Some((console_pid, owner.0 as isize))
        })
        .collect()
}

/// Selects the tab whose name matches `title` through UI Automation. The window need not be in front.
pub fn select_tab(hwnd: isize, title: &str) -> bool {
    with_com(|| {
        let Ok(tabs) = tab_items(hwnd) else { return false };
        let Some(i) = pick_tab(&names(&tabs), title) else { return false };
        unsafe {
            tabs[i]
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                .and_then(|p| p.Select())
                .is_ok()
        }
    })
}

/// Name of the selected tab of `hwnd` through UI Automation. Read-only: selects and focuses nothing.
pub fn selected_tab(hwnd: isize) -> Option<String> {
    with_com(|| {
        let tabs = tab_items(hwnd).ok()?;
        let tab = tabs.iter().find(|t| unsafe {
            t.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                .and_then(|p| p.CurrentIsSelected())
                .is_ok_and(|s| s.as_bool())
        })?;
        unsafe { tab.CurrentName() }.ok().map(|n| n.to_string())
    })
}

// shortcut: virtualized tabs (very many tabs) are not realized first, so they are not found; add VirtualizedItemPattern.Realize() if that shows up.
fn tab_items(hwnd: isize) -> windows::core::Result<Vec<IUIAutomationElement>> {
    unsafe {
        // A hung Windows Terminal must not stall a press or a waiting hook (UIA's own default is about 20 s).
        let uia2: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        uia2.SetConnectionTimeout(1000)?;
        uia2.SetTransactionTimeout(1000)?;
        let uia: IUIAutomation = uia2.cast()?;
        let window = uia.ElementFromHandle(HWND(hwnd as _))?;
        let is_tab = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TabItemControlTypeId.0))?;
        let found = window.FindAll(TreeScope_Descendants, &is_tab)?;
        (0..found.Length()?).map(|i| found.GetElement(i)).collect()
    }
}

fn names(tabs: &[IUIAutomationElement]) -> Vec<String> {
    tabs.iter().map(|t| unsafe { t.CurrentName() }.map(|n| n.to_string()).unwrap_or_default()).collect()
}

/// Runs `f` with COM initialized on this thread; uninitializes only if this call initialized it.
/// All COM objects must be dropped inside `f`.
fn with_com<T>(f: impl FnOnce() -> T) -> T {
    // RPC_E_CHANGED_MODE (thread already STA) is an error but COM is usable; then we must not uninitialize.
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let result = f();
    if hr.is_ok() {
        unsafe { CoUninitialize() };
    }
    result
}

/// pid -> (parent pid, exe name) for every running process.
pub(crate) fn process_table() -> HashMap<u32, (u32, String)> {
    let mut table = HashMap::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return table };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let exe = &entry.szExeFile;
            let len = exe.iter().position(|&c| c == 0).unwrap_or(exe.len());
            table.insert(entry.th32ProcessID, (entry.th32ParentProcessID, String::from_utf16_lossy(&exe[..len])));
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    table
}

/// All top-level windows.
pub(crate) fn top_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(h: HWND, list: LPARAM) -> BOOL {
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut list as *mut Vec<HWND> as isize));
    }
    list
}

fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test] fn walks_up_to_the_console_owner() {
        let parents = HashMap::from([(984, 3840), (3840, 2256), (2256, 8484)]);
        let owners = HashMap::from([(3840, 199774isize)]);
        assert_eq!(ancestor_with_window(&parents, &owners, 984), Some(199774));
        assert_eq!(ancestor_with_window(&parents, &HashMap::new(), 984), None);
        let ring = HashMap::from([(1, 2), (2, 1)]);
        assert_eq!(ancestor_with_window(&ring, &HashMap::new(), 1), None);
    }
    #[test] fn ancestors_stop_at_a_cycle() {
        let parents = HashMap::from([(984, 3840), (3840, 2256), (2256, 8484)]);
        assert_eq!(ancestors(&parents, 984), vec![984, 3840, 2256, 8484]);
        assert_eq!(ancestors(&HashMap::from([(1, 2), (2, 1)]), 1), vec![1, 2]);
        assert_eq!(ancestors(&HashMap::from([(5, 6), (6, 0)]), 5), vec![5, 6]);
        let chain: HashMap<u32, u32> = (1..200).map(|p| (p, p + 1)).collect();
        assert_eq!(ancestors(&chain, 1).len(), 32);
    }
    #[test] fn spinner_is_stripped() {
        assert_eq!(strip_spinner("◐ Neppe Streamdeck via USB"), "Neppe Streamdeck via USB");
        assert_eq!(strip_spinner("✳ Deck driver"), "Deck driver");
        assert_eq!(strip_spinner("Fix the bug"), "Fix the bug");
        assert_eq!(strip_spinner("PowerShell"), "PowerShell");
    }
    #[test] fn tab_is_picked_only_when_certain() {
        let tabs = vec!["◐ Deck driver".to_string(), "✳ Notes".to_string(), "PowerShell".to_string()];
        assert_eq!(pick_tab(&tabs, "Notes"), Some(1));
        assert_eq!(pick_tab(&tabs, "PowerShell"), Some(2));
        assert_eq!(pick_tab(&tabs, "Nothing"), None);
        let twins = vec!["◐ Same".to_string(), "✳ Same".to_string()];
        assert_eq!(pick_tab(&twins, "Same"), None);
        assert_eq!(pick_tab(&[], "Same"), None);
    }
    #[test] fn tab_matches_title() {
        assert!(tab_is(Some("◐ Deck driver"), "Deck driver"));
        assert!(tab_is(Some("Deck driver"), "Deck driver"));
        assert!(!tab_is(Some("✳ Other"), "Deck driver"));
        assert!(!tab_is(None, "Deck driver"));
    }
    #[test] fn picks_codex_clis_not_the_daemon() {
        let table = HashMap::from([
            (10, (5, "node.exe".to_string())),
            (11, (10, "codex.exe".to_string())),
            (12, (7, "codex.exe".to_string())),
            (7, (1, "explorer.exe".to_string())),
            (13, (10, "CODEX.EXE".to_string())),
        ]);
        let mut pids = codex_cli_pids(&table);
        pids.sort();
        assert_eq!(pids, vec![11, 13]);
    }
}
