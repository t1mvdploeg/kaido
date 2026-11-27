use kaido_deck as deck;
pub mod sessions;
pub mod board;
pub mod focus;
pub mod asks;
pub mod settings;
pub mod secret;
pub mod stats;
pub mod launch;
pub mod projects;
pub mod app;
pub mod shell;
#[cfg(windows)]
pub mod win;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
pub mod win;
pub mod bubbles;
pub mod pets;
pub mod ambient;
pub mod night;
pub mod setup;
pub mod actions;

use base64::Engine;
use board::{Action, Board};
use deck::device::{spawn, DeckCommand, DeckEvent};
use asks::{summary, Ask, Decision};
use sessions::{claude_dir, codex::{codex_dir, CodexSource}, limits::read_claude, process::is_live_claude, registry, transcript::title_of, Agent, ClaudeSource};
#[cfg(not(target_os = "macos"))] use sessions::codex::focus_hint;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use settings::Settings;
use stats::{AskRecord, Day, Outcome};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, RunEvent, State};

pub(crate) struct Shared {
    pub(crate) board: Mutex<Board>,
    pub(crate) connected: AtomicBool,
    pub(crate) quitting: AtomicBool,
    /// Open permission questions: ask id -> the hook connection waiting for a press.
    /// Lock order: `pending` before `board`.
    pub(crate) pending: Mutex<HashMap<u64, Sender<Decision>>>,
    next_ask: AtomicU64,
    // End locks: copy out and release before taking another lock.
    pub(crate) settings: Mutex<Settings>,
    pub(crate) data_dir: OnceLock<PathBuf>,
    pub(crate) today: Mutex<Day>,
    /// The pid whose detail the main window shows.
    pub(crate) selected: Mutex<Option<u32>>,
}

impl Shared {
    pub(crate) fn new() -> Self {
        Shared {
            board: Mutex::new(Board::new()), connected: AtomicBool::new(false), quitting: AtomicBool::new(false),
            pending: Mutex::new(HashMap::new()), next_ask: AtomicU64::new(1),
            settings: Mutex::new(Settings::default()), data_dir: OnceLock::new(), today: Mutex::new(Day::default()), selected: Mutex::new(None),
        }
    }
}

/// Runs on the hook's connection thread: put the question on the deck and wait for a press (at most WAIT_MS).
/// None means "no decision": the normal prompt appears in the session's own window.
pub(crate) fn handle_ask(shared: &Arc<Shared>, ask: Ask, alive: &dyn Fn() -> bool) -> Option<Decision> {
    let (enabled, wait_s, model, api_key) = { let s = shared.settings.lock().unwrap(); (s.asks_enabled, s.ask_wait_s, s.summary_model.id(), s.own_key()) };
    let api_key = api_key.or_else(summary::api_key);
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    if !enabled || shared.board.lock().unwrap().quiet_until(now_ms).is_some() { return None }
    // One deadline for the whole hook, window check included, so it stays well inside curl's 35 s.
    let deadline = std::time::Instant::now() + Duration::from_secs(wait_s as u64);
    // Codex may send its own id; the thread id is also the end of the rollout's file name.
    let thread = ask.transcript_path.strip_suffix(".jsonl").and_then(|p| p.get(p.len().saturating_sub(36)..)).map(str::to_string);
    let (id, agent, pid, cwd, name, project) = {
        let board = shared.board.lock().unwrap();
        board.session_by_id(&ask.session_id)
            .or_else(|| thread.as_deref().filter(|_| ask.agent == Agent::Codex).and_then(|t| board.session_by_id(t)))
            .map(|s| (s.id.clone(), s.agent, s.pid, s.cwd.clone(), s.name.clone(), s.project.clone()))
    }?;
    let in_front = match agent {
        Agent::Claude => {
            focus::claude_in_front(pid, &cwd, title_of(&claude_dir(), &id).as_deref(), is_desktop(pid))
        }
        Agent::Codex => {
            #[cfg(target_os = "macos")]
            { focus::codex_in_front(&cwd, codex_host_of(&id)) }
            #[cfg(not(target_os = "macos"))]
            {
                let (terminal, tab) = focus_hint(&codex_dir(), &id).unwrap_or((false, None));
                focus::codex_in_front(&cwd, terminal, tab.as_deref())
            }
        }
    };
    if in_front { return None }
    let ask_id = shared.next_ask.fetch_add(1, Ordering::Relaxed);
    let (command, tool, fallback) = (summary::command(&ask.tool_name, &ask.tool_input), ask.tool_name.clone(), summary::fallback(&ask.tool_name, &ask.tool_input));
    let (tx, rx) = std::sync::mpsc::channel();
    {
        let mut pending = shared.pending.lock().unwrap();
        pending.insert(ask_id, tx);
        let mut board = shared.board.lock().unwrap();
        board.set_ask(&id, ask_id, fallback.clone());
        board.set_command(ask_id, tool.clone(), command.clone());
    }
    if let Some(key) = api_key {
        let (later, session) = (shared.clone(), id.clone());
        std::thread::spawn(move || {
            let Some(text) = summary::summarize(&ask, &key, model) else { return };
            // Only while the question is still open, so an answered one does not come back.
            let pending = later.pending.lock().unwrap();
            if pending.contains_key(&ask_id) { later.board.lock().unwrap().set_summary(&session, ask_id, text); }
        });
    }
    // Wait in short slices: stop as soon as the hook hangs up (turn interrupted) or the sender is dropped ("open" pressed).
    let mut decision = None;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() { break }
        match rx.recv_timeout(left.min(Duration::from_millis(500))) {
            Ok(d) => { decision = Some(d); break }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => if !alive() { break },
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let title = {
        let mut pending = shared.pending.lock().unwrap();
        pending.remove(&ask_id);
        let mut board = shared.board.lock().unwrap();
        let title = board.ask_text(ask_id).unwrap_or(fallback);
        board.clear_ask(ask_id);
        title
    };
    let outcome = match decision { Some(Decision::Allow) => Outcome::Approved, Some(Decision::Deny) => Outcome::Denied, None => Outcome::Unanswered };
    shared.today.lock().unwrap().record_ask(AskRecord { at_ms: SystemTime::now().duration_since(UNIX_EPOCH).map_or(now_ms, |d| d.as_millis() as u64), name, project, title, tool, command, outcome });
    decision
}

pub(crate) struct Deck(pub(crate) Sender<DeckCommand>);

/// Whether the Claude session `pid` runs in the Claude desktop app, read from its session file.
fn is_desktop(pid: u32) -> bool {
    std::fs::read_to_string(claude_dir().join("sessions").join(format!("{pid}.json"))).ok()
        .and_then(|t| registry::parse(&t)).is_some_and(|r| r.entrypoint == "claude-desktop")
}

#[cfg(target_os = "macos")]
fn codex_host_of(id: &str) -> focus::mac::CodexHost {
    focus::mac::codex_host(&sessions::codex::originator(&codex_dir(), id).unwrap_or_default())
}

/// Focus a session's window on its own thread (UI Automation is slow and needs its own COM apartment).
pub(crate) fn focus_pid(shared: &Shared, pid: u32) {
    // Going to the window: its open question goes back there, so the session does not wait for the deck.
    let (target, released) = {
        let board = shared.board.lock().unwrap();
        let s = board.session(pid);
        (s.map(|s| (s.agent, s.pid, s.cwd.clone(), s.id.clone())), s.and_then(|s| board.ask_of(&s.id)))
    };
    if let Some(id) = released {
        // Dropping the sender ends the hook's wait at once with no decision.
        let mut pending = shared.pending.lock().unwrap();
        pending.remove(&id);
        shared.board.lock().unwrap().clear_ask(id);
    }
    if let Some((agent, pid, cwd, id)) = target {
        // Two quick presses must not finish out of order: one focus at a time, and only the latest press acts.
        static FOCUSING: Mutex<()> = Mutex::new(());
        static LATEST: AtomicU64 = AtomicU64::new(0);
        let me = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            let _one = FOCUSING.lock().unwrap_or_else(|e| e.into_inner());
            if LATEST.load(Ordering::SeqCst) != me { return }
            match agent {
            Agent::Claude => {
                if is_desktop(pid) { return focus::focus_desktop(&id) }
                let title = title_of(&claude_dir(), &id);
                focus::focus_session(pid, &cwd, title.as_deref());
            }
            Agent::Codex => {
                #[cfg(target_os = "macos")]
                focus::focus_codex(&cwd, codex_host_of(&id));
                #[cfg(not(target_os = "macos"))]
                {
                    let (terminal, tab) = focus_hint(&codex_dir(), &id).unwrap_or((false, None));
                    focus::focus_codex(&cwd, terminal, tab.as_deref());
                }
            }
            }
        });
    }
}

/// Ctrl+Alt+K: the session that has waited longest comes to the front, like "open" on its page; when nobody waits, Kaido's main window.
pub(crate) fn set_hotkey(shared: &Arc<Shared>, app: &tauri::AppHandle, on: bool) {
    let (shared, app) = (shared.clone(), app.clone());
    win::hotkey::set(on, move || {
        let (shared, app) = (shared.clone(), app.clone());
        // Off the loop's thread: window calls go through the main thread, which may be joining this loop (save_settings).
        std::thread::spawn(move || {
            let pid = shared.board.lock().unwrap().longest_waiting();
            match pid { Some(pid) => focus_pid(&shared, pid), None => shell::open_main(&app, None, None) }
        });
    });
}

fn press_slot(shared: &Shared, slot: u8) {
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let action = shared.board.lock().unwrap().press(slot, now_ms);
    match action {
        Action::Focus(pid) => focus_pid(shared, pid),
        // The question had just run out: no confirmation for a decision that reached no one.
        Action::Decide(id, d) => if !app::send_decision(shared, id, d) { shared.board.lock().unwrap().cancel_confirm(); },
        Action::Launch(project, agent) => if let Err(e) = app::launch(shared, &project, agent) { eprintln!("Kaido: {e}") },
        Action::None => {}
    }
}

#[tauri::command]
fn press(slot: u8, shared: State<Arc<Shared>>) {
    press_slot(&shared, slot);
}

#[tauri::command]
fn deck_frame(keys: Vec<String>, deck: State<Deck>) {
    if keys.len() != 18 { return }
    let engine = base64::engine::general_purpose::STANDARD;
    let list = keys.iter().enumerate()
        .filter(|(_, k)| !k.is_empty())
        .filter_map(|(slot, k)| engine.decode(k).ok().map(|jpeg| (slot as u8, jpeg)))
        .collect();
    let _ = deck.0.send(DeckCommand::Frame(list));
}

pub fn run() {
    // Before the deck and the port: a second Kaido must not touch either.
    let Some(_one) = win::instance::claim("Local\\Kaido") else { eprintln!("Kaido is already running"); return };
    let shared = Arc::new(Shared::new());
    let hooks = shared.clone();
    if let Err(e) = asks::server::spawn(asks::PORT, move |ask, alive| handle_ask(&hooks, ask, alive)) {
        // Another Kaido (or something else) holds the port: run without questions on the deck.
        eprintln!("Kaido: no permission questions, port {} unavailable: {e}", asks::PORT);
    }
    let events = shared.clone();
    let deck = spawn(move |e| match e {
        DeckEvent::Connected => events.connected.store(true, Ordering::Relaxed),
        DeckEvent::Disconnected => events.connected.store(false, Ordering::Relaxed),
        DeckEvent::Press(slot) => press_slot(&events, slot),
    });
    // The release build aborts on a panic; blank the keys first so the deck does not keep showing a stale board.
    #[cfg(panic = "abort")]
    {
        let last = deck.clone();
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            default(info);
            let (ack_tx, ack_rx) = std::sync::mpsc::channel();
            if last.send(DeckCommand::Shutdown(ack_tx)).is_ok() { let _ = ack_rx.recv_timeout(Duration::from_millis(1000)); }
        }));
    }
    let ticker = shared.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--tray"])))
        .plugin(tauri_plugin_notification::init())
        .manage(shared)
        .manage(Deck(deck))
        .manage(pets::Overlay::default())
        .invoke_handler(tauri::generate_handler![
            press, deck_frame, app::select_session, app::decide, app::focus_session, app::projects, app::project_tree, app::new_session,
            app::get_settings, app::save_settings, app::hotkey_state, app::test_sound, app::set_quiet, app::seam_pattern, app::write_boot_logo, app::screensaver_now,
            shell::show_main, shell::hide_flyout, shell::flyout_height, shell::tray_icon, shell::set_autostart, setup::setup_status, actions::open_path,
            pets::pets_ready, pets::pets_solid, pets::pets_hold, pets::pets_drag, pets::pets_drop,
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory); // no Dock icon
            actions::fit_main(app); // before setup shows the window
            shell::setup(app)?;
            if let Some(pets) = app.get_webview_window("pets") {
                // Lives as long as Kaido; clicks fall through until the mouse is on a figure.
                pets.on_window_event(|e| if let tauri::WindowEvent::CloseRequested { api, .. } = e { api.prevent_close(); });
                let _ = pets.set_ignore_cursor_events(true);
                // Mac: on every Space, and never key (so a click on a figure does not take the focus from the app below).
                #[cfg(target_os = "macos")]
                { let _ = pets.set_visible_on_all_workspaces(true); let _ = pets.set_focusable(false); if let Some(h) = pets::native_id(&pets) { win::overlay::make_panel(h); } }
            }
            let handle = app.handle().clone();
            #[cfg(target_os = "macos")]
            focus::mac::set_notifier(handle.clone());
            if let Ok(dir) = app.path().app_data_dir() {
                let _ = ticker.data_dir.set(dir.clone());
                let settings = Settings::load(&dir.join("settings.json"));
                let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
                *ticker.today.lock().unwrap() = Day::load(&dir.join("stats"), stats::day_of(now_ms));
                let _ = app.state::<Deck>().0.send(DeckCommand::Brightness(night::effective_brightness(&settings)));
                *ticker.settings.lock().unwrap() = settings;
            }
            let hotkey = ticker.settings.lock().unwrap().hotkey;
            if hotkey { set_hotkey(&ticker, &handle, true); }
            // After the settings are loaded, so it does not show the Sidekicks for one tick when they are off.
            pets::spawn(handle.clone(), ticker.clone());
            // One thread sets the pace: 3 ticks per second, a scan on every third tick.
            std::thread::spawn(move || {
                let mut source = ClaudeSource::new(claude_dir(), is_live_claude);
                let mut codex = CodexSource::new(codex_dir(), sessions::process::is_held);
                let mut pulse = app::AppTick::new(ClaudeSource::new(claude_dir(), is_live_claude));
                let mut tick: u64 = 0;
                let mut cast: Vec<ambient::Cast> = vec![];
                while !ticker.quitting.load(Ordering::Relaxed) {
                    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
                    // Scan before locking: it does file and process I/O that must not stall presses or the UI.
                    let scan = tick % 3 == 0;
                    let want = if scan {
                        let board = ticker.board.lock().unwrap();
                        board.open_page().and_then(|pid| board.session(pid).map(|s| (pid, s.agent, s.id.clone())))
                    } else { None };
                    let scanned = scan.then(|| { let mut all = source.scan(); all.extend(codex.scan(now_ms)); all });
                    // After /clear the fresh scan already knows the new session id.
                    let want = want.map(|(pid, agent, id)| (pid, agent, scanned.as_ref().and_then(|v| v.iter().find(|s| s.pid == pid)).map_or(id, |s| s.id.clone())));
                    // Transcript reading is I/O too: do it before taking the lock.
                    let fresh = want.map(|(pid, agent, id)| (pid, match agent { Agent::Claude => source.details(&id), Agent::Codex => codex.details(&id) }));
                    let claude_limits = scan.then(|| read_claude(&claude_dir(), now_ms));
                    // Copy out and release before the board lock (end locks).
                    let cfg = ticker.settings.lock().unwrap().ambient();
                    if scan { cast = ticker.today.lock().unwrap().cast(5); }
                    let view = {
                        let mut board = ticker.board.lock().unwrap();
                        if scan { board.set_codex_limit(codex.limit()); }
                        if let Some((five, week)) = claude_limits { board.set_claude_limits(five, week); }
                        if let Some(sessions) = scanned { board.update(sessions); }
                        if let Some((pid, details)) = fresh { board.set_details(pid, details); }
                        board.expire(now_ms);
                        board.observe(tick);
                        board.ambient(tick, now_ms, &cfg, &cast);
                        board.view(tick, ticker.connected.load(Ordering::Relaxed), now_ms)
                    };
                    let _ = handle.emit("deck:render", view);
                    if let Some(limits) = claude_limits { pulse.step(&ticker, &handle, &source, &mut codex, now_ms, limits); }
                    tick += 1;
                    std::thread::sleep(Duration::from_millis(333));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Kaido");

    let exiting = app.state::<Arc<Shared>>().inner().clone();
    app.run(move |app, event| {
        if let RunEvent::ExitRequested { .. } = event {
            // Stop the ticker first: an emit racing the window teardown must not hang the exit.
            exiting.quitting.store(true, Ordering::Relaxed);
            app::save_today(&exiting);
            // Wait (at most 1.5 s) for the deck thread to confirm that the keys are blank.
            let (ack_tx, ack_rx) = std::sync::mpsc::channel();
            if app.state::<Deck>().0.send(DeckCommand::Shutdown(ack_tx)).is_ok() {
                let _ = ack_rx.recv_timeout(Duration::from_millis(1500));
            }
            // Closing a minimized window can hang the Tauri teardown; make sure the process still ends.
            std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(2)); std::process::exit(0) });
        }
    });
}
