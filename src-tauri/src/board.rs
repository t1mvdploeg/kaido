use crate::ambient::{widget_at, Cast, Config, Idle, Now, SaverView};
use crate::asks::Decision;
use crate::settings::Saver;
use crate::sessions::details::{effort_blocks, model_label, tokens_label, Details};
use crate::sessions::limits::Limit;
use crate::sessions::{Agent, Session, State};
use serde::Serialize;
use std::collections::HashMap;

pub const SESSION_SLOTS: [u8; 12] = [0, 1, 2, 3, 6, 7, 8, 9, 12, 13, 14, 15];
pub const KEY_WAITING: u8 = 4;
pub const KEY_BACK: u8 = 4;
pub const KEY_OPEN: u8 = 10;
pub const KEY_NEW: u8 = 10;
pub const KEY_NEXT: u8 = 16;
pub const KEY_QUIET: u8 = 16;
pub const QUIET_MS: u64 = 3_600_000;
pub const KEY_ASKS: u8 = 12;
pub const KEY_APPROVE: u8 = 13;
pub const KEY_DENY: u8 = 14;
pub const CONFIRM_MS: u64 = 1_000;
pub const PAGE_TIMEOUT_MS: u64 = 30_000;
/// Sessions close gaps only when the deck has not been pressed for this long and no page is open (Tim, 10 November).
pub const COMPACT_QUIET_MS: u64 = 3_000;
/// Ticks of the "done" celebration (sun down, sun up, jump and confetti) and of a press flash.
pub const DONE_TICKS: u64 = 24;
pub const FLASH_TICKS: u64 = 2;
const LAST: u8 = 15;
const FIRST_ELEVEN: &[u8] = &[0, 1, 2, 3, 6, 7, 8, 9, 12, 13, 14];

#[derive(Serialize, Debug, PartialEq, Clone)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SlotView {
    Blank,
    Session { agent: Agent, state: State, name: String, project: String, status: Option<String>, done_age: Option<u8>, look: String },
    More { count: usize },
    Control { icon: String, label: String, sub: String, active: bool },
    Model { state: State, model: String, agent: Agent },
    Effort { state: State, level: String, blocks: u8 },
    Context { state: State, percent: u8, tokens: String },
    /// Claude 5-hour and week limit; None is unknown.
    Limits { state: State, five: Option<Limit>, week: Option<Limit> },
    Limit { state: State, percent: Option<u8>, resets_ms: u64 },
    Time { state: State, elapsed: String, started_ms: u64 },
    Asks { state: State, text: String },
    Confirm { allow: bool },
    Project { name: String },
    Agent { agent: Agent },
    Pattern { part: u8 },
    Widget { id: String, part: u8 },
}

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
pub struct Flash { pub slot: u8, pub age: u8 }

#[derive(Serialize, Debug, Clone)]
pub struct DeckView { pub tick: u64, pub connected: bool, pub sessions: usize, pub slots: Vec<SlotView>, pub flash: Option<Flash>, pub saver: Option<SaverView> }

#[derive(Debug, PartialEq)]
pub enum Action { None, Focus(u32), Decide(u64, Decision), Launch(String, Agent) }

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct AskView {
    pub id: u64, pub text: String,
    /// The literal request (command, path, url), for the screens that show it in monospace.
    #[serde(skip_serializing_if = "String::is_empty")] pub command: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub tool: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct SessionView {
    #[serde(skip)] pub id: String,
    pub pid: u32, pub agent: Agent, pub state: State, pub name: String, pub project: String,
    pub cwd: String, pub since_ms: u64, pub started_ms: u64, pub ask: Option<AskView>, pub line: Option<String>,
    /// Random but fixed per session: `look_key(pid, started_ms)`.
    pub look: String, pub context_percent: Option<u8>,
}

pub fn look_key(pid: u32, started_ms: u64) -> String { format!("{pid}-{started_ms}") }

#[derive(Default)]
pub struct Board {
    sessions: HashMap<u32, Session>,
    key_of: HashMap<u32, u8>,
    queue: Vec<u32>,
    page: Option<Page>,
    /// When the page last closed by itself (timeout or session gone); the "waiting" key ignores presses right after.
    auto_closed_ms: Option<u64>,
    closed_by_update: bool,
    /// Codex weekly limit (used percent, reset in epoch ms); kept when the page closes.
    codex_limit: Option<(u8, u64)>,
    /// Claude (5 hour, week) limits from usage-limits.json.
    claude_limits: (Option<Limit>, Option<Limit>),
    /// Open permission question per session id: (ask id, summary). The last one set wins.
    asks: HashMap<String, (u64, String)>,
    /// The literal request per ask id.
    ask_commands: HashMap<u64, (String, String)>,
    /// Time of the last press on any key.
    last_press_ms: u64,
    /// Displayed state per pid at the previous `observe`.
    shown: HashMap<u32, State>,
    /// Tick at which a pid went from busy to done; the celebration runs from there.
    done_at: HashMap<u32, u64>,
    /// A press that has not met a tick yet.
    pressed: Option<u8>,
    /// The last press that met a tick: (slot, tick).
    flash: Option<(u8, u64)>,
    projects: Vec<String>,
    pattern: bool,
    picker: Option<Picker>,
    idle: Idle,
    /// The widget on the strip right now (set by `ambient`).
    widget: Option<String>,
    /// Chime and Kaido's answers to permission questions are off until this time (epoch ms).
    quiet_until_ms: Option<u64>,
}

/// Choosing a project and an agent on the deck.
#[derive(Clone)]
enum Step { List(usize), Agent(String, usize) }
struct Picker { step: Step, last_press_ms: u64 }
const PER_PAGE: usize = SESSION_SLOTS.len();

/// The open detail page of one session.
/// `confirm`: the key that was just pressed, whether it allowed, and when the confirmation ends.
struct Page { pid: u32, last_press_ms: u64, details: Option<Details>, confirm: Option<(u8, bool, u64)> }

pub fn format_since(elapsed_ms: u64) -> String {
    let min = elapsed_ms / 60_000;
    match min {
        0 => "<1 min".into(),
        1..=59 => format!("{min} min"),
        _ if min < 24 * 60 => format!("{} h", min / 60),
        _ => format!("{} d", min / (24 * 60)),
    }
}

impl Board {
    pub fn new() -> Self { Self::default() }

    /// The end of the quiet hour, or None when it is off or over.
    pub fn quiet_until(&self, now_ms: u64) -> Option<u64> { self.quiet_until_ms.filter(|t| *t > now_ms) }
    pub fn set_quiet(&mut self, on: bool, now_ms: u64) { self.quiet_until_ms = on.then_some(now_ms + QUIET_MS); }

    fn holder(&self, slot: u8) -> Option<&u32> {
        self.key_of.iter().find(|(_, k)| **k == slot).map(|(pid, _)| pid)
    }

    fn free_first_eleven(&self) -> Option<u8> {
        FIRST_ELEVEN.iter().copied().find(|s| self.holder(*s).is_none())
    }

    /// Fill freed keys from the queue; a single leftover takes key 15.
    fn settle(&mut self) {
        while !self.queue.is_empty() {
            let Some(slot) = self.free_first_eleven() else { break };
            let pid = self.queue.remove(0);
            self.key_of.insert(pid, slot);
        }
        if self.queue.len() == 1 && self.holder(LAST).is_none() {
            let pid = self.queue.remove(0);
            self.key_of.insert(pid, LAST);
        }
    }

    pub fn update(&mut self, sessions: Vec<Session>) {
        // A live process is unique by pid; its session id may change (/clear, /resume) without moving its key.
        self.sessions = sessions.into_iter().map(|s| (s.pid, s)).collect();
        self.key_of.retain(|pid, _| self.sessions.contains_key(pid));
        self.queue.retain(|pid| self.sessions.contains_key(pid));
        if self.page.as_ref().is_some_and(|p| !self.sessions.contains_key(&p.pid)) { self.page = None; self.closed_by_update = true; }
        self.settle();
        let mut new: Vec<&Session> = self.sessions.values()
            .filter(|s| !self.key_of.contains_key(&s.pid) && !self.queue.contains(&s.pid)).collect();
        new.sort_by(|a, b| (a.started_ms, &a.id).cmp(&(b.started_ms, &b.id)));
        let new: Vec<u32> = new.into_iter().map(|s| s.pid).collect();
        for pid in new {
            if let Some(slot) = self.free_first_eleven() {
                self.key_of.insert(pid, slot);
            } else if self.holder(LAST).is_none() && self.queue.is_empty() {
                self.key_of.insert(pid, LAST);
            } else {
                if let Some(on_last) = self.holder(LAST).cloned() {
                    self.key_of.remove(&on_last);
                    self.queue.insert(0, on_last);
                }
                self.queue.push(pid);
            }
        }
        self.settle();
    }

    /// Waiting sessions, longest waiting first.
    fn waiting(&self) -> Vec<&Session> {
        let mut w: Vec<&Session> = self.sessions.values().filter(|s| self.state_of(s) == State::Waiting).collect();
        w.sort_by(|a, b| (a.since_ms, &a.id).cmp(&(b.since_ms, &b.id)));
        w
    }

    /// A session with an open question counts as waiting, whatever its own state says.
    fn state_of(&self, s: &Session) -> State {
        if self.asks.contains_key(&s.id) { State::Waiting } else { s.state }
    }

    fn session_view(&self, s: &Session, tick: u64, now_ms: u64) -> SlotView {
        let state = self.state_of(s);
        SlotView::Session {
            agent: s.agent,
            state,
            name: s.name.clone(),
            project: s.project.clone(),
            status: (state != State::Waiting).then(|| format_since(now_ms.saturating_sub(s.since_ms))),
            done_age: self.done_at.get(&s.pid).and_then(|at| tick.checked_sub(*at)).filter(|a| *a < DONE_TICKS).map(|a| a as u8),
            look: look_key(s.pid, s.started_ms),
        }
    }

    /// Sessions on the session keys, in key order (the queue does not count).
    fn keyed(&self) -> Vec<u32> {
        SESSION_SLOTS.iter().filter_map(|k| self.holder(*k).copied()).collect()
    }

    fn next_after(&self, pid: u32) -> Option<u32> {
        let keyed = self.keyed();
        if keyed.len() < 2 { return None }
        let i = keyed.iter().position(|p| *p == pid).map_or(0, |i| i + 1);
        Some(keyed[i % keyed.len()])
    }

    fn page_view(&self, page: &Page, s: &Session, tick: u64, now_ms: u64) -> Vec<SlotView> {
        let mut slots = vec![SlotView::Blank; 18];
        let d = page.details.as_ref();
        let dots = || "…".to_string();
        let state = self.state_of(s);
        slots[0] = self.session_view(s, tick, now_ms);
        slots[1] = SlotView::Model { state, model: d.and_then(|d| d.model.as_deref()).map_or_else(dots, model_label), agent: s.agent };
        let effort = d.and_then(|d| d.effort.clone());
        slots[2] = SlotView::Effort { state, blocks: effort.as_deref().map_or(0, effort_blocks), level: effort.unwrap_or_else(dots) };
        slots[3] = match d {
            // A window of 0 means no reading yet (Codex before its first token count).
            Some(d) if d.context_window > 0 => SlotView::Context {
                state,
                percent: (d.context_tokens.saturating_mul(100).checked_div(d.context_window).unwrap_or(0)).min(100) as u8,
                tokens: format!("{}/{}", tokens_label(d.context_tokens), tokens_label(d.context_window)),
            },
            _ => SlotView::Context { state, percent: 0, tokens: dots() },
        };
        slots[6] = if s.agent == Agent::Codex {
            // Past the reset the old reading is stale; it updates only with new Codex activity.
            let (percent, resets_ms) = self.codex_limit.filter(|(_, r)| *r > now_ms).map_or((None, 0), |(p, r)| (Some(p), r));
            SlotView::Limit { state, percent, resets_ms }
        } else {
            SlotView::Limits { state, five: self.claude_limits.0, week: self.claude_limits.1 }
        };
        slots[7] = SlotView::Time { state, elapsed: if s.started_ms == 0 { "…".into() } else { format_since(now_ms.saturating_sub(s.started_ms)) }, started_ms: s.started_ms };
        if let Some((_, text)) = self.asks.get(&s.id) {
            slots[KEY_ASKS as usize] = SlotView::Asks { state, text: text.clone() };
            slots[KEY_APPROVE as usize] = SlotView::Control { icon: "approve".into(), label: "approve".into(), sub: "".into(), active: true };
            slots[KEY_DENY as usize] = SlotView::Control { icon: "deny".into(), label: "deny".into(), sub: "".into(), active: true };
        }
        if let Some((slot, allow, _)) = page.confirm { slots[slot as usize] = SlotView::Confirm { allow }; }
        slots[KEY_BACK as usize] = SlotView::Control { icon: "back".into(), label: "back".into(), sub: "to overview".into(), active: true };
        slots[KEY_OPEN as usize] = SlotView::Control { icon: "window".into(), label: "open".into(), sub: "window".into(), active: true };
        if let Some(next) = self.next_after(s.pid).and_then(|p| self.sessions.get(&p)) {
            slots[KEY_NEXT as usize] = SlotView::Control { icon: "next".into(), label: "next".into(), sub: next.name.clone(), active: true };
        }
        slots
    }

    pub fn view(&self, tick: u64, connected: bool, now_ms: u64) -> DeckView {
        let mut v = self.base_view(tick, connected, now_ms);
        v.saver = self.idle.view(tick);
        v
    }

    /// Once per tick, after `observe` and before `view`: the widget on the strip and the screensaver rules.
    pub fn ambient(&mut self, tick: u64, now_ms: u64, cfg: &Config, cast: &[Cast]) {
        let states: Vec<State> = self.sessions.values().map(|s| self.state_of(s)).collect();
        let mut pids: Vec<u32> = self.sessions.keys().copied().collect();
        pids.sort_unstable();
        let now = Now {
            waiting: states.iter().filter(|s| **s == State::Waiting).count(),
            busy: states.iter().filter(|s| **s == State::Busy).count(),
            open: self.page.is_some() || self.picker.is_some() || self.pattern,
            pids: &pids,
        };
        self.idle.step(tick, now_ms, &now, cfg, cast);
        self.widget = widget_at(&cfg.widgets, cfg.rotate_min, now_ms).map(str::to_string);
    }

    pub fn show_saver(&mut self, kind: Saver) { self.idle.show(kind); }

    fn base_view(&self, tick: u64, connected: bool, now_ms: u64) -> DeckView {
        if let Some(page) = &self.page {
            if let Some(s) = self.sessions.get(&page.pid) {
                return DeckView { tick, connected, sessions: self.sessions.len(), slots: self.with_pattern(self.page_view(page, s, tick, now_ms)), flash: self.flash_at(tick), saver: None };
            }
        }
        if let Some(pk) = &self.picker {
            return DeckView { tick, connected, sessions: self.sessions.len(), slots: self.with_pattern(self.picker_view(&pk.step)), flash: self.flash_at(tick), saver: None };
        }
        let mut slots = vec![SlotView::Blank; 18];
        for (pid, slot) in &self.key_of {
            slots[*slot as usize] = self.session_view(&self.sessions[pid], tick, now_ms);
        }
        if !self.queue.is_empty() {
            slots[LAST as usize] = SlotView::More { count: self.queue.len() };
        }
        let w = self.waiting();
        slots[KEY_WAITING as usize] = match w.first() {
            Some(first) => SlotView::Control { icon: "waiting".into(), label: format!("{} waiting", w.len()), sub: first.name.clone(), active: true },
            None => SlotView::Control { icon: "waiting".into(), label: "no one".into(), sub: "is waiting".into(), active: false },
        };
        slots[KEY_NEW as usize] = if self.projects.is_empty() {
            SlotView::Control { icon: "new".into(), label: "new".into(), sub: "no projects".into(), active: false }
        } else {
            SlotView::Control { icon: "new".into(), label: "new".into(), sub: "session".into(), active: true }
        };
        slots[KEY_QUIET as usize] = match self.quiet_until(now_ms) {
            Some(t) => SlotView::Control { icon: "quiet".into(), label: "quiet".into(), sub: format!("{} min", (t - now_ms).div_ceil(60_000)), active: true },
            None => SlotView::Control { icon: "quiet".into(), label: "quiet".into(), sub: "sound on".into(), active: false },
        };
        DeckView { tick, connected, sessions: self.sessions.len(), slots: self.with_pattern(slots), flash: self.flash_at(tick), saver: None }
    }

    fn with_pattern(&self, mut slots: Vec<SlotView>) -> Vec<SlotView> {
        for (part, slot) in [5usize, 11, 17].into_iter().enumerate() {
            let part = part as u8;
            if self.pattern { slots[slot] = SlotView::Pattern { part }; }
            else if let Some(id) = &self.widget { slots[slot] = SlotView::Widget { id: id.clone(), part }; }
        }
        slots
    }

    fn pages(&self) -> usize { self.projects.len().div_ceil(PER_PAGE).max(1) }

    fn picker_view(&self, step: &Step) -> Vec<SlotView> {
        let mut slots = vec![SlotView::Blank; 18];
        let back = |sub: &str| SlotView::Control { icon: "back".into(), label: "back".into(), sub: sub.into(), active: true };
        match step {
            Step::List(page) => {
                let page = (*page).min(self.pages() - 1);
                for (i, slot) in SESSION_SLOTS.iter().enumerate() {
                    if let Some(name) = self.projects.get(page * PER_PAGE + i) { slots[*slot as usize] = SlotView::Project { name: name.clone() }; }
                }
                slots[KEY_BACK as usize] = back("to overview");
                if self.projects.len() > PER_PAGE {
                    slots[KEY_NEXT as usize] = SlotView::Control { icon: "next".into(), label: "more".into(), sub: format!("{}/{}", page + 1, self.pages()), active: true };
                }
            }
            Step::Agent(name, _) => {
                slots[0] = SlotView::Project { name: name.clone() };
                slots[1] = SlotView::Agent { agent: Agent::Claude };
                slots[2] = SlotView::Agent { agent: Agent::Codex };
                slots[KEY_BACK as usize] = back("to projects");
            }
        }
        slots
    }

    /// Kept as is while the picker shows: the newest-first order may change under a press (review).
    pub fn set_projects(&mut self, names: Vec<String>) { if self.picker.is_none() { self.projects = names; } }
    pub fn set_pattern(&mut self, on: bool) { self.pattern = on; }

    fn press_picker(&mut self, slot: u8, now_ms: u64) -> Action {
        let (n, pages) = (self.projects.len(), self.pages());
        let Some(pk) = self.picker.as_mut() else { return Action::None };
        pk.last_press_ms = now_ms;
        match pk.step.clone() {
            Step::List(page) => {
                let page = page.min(pages - 1);
                if slot == KEY_BACK { self.picker = None }
                else if slot == KEY_NEXT && n > PER_PAGE { pk.step = Step::List((page + 1) % pages) }
                else if let Some(name) = SESSION_SLOTS.iter().position(|k| *k == slot).and_then(|i| self.projects.get(page * PER_PAGE + i)) {
                    pk.step = Step::Agent(name.clone(), page);
                }
            }
            Step::Agent(name, page) => match slot {
                KEY_BACK => pk.step = Step::List(page),
                1 | 2 => { self.picker = None; return Action::Launch(name, if slot == 1 { Agent::Claude } else { Agent::Codex }) }
                _ => {}
            },
        }
        Action::None
    }

    /// All sessions for the app: waiting first (an open question counts), then busy, then done and unknown; oldest `since_ms` first.
    pub fn sessions_view(&self) -> Vec<SessionView> {
        let mut all: Vec<(&Session, State)> = self.sessions.values().map(|s| (s, self.state_of(s))).collect();
        let rank = |st: State| match st { State::Waiting => 0, State::Busy => 1, _ => 2 };
        all.sort_by(|(a, sa), (b, sb)| (rank(*sa), a.since_ms, &a.id).cmp(&(rank(*sb), b.since_ms, &b.id)));
        all.into_iter().map(|(s, state)| SessionView {
            id: s.id.clone(), pid: s.pid, agent: s.agent, state, name: s.name.clone(), project: s.project.clone(), cwd: s.cwd.clone(),
            since_ms: s.since_ms, started_ms: s.started_ms,
            ask: self.asks.get(&s.id).map(|(id, text)| { let (tool, command) = self.ask_commands.get(id).cloned().unwrap_or_default(); AskView { id: *id, text: text.clone(), tool, command } }), line: None,
            look: look_key(s.pid, s.started_ms), context_percent: None,
        }).collect()
    }

    fn flash_at(&self, tick: u64) -> Option<Flash> {
        let (slot, at) = self.flash?;
        let age = tick.checked_sub(at).filter(|a| *a < FLASH_TICKS)?;
        Some(Flash { slot, age: age as u8 })
    }

    /// Once per tick, after `update` and `expire`, before `view`: notes busy -> done changes and turns a press into a flash.
    pub fn observe(&mut self, tick: u64) {
        let now: HashMap<u32, State> = self.sessions.values().map(|s| (s.pid, self.state_of(s))).collect();
        for (pid, state) in &now {
            if *state != State::Done { self.done_at.remove(pid); }
            else if self.shown.get(pid) == Some(&State::Busy) { self.done_at.insert(*pid, tick); }
        }
        self.done_at.retain(|pid, _| now.contains_key(pid));
        self.shown = now;
        if let Some(slot) = self.pressed.take() { self.flash = Some((slot, tick)); }
    }

    fn open(&mut self, pid: u32, now_ms: u64) {
        self.page = Some(Page { pid, last_press_ms: now_ms, details: None, confirm: None });
    }

    pub fn press(&mut self, slot: u8, now_ms: u64) -> Action {
        self.last_press_ms = now_ms;
        if self.idle.touch(now_ms) { return Action::None }
        self.pressed = Some(slot);
        if let Some(pid) = self.page.as_mut().map(|p| { p.last_press_ms = now_ms; p.pid }) {
            return match slot {
                KEY_BACK => { self.page = None; Action::None }
                KEY_OPEN => Action::Focus(pid),
                KEY_NEXT => { if let Some(next) = self.next_after(pid) { self.open(next, now_ms); } Action::None }
                KEY_APPROVE | KEY_DENY => self.decide(pid, slot, now_ms),
                _ => Action::None,
            };
        }
        if self.picker.is_some() { return self.press_picker(slot, now_ms) }
        // Right after the page closed by itself, a press was meant for the page: ignore it on every key.
        if self.auto_closed_ms.is_some_and(|t| now_ms.saturating_sub(t) < 1_000) { return Action::None }
        if slot == KEY_NEW {
            if !self.projects.is_empty() { self.picker = Some(Picker { step: Step::List(0), last_press_ms: now_ms }); }
            return Action::None;
        }
        if slot == KEY_QUIET {
            self.set_quiet(self.quiet_until(now_ms).is_none(), now_ms);
            return Action::None;
        }
        if slot == KEY_WAITING {
            if let Some(pid) = self.longest_waiting() { self.open(pid, now_ms); }
            return Action::None;
        }
        if SESSION_SLOTS.contains(&slot) {
            if let Some(pid) = self.holder(slot).copied() { self.open(pid, now_ms); }
        }
        Action::None
    }

    /// Answers the open question of the page's session; the question leaves the board and the key shows a confirmation.
    fn decide(&mut self, pid: u32, slot: u8, now_ms: u64) -> Action {
        // During the confirmation the keys still look answered: a second press must not decide a new question.
        if self.page.as_ref().is_some_and(|p| p.confirm.is_some()) { return Action::None }
        let Some(id) = self.sessions.get(&pid).and_then(|s| self.asks.remove(&s.id)).map(|(id, _)| id) else { return Action::None };
        let allow = slot == KEY_APPROVE;
        if let Some(p) = self.page.as_mut() { p.confirm = Some((slot, allow, now_ms + CONFIRM_MS)); }
        Action::Decide(id, if allow { Decision::Allow } else { Decision::Deny })
    }

    pub fn set_ask(&mut self, session_id: &str, id: u64, summary: String) {
        self.asks.insert(session_id.into(), (id, summary));
    }

    /// New text for a question, only while it is still the session's current one.
    pub fn set_summary(&mut self, session_id: &str, id: u64, text: String) {
        if let Some(a) = self.asks.get_mut(session_id).filter(|(i, _)| *i == id) { a.1 = text; }
    }

    pub fn ask_of(&self, session_id: &str) -> Option<u64> { self.asks.get(session_id).map(|(id, _)| *id) }

    pub fn set_command(&mut self, id: u64, tool: String, command: String) { self.ask_commands.insert(id, (tool, command)); }

    /// The current text (summary or fallback) of question `id`.
    pub fn ask_text(&self, id: u64) -> Option<String> { self.asks.values().find(|(i, _)| *i == id).map(|(_, t)| t.clone()) }

    pub fn clear_ask(&mut self, id: u64) {
        self.asks.retain(|_, (i, _)| *i != id);
        self.ask_commands.remove(&id);
    }

    /// The decision reached no one (the question had just run out): drop the confirmation.
    pub fn cancel_confirm(&mut self) { if let Some(p) = self.page.as_mut() { p.confirm = None; } }

    pub fn session_by_id(&self, session_id: &str) -> Option<&Session> { self.sessions.values().find(|s| s.id == session_id) }

    pub fn open_page(&self) -> Option<u32> { self.page.as_ref().map(|p| p.pid) }

    /// The session that has waited longest (the waiting key's choice, also for Ctrl+Alt+K); None when nobody waits.
    pub fn longest_waiting(&self) -> Option<u32> { self.waiting().first().map(|s| s.pid) }

    pub fn set_details(&mut self, pid: u32, details: Option<Details>) {
        if let Some(p) = self.page.as_mut().filter(|p| p.pid == pid) { p.details = details; }
    }

    pub fn set_codex_limit(&mut self, limit: Option<(u8, u64)>) { self.codex_limit = limit; }

    pub fn set_claude_limits(&mut self, five: Option<Limit>, week: Option<Limit>) { self.claude_limits = (five, week); }

    pub fn expire(&mut self, now_ms: u64) {
        let timed_out = self.page.as_ref().is_some_and(|p| now_ms.saturating_sub(p.last_press_ms) > PAGE_TIMEOUT_MS);
        let mut confirmed = self.page.as_ref().is_some_and(|p| p.confirm.is_some_and(|(_, _, until)| now_ms > until));
        // A new question for this session came in during the confirmation: stay on the page to show it.
        let asked_again = self.page.as_ref().and_then(|p| self.sessions.get(&p.pid)).is_some_and(|s| self.asks.contains_key(&s.id));
        if confirmed && asked_again && !timed_out {
            if let Some(p) = self.page.as_mut() { p.confirm = None; }
            confirmed = false;
        }
        if timed_out || confirmed { self.page = None; }
        let picker_out = self.picker.as_ref().is_some_and(|p| now_ms.saturating_sub(p.last_press_ms) > PAGE_TIMEOUT_MS);
        if picker_out { self.picker = None; }
        if timed_out || confirmed || picker_out || std::mem::take(&mut self.closed_by_update) { self.auto_closed_ms = Some(now_ms); }
        if self.page.is_none() && self.picker.is_none() && now_ms.saturating_sub(self.last_press_ms) >= COMPACT_QUIET_MS { self.compact(); }
    }

    /// Closes gaps: the sessions move up in reading order, keeping their order. Overflow stays behind "+N".
    fn compact(&mut self) {
        let mut order = self.keyed();
        order.append(&mut self.queue);
        self.key_of.clear();
        let fits = order.len() <= SESSION_SLOTS.len();
        for (i, pid) in order.into_iter().enumerate() {
            if fits { self.key_of.insert(pid, SESSION_SLOTS[i]); }
            else if i < FIRST_ELEVEN.len() { self.key_of.insert(pid, FIRST_ELEVEN[i]); }
            else { self.queue.push(pid); }
        }
    }

    pub fn session(&self, pid: u32) -> Option<&Session> { self.sessions.get(&pid) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Distinct pid per test id.
    fn pid_of(id: &str) -> u32 { id.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) }
    fn s(id: &str, state: State, since: u64, started: u64) -> Session {
        Session { id: id.into(), agent: Agent::Claude, pid: pid_of(id), cwd: format!("C:\\w\\{id}"), project: id.into(), name: id.into(), state, since_ms: since, started_ms: started }
    }
    fn slot_of(b: &Board, id: &str) -> Option<u8> { b.key_of.get(&pid_of(id)).copied() }
    fn names(n: usize) -> Vec<Session> { (1..=n).map(|i| s(&format!("s{i:02}"), State::Busy, 0, i as u64)).collect() }

    #[test] fn since_text() {
        assert_eq!(format_since(59_000), "<1 min");
        assert_eq!(format_since(12 * 60_000), "12 min");
        assert_eq!(format_since(2 * 3_600_000 + 5), "2 h");
        assert_eq!(format_since(3 * 86_400_000), "3 d");
    }

    #[test] fn keys_are_sticky() {
        let mut b = Board::new();
        let (a, bb, c) = (s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2), s("c", State::Busy, 0, 3));
        b.update(vec![a, bb.clone(), c.clone()]);
        assert_eq!((slot_of(&b, "a"), slot_of(&b, "b"), slot_of(&b, "c")), (Some(0), Some(1), Some(2)));
        b.update(vec![bb.clone(), c.clone()]);
        assert_eq!((slot_of(&b, "a"), slot_of(&b, "b"), slot_of(&b, "c")), (None, Some(1), Some(2)));
        b.update(vec![bb, c, s("d", State::Busy, 0, 4)]);
        assert_eq!(slot_of(&b, "d"), Some(0));
    }

    #[test] fn key_follows_the_pid_not_the_session_id() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        assert_eq!(slot_of(&b, "b"), Some(1));
        let mut renamed = s("b", State::Busy, 0, 2);
        renamed.id = "b-after-clear".into();
        b.update(vec![renamed]);
        assert_eq!(b.key_of.get(&pid_of("b")), Some(&1));
        assert_eq!(b.press(1, 0), Action::None);
        assert_eq!(b.press(KEY_OPEN, 0), Action::Focus(pid_of("b")));
        assert_eq!(b.session(pid_of("b")).unwrap().id, "b-after-clear");
    }

    #[test] fn start_order_is_by_start_time() {
        let mut b = Board::new();
        b.update(vec![s("late", State::Busy, 0, 9), s("early", State::Busy, 0, 1)]);
        assert_eq!((slot_of(&b, "early"), slot_of(&b, "late")), (Some(0), Some(1)));
    }

    #[test] fn overflow() {
        let mut b = Board::new();
        let mut all = names(12);
        b.update(all.clone());
        for slot in SESSION_SLOTS { assert!(b.holder(slot).is_some()); }
        assert!(matches!(b.view(0, true, 0).slots[15], SlotView::Session { .. }));

        all = names(13);
        b.update(all.clone());
        assert_eq!(b.view(0, true, 0).slots[15], SlotView::More { count: 2 });
        for (i, slot) in FIRST_ELEVEN.iter().enumerate() { assert_eq!(slot_of(&b, &format!("s{:02}", i + 1)), Some(*slot)); }

        all = names(14);
        b.update(all.clone());
        assert_eq!(b.view(0, true, 0).slots[15], SlotView::More { count: 3 });

        // s01 (slot 0) leaves: queue front (s12, formerly on 15) takes slot 0.
        all.retain(|x| x.id != "s01");
        b.update(all.clone());
        assert_eq!(slot_of(&b, "s12"), Some(0));
        assert_eq!(b.view(0, true, 0).slots[15], SlotView::More { count: 2 });

        // Another of the first 11 leaves: s13 moves up, s14 is alone and gets key 15.
        all.retain(|x| x.id != "s02");
        b.update(all);
        assert_eq!(slot_of(&b, "s13"), Some(1));
        assert_eq!(slot_of(&b, "s14"), Some(15));
        assert!(matches!(b.view(0, true, 0).slots[15], SlotView::Session { .. }));
    }

    #[test] fn control_key_and_presses() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        let v = b.view(0, true, 12 * 60_000);
        assert_eq!(v.slots[4], SlotView::Control { icon: "waiting".into(), label: "no one".into(), sub: "is waiting".into(), active: false });
        assert_eq!(b.press(4, 0), Action::None);
        assert_eq!(v.slots[0], SlotView::Session { agent: Agent::Claude, state: State::Busy, name: "a".into(), project: "a".into(), status: Some("12 min".into()), done_age: None, look: look_key(pid_of("a"), 1) });

        b.update(vec![s("a", State::Busy, 0, 1), s("old", State::Waiting, 500, 2), s("new", State::Waiting, 100, 3)]);
        let v = b.view(1, true, 1000);
        assert_eq!(v.slots[4], SlotView::Control { icon: "waiting".into(), label: "2 waiting".into(), sub: "new".into(), active: true });
        assert_eq!(b.press(4, 0), Action::None);
        assert_eq!(b.open_page(), Some(pid_of("new")));
        assert_eq!(b.press(KEY_BACK, 0), Action::None);
        assert!(matches!(&v.slots[1], SlotView::Session { status: None, .. }));
        assert_eq!(v.sessions, 3);

        assert_eq!(b.press(0, 0), Action::None);
        assert_eq!(b.press(KEY_OPEN, 0), Action::Focus(pid_of("a")));
        assert_eq!(b.press(KEY_BACK, 0), Action::None);
        assert_eq!(b.open_page(), None);
        assert_eq!(b.press(10, 0), Action::None);
        assert_eq!(b.press(5, 0), Action::None);
        assert_eq!(b.press(9, 0), Action::None);
        assert_eq!(b.open_page(), None);
        assert_eq!(v.slots.len(), 18);
        for i in [5, 11, 17] { assert_eq!(v.slots[i], SlotView::Blank); }
    }

    #[test] fn view_serializes_for_the_webview() {
        let v = serde_json::to_value(SlotView::Session { agent: Agent::Claude, state: State::Busy, name: "kaido".into(), project: "kaido".into(), status: Some("12 min".into()), done_age: None, look: "7-1000".into() }).unwrap();
        assert_eq!(v, serde_json::json!({"kind":"session","agent":"claude","state":"busy","name":"kaido","project":"kaido","status":"12 min","done_age":null,"look":"7-1000"}));
        assert_eq!(serde_json::to_value(SlotView::More { count: 2 }).unwrap(), serde_json::json!({"kind":"more","count":2}));
        assert_eq!(serde_json::to_value(SlotView::Blank).unwrap(), serde_json::json!({"kind":"blank"}));
    }

    fn opened_b() -> Board {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Waiting, 0, 2)]);
        assert_eq!(b.press(1, 1000), Action::None);
        b
    }

    #[test] fn pressing_a_session_opens_its_page() {
        let b = opened_b();
        assert_eq!(b.open_page(), Some(pid_of("b")));
        let v = b.view(0, true, 2000);
        assert_eq!(v.slots[0], SlotView::Session { agent: Agent::Claude, state: State::Waiting, name: "b".into(), project: "b".into(), status: None, done_age: None, look: look_key(pid_of("b"), 2) });
        assert!(matches!(v.slots[1], SlotView::Model { .. }));
        assert!(matches!(v.slots[2], SlotView::Effort { .. }));
        assert!(matches!(v.slots[3], SlotView::Context { .. }));
        assert!(matches!(v.slots[6], SlotView::Limits { .. }));
        assert!(matches!(v.slots[7], SlotView::Time { .. }));
        assert_eq!(v.slots[4], SlotView::Control { icon: "back".into(), label: "back".into(), sub: "to overview".into(), active: true });
        assert_eq!(v.slots[10], SlotView::Control { icon: "window".into(), label: "open".into(), sub: "window".into(), active: true });
        assert_eq!(v.slots[16], SlotView::Control { icon: "next".into(), label: "next".into(), sub: "a".into(), active: true });
        for i in [5, 11, 17, 8, 9, 12, 13, 14, 15] { assert_eq!(v.slots[i], SlotView::Blank); }
    }

    #[test] fn page_keys() {
        let mut b = opened_b();
        assert_eq!(b.press(10, 1100), Action::Focus(pid_of("b")));
        assert_eq!(b.open_page(), Some(pid_of("b")));
        assert_eq!(b.press(16, 1200), Action::None);
        assert_eq!(b.open_page(), Some(pid_of("a")));
        assert_eq!(b.press(16, 1300), Action::None);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        assert_eq!(b.press(2, 1400), Action::None);
        assert_eq!(b.press(0, 1400), Action::None);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        assert_eq!(b.press(4, 1500), Action::None);
        assert_eq!(b.open_page(), None);
        assert!(matches!(&b.view(0, true, 0).slots[4], SlotView::Control { icon, .. } if icon == "waiting"));
        // a single session: no next key
        let mut one = Board::new();
        one.update(vec![s("a", State::Busy, 0, 1)]);
        one.press(0, 0);
        assert_eq!(one.view(0, true, 0).slots[16], SlotView::Blank);
        assert_eq!(one.press(16, 1), Action::None);
        assert_eq!(one.open_page(), Some(pid_of("a")));
    }

    #[test] fn page_closes_by_itself() {
        let mut b = opened_b();
        b.expire(30_999);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        b.expire(31_001);
        assert_eq!(b.open_page(), None);
        let mut b = opened_b();
        b.press(2, 20_000);
        b.expire(40_000);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        let mut b = opened_b();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        assert_eq!(b.open_page(), None);
    }

    #[test] fn waiting_key_is_quiet_right_after_an_automatic_close() {
        let mut b = opened_b();
        b.expire(31_001);
        assert_eq!(b.open_page(), None);
        assert_eq!(b.press(4, 31_200), Action::None);
        assert_eq!(b.press(4, 32_100), Action::None);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        let mut b = opened_b();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.expire(5_000);
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Waiting, 0, 2)]);
        assert_eq!(b.press(4, 5_500), Action::None);
    }

    #[test] fn views_show_the_display_name() {
        let mut b = Board::new();
        let mut a = s("a", State::Waiting, 0, 0);
        a.name = "My title".into();
        b.update(vec![a, s("b", State::Busy, 0, 0)]);
        let v = b.view(0, true, 0);
        assert!(matches!(&v.slots[0], SlotView::Session { name, project, .. } if name == "My title" && project == "a"));
        assert!(matches!(&v.slots[4], SlotView::Control { sub, .. } if sub == "My title"));
        assert!(matches!(&v.slots[1], SlotView::Session { state: State::Busy, .. }));
        b.press(1, 0);
        assert!(matches!(&b.view(0, true, 0).slots[7], SlotView::Time { elapsed, .. } if elapsed == "…"));
        assert!(matches!(&b.view(0, true, 0).slots[16], SlotView::Control { sub, .. } if sub == "My title"));
    }

    #[test] fn page_values() {
        let mut b = opened_b();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Waiting, 0, 1)]); // b starts at 1 (0 means unknown); keys stay put
        let tiles = |b: &Board, now| { let v = b.view(0, true, now); (v.slots[1].clone(), v.slots[2].clone(), v.slots[3].clone(), v.slots[6].clone(), v.slots[7].clone()) };
        let st = State::Waiting;
        let (m, e, c, _, _) = tiles(&b, 0);
        assert_eq!(m, SlotView::Model { state: st, model: "…".into(), agent: Agent::Claude });
        assert_eq!(e, SlotView::Effort { state: st, level: "…".into(), blocks: 0 });
        assert_eq!(c, SlotView::Context { state: st, percent: 0, tokens: "…".into() });
        let d = Details { model: Some("claude-opus-5-5".into()), effort: Some("high".into()), context_tokens: 124_000, context_window: 200_000, input_tokens: 1_000_000, output_tokens: 200_000 };
        b.set_details(pid_of("b"), Some(d.clone()));
        let (m, e, c, _, t) = tiles(&b, 47 * 60_000 + 1);
        assert_eq!(m, SlotView::Model { state: st, model: "Opus 5.5".into(), agent: Agent::Claude });
        assert_eq!(e, SlotView::Effort { state: st, level: "high".into(), blocks: 3 });
        assert_eq!(c, SlotView::Context { state: st, percent: 62, tokens: "124k/200k".into() });
        assert_eq!(t, SlotView::Time { state: st, elapsed: "47 min".into(), started_ms: 1 });
        b.set_details(pid_of("b"), Some(Details { context_tokens: 300_000, ..d }));
        assert!(matches!(tiles(&b, 0).2, SlotView::Context { percent: 100, .. }));
        // numbers vanish when the page moves to another session
        b.press(16, 5);
        assert!(matches!(tiles(&b, 0).2, SlotView::Context { percent: 0, .. }));
    }

    #[test] fn codex_page_shows_the_weekly_limit() {
        let mut b = Board::new();
        let mut c = s("c", State::Waiting, 0, 2);
        c.agent = Agent::Codex;
        b.update(vec![s("a", State::Busy, 0, 1), c]);
        b.press(1, 0); // c sits on key 1
        assert_eq!(b.open_page(), Some(pid_of("c")));
        let st = State::Waiting;
        assert_eq!(b.view(0, true, 0).slots[6], SlotView::Limit { state: st, percent: None, resets_ms: 0 });
        b.set_codex_limit(Some((7, 1_794_557_154_000)));
        assert_eq!(b.view(0, true, 0).slots[6], SlotView::Limit { state: st, percent: Some(7), resets_ms: 1_794_557_154_000 });
        b.press(16, 1); // next: a
        assert!(matches!(b.view(0, true, 0).slots[6], SlotView::Limits { .. }));
        b.press(16, 2); // back to c
        assert_eq!(b.view(0, true, 0).slots[6], SlotView::Limit { state: st, percent: Some(7), resets_ms: 1_794_557_154_000 });
        // past the reset the reading is stale
        assert_eq!(b.view(0, true, 1_794_557_154_000).slots[6], SlotView::Limit { state: st, percent: None, resets_ms: 0 });
        // details without a token count yet: context shows dots, not 0/0
        b.set_details(pid_of("c"), Some(Details::default()));
        assert_eq!(b.view(0, true, 0).slots[3], SlotView::Context { state: st, percent: 0, tokens: "…".into() });
    }

    #[test] fn claude_page_shows_the_five_hour_and_week_limits() {
        let mut b = opened_b(); // b is a Claude session
        let st = State::Waiting;
        assert_eq!(b.view(0, true, 0).slots[6], SlotView::Limits { state: st, five: None, week: None });
        let five = Limit { percent: 24, resets_ms: 10_000 };
        let week = Limit { percent: 7, resets_ms: 900_000 };
        b.set_claude_limits(Some(five), Some(week));
        assert_eq!(b.view(0, true, 0).slots[6], SlotView::Limits { state: st, five: Some(five), week: Some(week) });
        // details do not bring tokens back
        b.set_details(pid_of("b"), Some(Details { input_tokens: 1_000_000, ..Details::default() }));
        assert_eq!(b.view(0, true, 0).slots[6], SlotView::Limits { state: st, five: Some(five), week: Some(week) });
    }

    #[test] fn limits_serialize_for_the_webview() {
        let v = SlotView::Limits { state: State::Busy, five: Some(Limit { percent: 24, resets_ms: 5 }), week: None };
        assert_eq!(serde_json::to_value(v).unwrap(),
                   serde_json::json!({"kind":"limits","state":"busy","five":{"percent":24,"resets_ms":5},"week":null}));
    }

    #[test] fn limit_serializes_for_the_webview() {
        assert_eq!(serde_json::to_value(SlotView::Limit { state: State::Done, percent: Some(7), resets_ms: 5 }).unwrap(),
                   serde_json::json!({"kind":"limit","state":"done","percent":7,"resets_ms":5}));
        assert_eq!(serde_json::to_value(SlotView::Limit { state: State::Done, percent: None, resets_ms: 0 }).unwrap(),
                   serde_json::json!({"kind":"limit","state":"done","percent":null,"resets_ms":0}));
    }

    fn two_busy() -> Board {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        b
    }

    #[test] fn an_open_ask_shows_on_the_page() {
        let mut b = two_busy();
        b.set_ask("b", 7, "Run tests".into());
        assert!(matches!(b.view(0, true, 0).slots[1], SlotView::Session { state: State::Waiting, .. }));
        b.press(1, 0);
        let v = b.view(0, true, 0);
        assert!(matches!(v.slots[0], SlotView::Session { state: State::Waiting, .. }));
        assert_eq!(v.slots[12], SlotView::Asks { state: State::Waiting, text: "Run tests".into() });
        assert_eq!(v.slots[13], SlotView::Control { icon: "approve".into(), label: "approve".into(), sub: "".into(), active: true });
        assert_eq!(v.slots[14], SlotView::Control { icon: "deny".into(), label: "deny".into(), sub: "".into(), active: true });
        b.set_ask("b", 7, "Run the test suite".into());
        assert_eq!(b.view(0, true, 0).slots[12], SlotView::Asks { state: State::Waiting, text: "Run the test suite".into() });
        b.press(KEY_BACK, 0);
        b.press(0, 0);
        let v = b.view(0, true, 0);
        for i in [12, 13, 14] { assert_eq!(v.slots[i], SlotView::Blank); }
    }

    #[test] fn approving_answers_the_shown_ask() {
        let mut b = two_busy();
        b.set_ask("b", 7, "Run tests".into());
        b.set_ask("a", 8, "Edit file".into());
        b.press(1, 0);
        assert_eq!(b.press(KEY_APPROVE, 1000), Action::Decide(7, Decision::Allow));
        let v = b.view(0, true, 1000);
        assert_eq!(v.slots[13], SlotView::Confirm { allow: true });
        assert!(matches!(v.slots[0], SlotView::Session { state: State::Busy, .. }));
        assert_eq!(b.press(KEY_APPROVE, 1100), Action::None);
        b.expire(1999);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        b.expire(2001);
        assert_eq!(b.open_page(), None);
        b.press(0, 3100); // after the quiet second that follows the automatic close
        assert_eq!(b.press(KEY_DENY, 3100), Action::Decide(8, Decision::Deny));
        assert_eq!(b.view(0, true, 3100).slots[14], SlotView::Confirm { allow: false });
    }

    #[test] fn gaps_close_when_the_deck_is_quiet() {
        let mut b = Board::new();
        let all = names(4);
        b.update(all.clone());
        b.update(vec![all[1].clone(), all[3].clone()]); // s01 (key 0) and s03 (key 2) close
        assert_eq!((slot_of(&b, "s02"), slot_of(&b, "s04")), (Some(1), Some(3)));
        // pressed 1 s ago: nothing moves yet
        b.press(5, 10_000);
        b.expire(11_000);
        assert_eq!((slot_of(&b, "s02"), slot_of(&b, "s04")), (Some(1), Some(3)));
        // quiet for 3 s: they move up in order
        b.expire(13_000);
        assert_eq!((slot_of(&b, "s02"), slot_of(&b, "s04")), (Some(0), Some(1)));
        // with a page open nothing moves, also when quiet
        b.press(1, 20_000); // opens s04's page
        b.update(vec![all[3].clone()]);
        b.expire(40_000);
        assert_eq!(slot_of(&b, "s04"), Some(1));
        b.press(KEY_BACK, 40_100);
        b.expire(43_100);
        assert_eq!(slot_of(&b, "s04"), Some(0));
    }

    #[test] fn compacting_keeps_the_overflow_behind_more() {
        let mut b = Board::new();
        let mut all = names(14);
        b.update(all.clone());
        all.retain(|x| x.id != "s03");
        b.update(all.clone());
        b.expire(10_000);
        let v = b.view(0, true, 10_000);
        assert!(SESSION_SLOTS[..11].iter().all(|k| matches!(v.slots[*k as usize], SlotView::Session { .. })));
        assert_eq!(v.slots[15], SlotView::More { count: 2 });
    }

    #[test] fn confirmation_guards_the_next_question() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        b.set_ask("b", 7, "first".into());
        b.press(1, 0);
        assert_eq!(b.press(KEY_APPROVE, 1000), Action::Decide(7, Decision::Allow));
        // the next question arrives within the confirmation: a second press does not answer it
        b.set_ask("b", 8, "second".into());
        assert_eq!(b.press(KEY_APPROVE, 1100), Action::None);
        // the confirmation ended with the new question: the page stays open and shows it
        b.expire(2500);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        assert!(matches!(&b.view(0, true, 2500).slots[KEY_ASKS as usize], SlotView::Asks { text, .. } if text == "second"));
        assert_eq!(b.press(KEY_DENY, 2600), Action::Decide(8, Decision::Deny));
        // a press while confirming, without a new question, does nothing either
        assert_eq!(b.press(KEY_DENY, 2700), Action::None);
    }

    #[test] fn summary_only_replaces_the_current_question() {
        let mut b = Board::new();
        b.update(vec![s("b", State::Busy, 0, 1)]);
        b.set_ask("b", 7, "old".into());
        b.set_ask("b", 8, "new".into());
        b.set_summary("b", 7, "late summary of 7".into());
        assert_eq!(b.ask_of("b"), Some(8));
        b.press(0, 0);
        assert!(matches!(&b.view(0, true, 0).slots[KEY_ASKS as usize], SlotView::Asks { text, .. } if text == "new"));
        b.set_summary("b", 8, "Run tests".into());
        assert!(matches!(&b.view(0, true, 0).slots[KEY_ASKS as usize], SlotView::Asks { text, .. } if text == "Run tests"));
        b.clear_ask(8);
        b.set_summary("b", 8, "back again".into());
        assert_eq!(b.ask_of("b"), None);
    }

    #[test] fn ask_text_and_tool() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Waiting, 0, 1)]);
        b.set_ask("a", 7, "Run tests".into());
        b.set_command(7, "Bash".into(), "npm test".into());
        assert_eq!(b.ask_text(7).as_deref(), Some("Run tests"));
        b.set_summary("a", 7, "Run the test suite".into());
        assert_eq!(b.ask_text(7).as_deref(), Some("Run the test suite"));
        let v = b.sessions_view();
        let a = v[0].ask.as_ref().unwrap();
        assert_eq!((a.tool.as_str(), a.command.as_str()), ("Bash", "npm test"));
        b.clear_ask(7);
        assert_eq!(b.ask_text(7), None);
    }

    #[test] fn look_key_everywhere() {
        assert_eq!(look_key(7, 1000), "7-1000");
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 5)]);
        let want = look_key(pid_of("a"), 5);
        assert_eq!(b.sessions_view()[0].look, want);
        assert!(matches!(&b.view(0, true, 0).slots[0], SlotView::Session { look, .. } if *look == want));
    }

    #[test] fn the_literal_command_shows_until_the_ask_is_cleared() {
        let mut b = Board::new();
        b.update(vec![s("b", State::Busy, 0, 1)]);
        b.set_ask("b", 7, "Run tests".into());
        b.set_command(7, "Bash".into(), "cargo test && git push --force".into());
        let ask = |b: &Board| b.sessions_view().into_iter().find_map(|v| v.ask);
        assert_eq!(ask(&b).unwrap().command, "cargo test && git push --force");
        b.clear_ask(7);
        assert!(ask(&b).is_none());
    }

    #[test] fn presses_right_after_an_automatic_close_are_ignored() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        b.set_ask("b", 7, "x".into());
        b.press(1, 0);
        b.press(KEY_APPROVE, 1000);
        b.expire(2001);
        assert_eq!(b.open_page(), None);
        // a second press on 13 lands on the overview (a session key): ignored for 1 s
        b.press(13, 2500);
        assert_eq!(b.open_page(), None);
        b.press(1, 3100);
        assert_eq!(b.open_page(), Some(pid_of("b")));
    }

    #[test] fn an_ask_that_expires_leaves_the_page_open() {
        let mut b = two_busy();
        b.set_ask("b", 7, "Run tests".into());
        b.press(1, 0);
        b.clear_ask(99);
        assert!(matches!(b.view(0, true, 0).slots[12], SlotView::Asks { .. }));
        b.clear_ask(7);
        let v = b.view(0, true, 0);
        for i in [12, 13, 14] { assert_eq!(v.slots[i], SlotView::Blank); }
        assert_eq!(b.open_page(), Some(pid_of("b")));
        assert_eq!(b.press(KEY_APPROVE, 1), Action::None);
        assert_eq!(b.press(KEY_DENY, 1), Action::None);
    }

    #[test] fn waiting_key_opens_the_page() {
        let mut b = two_busy();
        b.set_ask("b", 7, "Run tests".into());
        assert_eq!(b.press(4, 5000), Action::None);
        assert_eq!(b.open_page(), Some(pid_of("b")));
        assert_eq!(b.session_by_id("b").map(|s| s.pid), Some(pid_of("b")));
    }

    #[test] fn longest_waiting_picks_the_oldest_wait() {
        let mut b = Board::new();
        assert_eq!(b.longest_waiting(), None);
        b.update(vec![s("a", State::Waiting, 3000, 1), s("b", State::Waiting, 1000, 2), s("c", State::Busy, 500, 3), s("d", State::Waiting, 2000, 4)]);
        assert_eq!(b.longest_waiting(), Some(pid_of("b")));
        // An open question counts as waiting, from the session's own since_ms.
        b.set_ask("c", 7, "Run tests".into());
        assert_eq!(b.longest_waiting(), Some(pid_of("c")));
        // An open page does not change the choice.
        b.press(SESSION_SLOTS[3], 5000);
        assert_eq!(b.open_page(), Some(pid_of("d")));
        assert_eq!(b.longest_waiting(), Some(pid_of("c")));
        b.clear_ask(7);
        b.update(vec![s("a", State::Done, 3000, 1), s("b", State::Busy, 1000, 2)]);
        assert_eq!(b.longest_waiting(), None);
    }

    #[test] fn ask_tiles_serialize() {
        assert_eq!(serde_json::to_value(SlotView::Asks { state: State::Waiting, text: "Run tests".into() }).unwrap(),
                   serde_json::json!({"kind":"asks","state":"waiting","text":"Run tests"}));
        assert_eq!(serde_json::to_value(SlotView::Confirm { allow: true }).unwrap(), serde_json::json!({"kind":"confirm","allow":true}));
    }

    #[test] fn new_tiles_serialize_for_the_webview() {
        assert_eq!(serde_json::to_value(SlotView::Context { state: State::Busy, percent: 62, tokens: "124k/200k".into() }).unwrap(),
                   serde_json::json!({"kind":"context","state":"busy","percent":62,"tokens":"124k/200k"}));
        assert_eq!(serde_json::to_value(SlotView::Effort { state: State::Waiting, level: "high".into(), blocks: 3 }).unwrap(),
                   serde_json::json!({"kind":"effort","state":"waiting","level":"high","blocks":3}));
    }

    fn done_age(b: &Board, slot: usize, tick: u64) -> Option<u8> {
        match &b.view(tick, true, 0).slots[slot] { SlotView::Session { done_age, .. } => *done_age, _ => None }
    }

    #[test] fn busy_to_done_starts_the_celebration() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.observe(10);
        assert_eq!(done_age(&b, 0, 10), None);
        b.update(vec![s("a", State::Done, 0, 1)]);
        b.observe(13);
        assert_eq!(done_age(&b, 0, 13), Some(0));
        assert_eq!(done_age(&b, 0, 14), Some(1));
        assert_eq!(done_age(&b, 0, 36), Some(23));
        assert_eq!(done_age(&b, 0, 37), None);
        b.press(0, 0);
        assert_eq!(b.open_page(), Some(pid_of("a")));
        assert_eq!(done_age(&b, 0, 15), Some(2));
    }

    #[test] fn no_celebration_without_a_busy_before() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Done, 0, 1), s("b", State::Waiting, 0, 2), s("c", State::Unknown, 0, 3)]);
        b.observe(0);
        assert_eq!(done_age(&b, 0, 0), None);
        b.observe(1);
        b.update(vec![s("a", State::Done, 0, 1), s("b", State::Done, 0, 2), s("c", State::Done, 0, 3)]);
        b.observe(4);
        for slot in 0..3 { assert_eq!(done_age(&b, slot, 4), None); }
    }

    #[test] fn a_new_prompt_ends_the_celebration() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.observe(1);
        b.update(vec![s("a", State::Done, 0, 1)]);
        b.observe(4);
        assert_eq!(done_age(&b, 0, 4), Some(0));
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.observe(7);
        assert_eq!(done_age(&b, 0, 7), None);
        assert!(matches!(b.view(7, true, 0).slots[0], SlotView::Session { state: State::Busy, .. }));
        b.update(vec![s("a", State::Done, 0, 1)]);
        b.observe(10);
        assert_eq!(done_age(&b, 0, 10), Some(0));
        // an open question shows as waiting: busy -> waiting -> busy -> done still starts over
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.observe(20);
        b.set_ask("a", 7, "x".into());
        b.observe(21);
        b.clear_ask(7);
        b.observe(22);
        b.update(vec![s("a", State::Done, 0, 1)]);
        b.observe(23);
        assert_eq!(done_age(&b, 0, 23), Some(0));
    }

    #[test] fn celebration_follows_the_process() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        b.observe(1);
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Done, 0, 2)]);
        b.observe(4);
        // /clear: same pid, new session id
        let mut cleared = s("b", State::Done, 0, 2);
        cleared.id = "b-new".into();
        b.update(vec![s("a", State::Busy, 0, 1), cleared.clone()]);
        b.observe(5);
        assert_eq!(done_age(&b, 1, 5), Some(1));
        // a closes, b moves to key 0
        b.update(vec![cleared]);
        b.expire(10_000);
        b.observe(6);
        assert_eq!(done_age(&b, 0, 6), Some(2));
        // b closes and returns as Done with the same pid: no celebration
        b.update(vec![]);
        b.observe(7);
        b.update(vec![s("b", State::Done, 0, 2)]);
        b.observe(8);
        assert_eq!(done_age(&b, 0, 8), None);
    }

    #[test] fn a_press_flashes_for_two_ticks() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        assert_eq!(b.press(3, 0), Action::None);
        assert_eq!(b.view(5, true, 0).flash, None);
        b.observe(5);
        assert_eq!(b.view(5, true, 0).flash, Some(Flash { slot: 3, age: 0 }));
        assert_eq!(b.view(6, true, 0).flash, Some(Flash { slot: 3, age: 1 }));
        assert_eq!(b.view(7, true, 0).flash, None);
        // a second press replaces the first
        b.press(3, 0);
        b.observe(8);
        b.press(7, 0);
        b.observe(9);
        assert_eq!(b.view(9, true, 0).flash, Some(Flash { slot: 7, age: 0 }));
        // a press that opens the page
        b.press(0, 0);
        b.observe(12);
        assert_eq!(b.view(12, true, 0).flash, Some(Flash { slot: 0, age: 0 }));
        assert!(b.open_page().is_some());
        // an ignored press right after an automatic close still lights up
        let mut b = two_busy();
        b.set_ask("b", 7, "x".into());
        b.press(1, 0);
        b.press(KEY_APPROVE, 1000);
        b.expire(2001);
        b.observe(20);
        b.press(13, 2500);
        assert_eq!(b.open_page(), None);
        b.observe(21);
        assert_eq!(b.view(21, true, 0).flash, Some(Flash { slot: 13, age: 0 }));
    }

    #[test] fn transitions_serialize_for_the_webview() {
        let v = serde_json::to_value(SlotView::Session { agent: Agent::Claude, state: State::Done, name: "kaido".into(), project: "kaido".into(), status: Some("2 h".into()), done_age: Some(3), look: "7-1000".into() }).unwrap();
        assert_eq!(v, serde_json::json!({"kind":"session","agent":"claude","state":"done","name":"kaido","project":"kaido","status":"2 h","done_age":3,"look":"7-1000"}));
        let mut b = Board::new();
        b.press(3, 0);
        assert_eq!(serde_json::to_value(b.view(0, true, 0)).unwrap()["flash"], serde_json::Value::Null);
        b.observe(0);
        assert_eq!(serde_json::to_value(b.view(0, true, 0)).unwrap()["flash"], serde_json::json!({"slot":3,"age":0}));
    }

    fn projects(n: usize) -> Vec<String> { ('a'..='z').take(n).map(|c| c.to_string()).collect() }
    fn proj(n: &str) -> SlotView { SlotView::Project { name: n.into() } }
    fn is_back(v: &SlotView) -> bool { matches!(v, SlotView::Control { icon, .. } if icon == "back") }

    #[test] fn new_key_opens_the_picker() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        assert_eq!(b.view(0, true, 0).slots[10], SlotView::Control { icon: "new".into(), label: "new".into(), sub: "no projects".into(), active: false });
        assert_eq!(b.press(10, 0), Action::None);
        assert!(matches!(b.view(0, true, 0).slots[0], SlotView::Session { .. }));
        b.set_projects(projects(14));
        assert_eq!(b.view(0, true, 0).slots[10], SlotView::Control { icon: "new".into(), label: "new".into(), sub: "session".into(), active: true });
        assert_eq!(b.press(10, 0), Action::None);
        let v = b.view(0, true, 0);
        assert_eq!((&v.slots[0], &v.slots[15]), (&proj("a"), &proj("l")));
        assert!(is_back(&v.slots[4]));
        assert_eq!(v.slots[16], SlotView::Control { icon: "next".into(), label: "more".into(), sub: "1/2".into(), active: true });
    }

    #[test] fn quiet_key_toggles_and_expires() {
        let mut b = Board::new();
        let sub = |b: &Board, now| match &b.view(0, true, now).slots[16] { SlotView::Control { icon, sub, active, .. } => (icon.clone(), sub.clone(), *active), v => panic!("{v:?}") };
        assert_eq!(sub(&b, 0), ("quiet".into(), "sound on".into(), false));
        b.press(16, 1_000);
        assert_eq!(b.quiet_until(1_000), Some(1_000 + QUIET_MS));
        assert_eq!(sub(&b, 1_000), ("quiet".into(), "60 min".into(), true));
        assert_eq!(sub(&b, 1_000 + 13 * 60_000 + 1).1, "47 min");
        assert_eq!(b.quiet_until(1_000 + QUIET_MS), None);
        assert_eq!(sub(&b, 1_000 + QUIET_MS).2, false);
        b.press(16, 2_000);
        assert_eq!(b.quiet_until(2_000), None);
        b.press(16, 3_000);
        b.press(16, 4_000);
        assert_eq!(b.quiet_until(4_000), None);
    }

    #[test] fn quiet_key_leaves_next_and_more_alone() {
        let mut b = Board::new();
        b.set_projects(projects(14));
        b.press(10, 0);
        b.press(16, 0);
        assert!(matches!(&b.view(0, true, 0).slots[16], SlotView::Control { sub, .. } if sub == "2/2"));
        assert_eq!(b.quiet_until(0), None);
    }

    #[test] fn picker_pages_and_back() {
        let mut b = Board::new();
        b.set_projects(projects(14));
        b.press(10, 0);
        b.press(16, 0);
        let v = b.view(0, true, 0);
        assert_eq!((&v.slots[0], &v.slots[1], &v.slots[2]), (&proj("m"), &proj("n"), &SlotView::Blank));
        assert!(matches!(&v.slots[16], SlotView::Control { sub, .. } if sub == "2/2"));
        b.press(16, 0);
        assert_eq!(b.view(0, true, 0).slots[0], proj("a"));
        b.press(16, 0);
        assert_eq!(b.press(2, 0), Action::None);
        assert!(matches!(b.view(0, true, 0).slots[2], SlotView::Blank));
        b.press(4, 0);
        assert!(matches!(b.view(0, true, 0).slots[10], SlotView::Control { .. }));
        assert!(!is_back(&b.view(0, true, 0).slots[4]));
        let mut b = Board::new();
        b.set_projects(projects(12));
        b.press(10, 0);
        assert_eq!(b.view(0, true, 0).slots[16], SlotView::Blank);
    }

    #[test] fn picking_launches() {
        let mut b = Board::new();
        b.set_projects(projects(3));
        b.press(10, 0);
        b.press(1, 0);
        let v = b.view(0, true, 0);
        assert_eq!((&v.slots[0], &v.slots[1], &v.slots[2], &v.slots[3]),
            (&proj("b"), &SlotView::Agent { agent: Agent::Claude }, &SlotView::Agent { agent: Agent::Codex }, &SlotView::Blank));
        b.press(4, 0);
        assert_eq!(b.view(0, true, 0).slots[0], proj("a"));
        b.press(1, 0);
        assert_eq!(b.press(2, 0), Action::Launch("b".into(), Agent::Codex));
        assert!(matches!(b.view(0, true, 0).slots[10], SlotView::Control { .. }));
    }

    #[test] fn picker_keeps_its_list_while_open() {
        let mut b = Board::default();
        b.set_projects(projects(3));
        b.press(KEY_NEW, 0);
        b.set_projects(vec!["z".into()]);
        assert_eq!(b.projects, projects(3));
    }

    #[test] fn picker_times_out() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        b.set_projects(projects(2));
        b.press(10, 0);
        b.expire(30_001);
        assert!(matches!(b.view(0, true, 0).slots[10], SlotView::Control { .. }));
        assert_eq!(b.press(0, 30_500), Action::None);
        assert_eq!(b.open_page(), None);
        b.press(0, 31_100);
        assert_eq!(b.open_page(), Some(pid_of("a")));
        // a session closes while the picker is open: the others stay put
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1), s("b", State::Busy, 0, 2)]);
        b.set_projects(projects(2));
        b.press(10, 0);
        b.update(vec![s("b", State::Busy, 0, 2)]);
        b.expire(10_000);
        assert_eq!(slot_of(&b, "b"), Some(1));
    }

    #[test] fn pattern_shows_on_the_strip() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.set_projects(projects(2));
        let strip = |b: &Board| { let v = b.view(0, true, 0); [v.slots[5].clone(), v.slots[11].clone(), v.slots[17].clone()] };
        let on = [0u8, 1, 2].map(|part| SlotView::Pattern { part });
        b.set_pattern(true);
        assert_eq!(strip(&b), on);
        b.press(0, 0);
        assert_eq!(strip(&b), on);
        b.press(4, 0);
        b.press(10, 0);
        assert_eq!(strip(&b), on);
        b.set_pattern(false);
        assert_eq!(strip(&b), [SlotView::Blank, SlotView::Blank, SlotView::Blank]);
    }

    #[test] fn sessions_view_orders_waiting_first() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Done, 10, 1), s("b", State::Busy, 20, 2), s("c", State::Waiting, 40, 3), s("d", State::Waiting, 30, 4), s("e", State::Busy, 35, 5)]);
        b.set_ask("e", 7, "Run npm test".into());
        let v = b.sessions_view();
        assert_eq!(v.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["d", "e", "c", "b", "a"]);
        assert_eq!(v[1].state, State::Waiting);
        assert_eq!(v[1].ask, Some(AskView { id: 7, text: "Run npm test".into(), tool: String::new(), command: String::new() }));
        assert!(v.iter().all(|x| x.line.is_none()));
    }

    #[test] fn picker_serializes_for_the_webview() {
        assert_eq!(serde_json::to_value(proj("harbor-tool")).unwrap(), serde_json::json!({"kind":"project","name":"harbor-tool"}));
        assert_eq!(serde_json::to_value(SlotView::Agent { agent: Agent::Codex }).unwrap(), serde_json::json!({"kind":"agent","agent":"codex"}));
        assert_eq!(serde_json::to_value(SlotView::Pattern { part: 2 }).unwrap(), serde_json::json!({"kind":"pattern","part":2}));
        let mut b = Board::new();
        b.update(vec![s("e", State::Busy, 35, 5)]);
        b.set_ask("e", 7, "Run npm test".into());
        let v = serde_json::to_value(&b.sessions_view()[0]).unwrap();
        assert!(v.get("id").is_none());
        assert_eq!(v["ask"], serde_json::json!({"id":7,"text":"Run npm test"}));
    }

    fn amb(widgets: &[&str], saver_min: u32) -> Config {
        Config { widgets: widgets.iter().map(|s| s.to_string()).collect(), rotate_min: 5, saver: Saver::Dance, saver_min, night: false }
    }

    #[test] fn the_widget_shows_on_the_strip() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Busy, 0, 1)]);
        b.ambient(0, 0, &amb(&["c2", "a1"], 10), &[]);
        let v = b.view(0, true, 0);
        assert_eq!(v.slots[5], SlotView::Widget { id: "c2".into(), part: 0 });
        assert_eq!(v.slots[17], SlotView::Widget { id: "c2".into(), part: 2 });
        b.press(0, 0);                                            // a page keeps the widget
        assert_eq!(b.view(0, true, 0).slots[11], SlotView::Widget { id: "c2".into(), part: 1 });
        b.set_pattern(true);                                      // the test pattern wins
        assert_eq!(b.view(0, true, 0).slots[5], SlotView::Pattern { part: 0 });
        b.set_pattern(false);
        b.ambient(1, 5 * 60_000, &amb(&["c2", "a1"], 10), &[]);
        assert_eq!(b.view(1, true, 0).slots[5], SlotView::Widget { id: "a1".into(), part: 0 });
        b.ambient(2, 0, &amb(&[], 10), &[]);
        assert_eq!(b.view(2, true, 0).slots[5], SlotView::Blank);
        assert_eq!(serde_json::to_string(&SlotView::Widget { id: "a3".into(), part: 1 }).unwrap(), r#"{"kind":"widget","id":"a3","part":1}"#);
    }

    #[test] fn the_screensaver_starts_when_all_is_done_and_a_press_only_wakes() {
        let mut b = Board::new();
        b.update(vec![s("a", State::Done, 0, 1)]);
        b.ambient(0, 0, &amb(&[], 1), &[]);
        assert!(b.view(0, true, 0).saver.is_none());
        b.ambient(1, 60_000, &amb(&[], 1), &[]);
        let v = b.view(1, true, 60_000);
        assert_eq!(v.saver.as_ref().map(|s| (s.kind, s.frame)), Some((Saver::Dance, 0)));
        assert!(serde_json::to_string(&v).unwrap().contains(r#""saver":{"kind":"dance","frame":0,"cast":[]}"#));
        assert_eq!(b.press(0, 61_000), Action::None);             // wakes the deck
        assert!(b.view(2, true, 61_000).saver.is_none());
        assert_eq!(b.open_page(), None);                          // and does not open the session under the finger
        b.observe(2);
        assert_eq!(b.view(2, true, 61_000).flash, None);
        b.press(0, 62_000);                                       // the next press is an ordinary one
        assert_eq!(b.open_page(), Some(pid_of("a")));
    }

    #[test] fn busy_waiting_or_a_question_keep_the_screensaver_off() {
        for (state, ask) in [(State::Busy, false), (State::Waiting, false), (State::Done, true)] {
            let mut b = Board::new();
            b.update(vec![s("a", state, 0, 1)]);
            if ask { b.set_ask("a", 7, "Run tests".into()); }
            b.ambient(0, 0, &amb(&[], 1), &[]);
            b.ambient(1, 120_000, &amb(&[], 1), &[]);
            assert!(b.view(1, true, 120_000).saver.is_none());
        }
        let mut b = Board::new();                                 // running, then a session starts working
        b.update(vec![s("a", State::Done, 0, 1)]);
        b.ambient(0, 0, &amb(&[], 1), &[]);
        b.ambient(1, 60_000, &amb(&[], 1), &[]);
        assert!(b.view(1, true, 60_000).saver.is_some());
        b.update(vec![s("a", State::Busy, 60_100, 1)]);
        b.ambient(2, 60_333, &amb(&[], 1), &[]);
        assert!(b.view(2, true, 60_333).saver.is_none());
    }

    #[test] fn show_now_starts_at_the_next_tick() {
        let mut b = Board::new();
        b.show_saver(Saver::Giant);
        b.ambient(0, 0, &amb(&[], 10), &[]);
        assert_eq!(b.view(0, true, 0).saver.map(|s| s.kind), Some(Saver::Giant));
    }
}
