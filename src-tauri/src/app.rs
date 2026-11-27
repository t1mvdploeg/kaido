use crate::asks::Decision;
use crate::board::{look_key, SessionView};
use crate::bubbles::{Bubble, Bubbles};
use crate::launch::Project;
use crate::projects::{self, Node};
use crate::sessions::{codex::CodexSource, details::{effort_blocks, model_label, tokens_label, Details}, git, limits::{Limit, Limits}, Agent, ClaudeSource, State};
use crate::settings::{FolderRole, Settings, SettingsIn, SettingsView};
use crate::stats::{day_of, AskRecord, Day, Live, Summary};
use crate::{win, Deck, Shared};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{atomic::Ordering, mpsc, Arc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State as Inject};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DetailView {
    pub pid: u32, pub model: String, pub effort: String, pub effort_blocks: u8, pub context_percent: u8,
    pub context: String, pub tokens_in: String, pub tokens_out: String, pub branch: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct AppState {
    pub now_ms: u64, pub connected: bool, pub sessions: Vec<SessionView>, pub limits: Limits,
    pub warn: Vec<&'static str>, pub today: Summary, pub answered: Vec<AskRecord>, pub detail: Option<DetailView>,
    pub bubbles: Vec<Bubble>, pub quiet_until_ms: Option<u64>,
}

const UNKNOWN: &str = "\u{2026}";

pub(crate) fn context_percent(d: &Details) -> u8 {
    if d.context_window == 0 { 0 } else { (d.context_tokens * 100 / d.context_window).min(100) as u8 }
}

pub(crate) fn detail_view(pid: u32, d: Option<&Details>, branch: Option<String>) -> DetailView {
    let Some(d) = d else {
        let u = || UNKNOWN.to_string();
        return DetailView { pid, model: u(), effort: u(), effort_blocks: 0, context_percent: 0, context: u(), tokens_in: u(), tokens_out: u(), branch };
    };
    let percent = context_percent(d);
    DetailView {
        pid, model: d.model.as_deref().map_or_else(|| UNKNOWN.to_string(), model_label),
        effort: d.effort.clone().unwrap_or_else(|| UNKNOWN.to_string()), effort_blocks: d.effort.as_deref().map_or(0, effort_blocks),
        context_percent: percent, context: format!("{}/{}", tokens_label(d.context_tokens), tokens_label(d.context_window)),
        tokens_in: tokens_label(d.input_tokens), tokens_out: tokens_label(d.output_tokens), branch,
    }
}

/// Keys of the limits at or above the warning threshold; empty when the warning is off.
pub(crate) fn warn_keys(l: &Limits, s: &Settings) -> Vec<&'static str> {
    if !s.limit_warning { return Vec::new() }
    [("claude_five", l.claude_five), ("claude_week", l.claude_week), ("codex_week", l.codex_week)].into_iter()
        .filter(|(_, v)| v.is_some_and(|v| v.percent >= s.limit_warning_percent)).map(|(k, _)| k).collect()
}

pub(crate) fn newly_waiting(before: &HashSet<u32>, now: &HashSet<u32>) -> bool { now.iter().any(|p| !before.contains(p)) }

/// The one route for a decision (deck and app). The sender leaves `pending`, so a second decision reaches no one.
pub(crate) fn send_decision(shared: &Shared, ask: u64, d: Decision) -> bool {
    shared.pending.lock().unwrap().remove(&ask).is_some_and(|tx| tx.send(d).is_ok())
}

pub(crate) fn launch(shared: &Shared, project: &str, agent: Agent) -> Result<(), String> {
    let settings = shared.settings.lock().unwrap().clone();
    launch_in(&std::env::home_dir().ok_or("No home folder")?, &settings, project, agent)
}

fn launch_in(home: &Path, settings: &Settings, project: &str, agent: Agent) -> Result<(), String> {
    let p = projects::current(settings, home).into_iter().find(|p| p.name == project).ok_or_else(|| format!("Unknown project: {project}"))?;
    win::terminal::open(&p.dir, agent).map_err(|e| format!("Could not open {}: {e}", if cfg!(target_os = "macos") { "Terminal" } else { "Windows Terminal" }))
}

fn save_day(shared: &Shared, day: &Day) {
    if let Some(dir) = shared.data_dir.get() {
        if let Err(e) = day.save(&dir.join("stats")) { eprintln!("Kaido: could not save the day: {e}"); }
    }
}

/// Called on exit.
pub(crate) fn save_today(shared: &Shared) {
    let day = shared.today.lock().unwrap().clone();
    save_day(shared, &day);
}

/// What the ticker keeps between scans.
pub struct AppTick {
    detail_source: ClaudeSource, projects_at: u64, waiting: HashSet<u32>, warn: Vec<&'static str>, first: bool, saved_at: u64, bubbles: Bubbles, bright: Option<u8>,
}

impl AppTick {
    pub(crate) fn new(detail_source: ClaudeSource) -> Self {
        Self { detail_source, projects_at: 0, waiting: HashSet::new(), warn: Vec::new(), first: true, saved_at: 0, bubbles: Bubbles::default(), bright: None }
    }

    /// One scan: limits, projects, session list, detail, day statistics, sound and the `app:state` event. Holds no lock across file work.
    pub(crate) fn step(&mut self, shared: &Shared, handle: &AppHandle, source: &ClaudeSource, codex: &mut CodexSource, now_ms: u64, (five, week): (Option<Limit>, Option<Limit>)) {
        let settings = shared.settings.lock().unwrap().clone();
        let codex_week = codex.limit().filter(|(_, resets)| *resets > now_ms).map(|(percent, resets_ms)| Limit { percent, resets_ms });
        let limits = Limits { claude_five: five, claude_week: week, codex_week };
        if self.projects_at == 0 || now_ms.saturating_sub(self.projects_at) >= 10_000 {
            self.projects_at = now_ms;
            if let Some(home) = std::env::home_dir() {
                let names = projects::current(&settings, &home).into_iter().map(|p| p.name).collect();
                shared.board.lock().unwrap().set_projects(names);
            }
        }
        let mut sessions = shared.board.lock().unwrap().sessions_view();
        for s in &mut sessions {
            s.line = match s.agent { Agent::Claude => source.last_line(&s.id), Agent::Codex => codex.last_line(&s.id) };
            let d = match s.agent { Agent::Claude => self.detail_source.context(&s.id), Agent::Codex => codex.details(&s.id) };
            s.context_percent = d.filter(|d| d.context_window > 0).map(|d| context_percent(&d));
        }
        let ids: Vec<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
        self.detail_source.keep_contexts(&ids);
        let selected = *shared.selected.lock().unwrap();
        let detail = selected.and_then(|pid| {
            let Some(s) = sessions.iter().find(|s| s.pid == pid) else {
                let mut sel = shared.selected.lock().unwrap();
                if *sel == Some(pid) { *sel = None }
                return None;
            };
            let d = match s.agent { Agent::Claude => self.detail_source.details(&s.id), Agent::Codex => codex.details(&s.id) };
            Some(detail_view(pid, d.as_ref(), git::branch(Path::new(&s.cwd))))
        });
        let live: Vec<Live> = sessions.iter().map(|s| Live { key: look_key(s.pid, s.started_ms), name: s.name.clone(), project: s.project.clone(), agent: s.agent, state: s.state }).collect();
        let (summary, answered, old_day, due) = {
            let mut today = shared.today.lock().unwrap();
            let old = (today.day != day_of(now_ms)).then(|| std::mem::replace(&mut *today, Day { day: day_of(now_ms), ..Day::default() }));
            today.record(now_ms, &live);
            today.sample(now_ms, five.map(|l| l.percent), week.map(|l| l.percent), codex_week.map(|l| l.percent));
            let due = now_ms.saturating_sub(self.saved_at) >= 60_000;
            (today.summary(), today.answered(8), old, due.then(|| today.clone()))
        };
        if let Some(old) = old_day { save_day(shared, &old); }
        if let Some(day) = due { self.saved_at = now_ms; save_day(shared, &day); }
        let waiting: HashSet<u32> = sessions.iter().filter(|s| s.state == State::Waiting).map(|s| s.pid).collect();
        let bright = crate::night::effective_brightness(&settings);
        if self.bright != Some(bright) {
            self.bright = Some(bright);
            let _ = handle.state::<Deck>().0.send(crate::deck::device::DeckCommand::Brightness(bright));
        }
        let warn = warn_keys(&limits, &settings);
        let louder = newly_waiting(&self.waiting, &waiting) || warn.iter().any(|k| !self.warn.contains(k));
        let quiet_until_ms = shared.board.lock().unwrap().quiet_until(now_ms);
        if settings.sound && !self.first && louder && quiet_until_ms.is_none() && !crate::night::active(&settings) { win::sound::play(); }
        let bubbles = self.bubbles.step(now_ms, &sessions, &limits, &warn);
        self.waiting = waiting;
        self.warn = warn.clone();
        self.first = false;
        let connected = shared.connected.load(Ordering::Relaxed);
        let _ = handle.emit("app:state", AppState { now_ms, connected, sessions, limits, warn, today: summary, answered, detail, bubbles, quiet_until_ms });
    }
}

#[tauri::command]
pub(crate) fn select_session(pid: Option<u32>, shared: Inject<Arc<Shared>>) { *shared.selected.lock().unwrap() = pid; }

#[tauri::command]
pub(crate) fn decide(ask: u64, allow: bool, shared: Inject<Arc<Shared>>) -> bool {
    let sent = send_decision(&shared, ask, if allow { Decision::Allow } else { Decision::Deny });
    shared.board.lock().unwrap().clear_ask(ask);
    sent
}

#[tauri::command]
pub(crate) fn focus_session(pid: u32, shared: Inject<Arc<Shared>>) { crate::focus_pid(&shared, pid); }

#[tauri::command(async)] // scans folders: off the main thread, or every window freezes on a big root
pub(crate) fn projects(shared: Inject<Arc<Shared>>) -> Vec<Project> {
    let settings = shared.settings.lock().unwrap().clone();
    std::env::home_dir().map(|h| projects::current(&settings, &h)).unwrap_or_default()
}

/// The folder tree for a root that may not be saved yet.
#[tauri::command(async)] // scans folders: off the main thread, or every window freezes on a big root
pub(crate) fn project_tree(root: String, folders: BTreeMap<String, FolderRole>) -> Result<Vec<Node>, String> {
    let home = std::env::home_dir().ok_or("No home folder")?;
    projects::scan(&projects::expand(&root, &home), &folders)
}

#[tauri::command(async)] // scans folders: off the main thread, or every window freezes on a big root
pub(crate) fn new_session(project: String, agent: Agent, shared: Inject<Arc<Shared>>) -> Option<String> { launch(&shared, &project, agent).err() }

#[tauri::command]
pub(crate) fn get_settings(app: AppHandle, shared: Inject<Arc<Shared>>) -> SettingsView {
    let env_key = crate::asks::summary::api_key().is_some();
    shared.settings.lock().unwrap().view(crate::shell::autostart(&app), env_key)
}

#[tauri::command]
pub(crate) fn save_settings(settings: SettingsIn, app: AppHandle, shared: Inject<Arc<Shared>>, deck: Inject<Deck>) -> Result<SettingsView, String> {
    let (was, now) = {
        let mut s = shared.settings.lock().unwrap();
        let was = s.hotkey;
        s.apply(settings);
        (was, s.clone())
    };
    if now.hotkey != was { crate::set_hotkey(&shared, &app, now.hotkey); }
    if let Some(dir) = shared.data_dir.get() { now.save(&dir.join("settings.json")).map_err(|e| format!("Could not save settings: {e}"))?; }
    let _ = deck.0.send(crate::deck::device::DeckCommand::Brightness(crate::night::effective_brightness(&now)));
    let view = now.view(crate::shell::autostart(&app), crate::asks::summary::api_key().is_some());
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

/// "on", "off" or "taken" (another app holds Ctrl+Alt+K).
#[tauri::command]
pub(crate) fn hotkey_state() -> &'static str { win::hotkey::state() }

#[tauri::command]
pub(crate) fn set_quiet(on: bool, shared: Inject<Arc<Shared>>) {
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    shared.board.lock().unwrap().set_quiet(on, now_ms);
}

#[tauri::command]
pub(crate) fn test_sound() { win::sound::play(); }

#[tauri::command]
pub(crate) fn screensaver_now(kind: crate::settings::Saver, shared: Inject<Arc<Shared>>) { shared.board.lock().unwrap().show_saver(kind); }

#[tauri::command]
pub(crate) fn seam_pattern(on: bool, shared: Inject<Arc<Shared>>) { shared.board.lock().unwrap().set_pattern(on); }

/// `jpeg`: base64 from the webview, or null for an all-black logo. The deck's boot-logo command is not known yet, so this stops with a clear text before anything is sent.
#[tauri::command]
pub(crate) fn write_boot_logo(jpeg: Option<String>, shared: Inject<Arc<Shared>>, deck: Inject<Deck>) -> Option<String> {
    use base64::Engine;
    if !shared.connected.load(Ordering::Relaxed) { return Some("Deck not connected".into()) }
    let data = jpeg.map(|j| base64::engine::general_purpose::STANDARD.decode(j).unwrap_or_default()).unwrap_or_default();
    if crate::deck::protocol::logo_packets(&data).is_none() { return Some("Not supported on this deck".into()) }
    let (tx, rx) = mpsc::channel();
    if deck.0.send(crate::deck::device::DeckCommand::BootLogo(data, tx)).is_err() { return Some("Deck not connected".into()) }
    match rx.recv_timeout(Duration::from_secs(20)) { Ok(true) => None, _ => Some("Writing failed".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asks::{Ask, Decision};
    use crate::sessions::{limits::{Limit, Limits}, details::{effort_blocks, model_label, tokens_label, Details}, Agent, Session, State};
    use crate::{handle_ask, Shared};
    use std::collections::HashSet;
    use std::sync::Arc;

    #[test] fn detail_view_labels() {
        let d = Details { model: Some("claude-opus-5-5".into()), effort: Some("high".into()), context_tokens: 124_000, context_window: 200_000, input_tokens: 2_100_000, output_tokens: 310_000 };
        assert_eq!(detail_view(7, Some(&d), Some("main".into())), DetailView {
            pid: 7, model: model_label("claude-opus-5-5"), effort: "high".into(), effort_blocks: effort_blocks("high"), context_percent: 62,
            context: "124k/200k".into(), tokens_in: tokens_label(2_100_000), tokens_out: tokens_label(310_000), branch: Some("main".into()),
        });
        let none = detail_view(7, None, None);
        assert_eq!((none.model.as_str(), none.effort.as_str(), none.context.as_str(), none.tokens_in.as_str(), none.tokens_out.as_str()), ("…", "…", "…", "…", "…"));
        assert_eq!(none.context_percent, 0);
    }

    #[test] fn warn_keys_at_threshold() {
        let s = Settings { limit_warning_percent: 80, ..Settings::default() };
        let l = |p| Some(Limit { percent: p, resets_ms: 1 });
        assert_eq!(warn_keys(&Limits { claude_five: l(80), claude_week: None, codex_week: l(79) }, &s), vec!["claude_five"]);
        assert!(warn_keys(&Limits { claude_five: l(99), ..Limits::default() }, &Settings { limit_warning: false, ..s.clone() }).is_empty());
        assert!(warn_keys(&Limits::default(), &s).is_empty());
    }

    #[test] fn newly_waiting_rule() {
        let set = |v: &[u32]| v.iter().copied().collect::<HashSet<u32>>();
        assert!(newly_waiting(&set(&[]), &set(&[1])));
        assert!(!newly_waiting(&set(&[1]), &set(&[1])));
        assert!(!newly_waiting(&set(&[1, 2]), &set(&[2])));
        assert!(newly_waiting(&set(&[1]), &set(&[2])));
    }

    #[test] fn a_second_decision_reaches_no_one() {
        let shared = Shared::new();
        let (tx, rx) = std::sync::mpsc::channel();
        shared.pending.lock().unwrap().insert(7, tx);
        assert!(send_decision(&shared, 7, Decision::Allow));
        assert_eq!(rx.try_recv(), Ok(Decision::Allow));
        assert!(!send_decision(&shared, 7, Decision::Deny));
        assert!(rx.try_recv().is_err());
        assert!(!send_decision(&shared, 99, Decision::Allow));
    }

    #[test] fn disabled_asks_answer_nothing() {
        let shared = Arc::new(Shared::new());
        shared.board.lock().unwrap().update(vec![Session {
            id: "s".into(), agent: Agent::Claude, pid: 1, cwd: "C:/w/demo".into(), project: "demo".into(), name: "demo".into(),
            state: State::Busy, since_ms: 0, started_ms: 0,
        }]);
        shared.settings.lock().unwrap().asks_enabled = false;
        let ask = Ask { agent: Agent::Claude, session_id: "s".into(), transcript_path: String::new(), tool_name: "Bash".into(), tool_input: serde_json::json!({}) };
        assert_eq!(handle_ask(&shared, ask, &|| true), None);
        assert_eq!(shared.board.lock().unwrap().ask_of("s"), None);
    }

    #[test] fn unknown_project_does_not_launch() {
        let home = std::env::temp_dir().join(format!("kaido-app-launch-{}", std::process::id()));
        std::fs::create_dir_all(home.join("work/here")).unwrap();
        let settings = Settings { project_root: Some("~/work".into()), ..Settings::default() };
        assert_eq!(launch_in(&home, &settings, "no-such-project-xyz", Agent::Claude), Err("Unknown project: no-such-project-xyz".to_string()));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
