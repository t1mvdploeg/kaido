use crate::board::SessionView;
use crate::sessions::{limits::Limits, Agent, State};
use serde::Serialize;
use std::collections::HashMap;

pub const WAITING_MS: u64 = 20_000;
pub const LIMIT_MS: u64 = 20_000;
pub const DONE_MS: u64 = 8_000;

/// The order is the rank: the first is the most important.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BubbleKind { Waiting, Limit, Done }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bubble { pub pid: u32, pub kind: BubbleKind, pub text: String }

struct Running { kind: BubbleKind, ends_ms: u64, seq: u64, key: &'static str }

/// Decides which speech bubbles show: one per session, none at the start.
#[derive(Default)]
pub struct Bubbles { prev: Option<HashMap<u32, State>>, warn: Vec<&'static str>, live: HashMap<u32, Running>, seq: u64 }

fn limit_text(key: &str, limits: &Limits) -> Option<String> {
    let (name, l) = match key {
        "claude_five" => ("Claude 5-hour", limits.claude_five),
        "claude_week" => ("Claude weekly", limits.claude_week),
        "codex_week" => ("Codex weekly", limits.codex_week),
        _ => return None,
    };
    Some(format!("{name} limit at {}%", l?.percent))
}

impl Bubbles {
    pub fn step(&mut self, now_ms: u64, sessions: &[SessionView], limits: &Limits, warn: &[&'static str]) -> Vec<Bubble> {
        let states: HashMap<u32, State> = sessions.iter().map(|s| (s.pid, s.state)).collect();
        let Some(prev) = self.prev.replace(states) else {
            self.warn = warn.to_vec();
            return Vec::new();
        };
        let prev_warn = std::mem::replace(&mut self.warn, warn.to_vec());
        let by_pid: HashMap<u32, &SessionView> = sessions.iter().map(|s| (s.pid, s)).collect();
        self.live.retain(|pid, b| now_ms < b.ends_ms && by_pid.get(pid).is_some_and(|s| match b.kind {
            BubbleKind::Waiting => s.state == State::Waiting,
            BubbleKind::Done => s.state == State::Done,
            BubbleKind::Limit => warn.contains(&b.key),
        }));
        let mut pops: Vec<(u32, BubbleKind, u64, &'static str)> = Vec::new();
        for s in sessions {
            let before = prev.get(&s.pid);
            if s.state == State::Waiting && before != Some(&State::Waiting) { pops.push((s.pid, BubbleKind::Waiting, WAITING_MS, "")); }
            if s.state == State::Done && before == Some(&State::Busy) { pops.push((s.pid, BubbleKind::Done, DONE_MS, "")); }
        }
        for &key in warn.iter().filter(|k| !prev_warn.contains(k)) {
            let agent = if key == "codex_week" { Agent::Codex } else { Agent::Claude };
            if let Some(s) = sessions.iter().find(|s| s.agent == agent).or(sessions.first()) { pops.push((s.pid, BubbleKind::Limit, LIMIT_MS, key)); }
        }
        for (pid, kind, ms, key) in pops {
            if self.live.get(&pid).is_some_and(|old| old.kind < kind) { continue }
            self.seq += 1;
            self.live.insert(pid, Running { kind, ends_ms: now_ms + ms, seq: self.seq, key });
        }
        let mut out: Vec<(BubbleKind, u64, Bubble)> = self.live.iter().filter_map(|(&pid, b)| {
            let s = by_pid[&pid];
            let text = match b.kind {
                BubbleKind::Waiting => s.ask.as_ref().map(|a| a.text.clone()).or_else(|| s.line.clone()).unwrap_or_else(|| "needs you".into()),
                BubbleKind::Done => "done".into(),
                BubbleKind::Limit => limit_text(b.key, limits)?,
            };
            Some((b.kind, b.seq, Bubble { pid, kind: b.kind, text }))
        }).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        out.into_iter().map(|(_, _, b)| b).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::AskView;
    use crate::sessions::limits::Limit;

    fn s(pid: u32, agent: Agent, state: State) -> SessionView {
        SessionView { id: String::new(), pid, agent, state, name: format!("p{pid}"), project: String::new(), cwd: String::new(),
            since_ms: 0, started_ms: 0, ask: None, line: None, look: String::new(), context_percent: None }
    }
    fn asking(pid: u32, text: &str) -> SessionView {
        SessionView { ask: Some(AskView { id: 7, text: text.into(), tool: String::new(), command: String::new() }), ..s(pid, C, State::Waiting) }
    }
    fn lim(p: u8) -> Option<Limit> { Some(Limit { percent: p, resets_ms: 9_999_999 }) }
    fn b(pid: u32, kind: BubbleKind, text: &str) -> Bubble { Bubble { pid, kind, text: text.into() } }
    fn pids(v: &[Bubble]) -> Vec<u32> { v.iter().map(|b| b.pid).collect() }
    const C: Agent = Agent::Claude;
    const NONE: Limits = Limits { claude_five: None, claude_week: None, codex_week: None };

    /// A bubbles that has seen `first` at t = 0.
    fn started(first: &[SessionView]) -> Bubbles { let mut x = Bubbles::default(); x.step(0, first, &NONE, &[]); x }

    #[test] fn nothing_pops_at_start() {
        let mut x = Bubbles::default();
        let ss = [s(1, C, State::Waiting), s(2, C, State::Done), s(3, C, State::Busy)];
        let l = Limits { claude_five: lim(90), ..NONE };
        assert_eq!(x.step(0, &ss, &l, &["claude_five"]), vec![]);
        assert_eq!(x.step(1_000, &ss, &l, &["claude_five"]), vec![]);
    }

    #[test] fn waiting_and_done_get_a_bubble() {
        let mut x = started(&[s(1, C, State::Busy), s(2, C, State::Busy)]);
        let ss = [s(1, C, State::Done), asking(2, "Run npm test")];
        assert_eq!(x.step(1_000, &ss, &NONE, &[]), vec![b(2, BubbleKind::Waiting, "Run npm test"), b(1, BubbleKind::Done, "done")]);
        let ss = [s(1, C, State::Done), asking(2, "Run the tests")];
        assert_eq!(x.step(2_000, &ss, &NONE, &[])[0], b(2, BubbleKind::Waiting, "Run the tests"));
        let mut w = s(3, C, State::Waiting);
        w.line = Some("Shall I push?".into());
        assert_eq!(started(&[]).step(1_000, &[w], &NONE, &[]), vec![b(3, BubbleKind::Waiting, "Shall I push?")]);
        // new as Waiting gets one, new as Done does not; no ask and no line: "needs you"
        assert_eq!(started(&[]).step(1_000, &[s(4, C, State::Waiting), s(5, C, State::Done)], &NONE, &[]), vec![b(4, BubbleKind::Waiting, "needs you")]);
    }

    #[test] fn a_bubble_ends() {
        let done = |n| { let mut x = started(&[s(1, C, State::Busy)]); x.step(1_000, &[s(1, C, State::Done)], &NONE, &[]); x.step(n, &[s(1, C, State::Done)], &NONE, &[]).len() };
        assert_eq!((done(8_999), done(9_000)), (1, 0));
        let wait = |n, now: &[SessionView]| { let mut x = started(&[s(1, C, State::Busy)]); x.step(1_000, &[s(1, C, State::Waiting)], &NONE, &[]); x.step(n, now, &NONE, &[]).len() };
        let w = [s(1, C, State::Waiting)];
        assert_eq!((wait(20_999, &w), wait(21_000, &w)), (1, 0));
        assert_eq!(wait(2_000, &[s(1, C, State::Busy)]), 0);
        assert_eq!(wait(2_000, &[]), 0);
    }

    #[test] fn a_limit_bubble_goes_to_that_agent() {
        let ss = [s(5, Agent::Codex, State::Busy), s(6, C, State::Busy)];
        let five = Limits { claude_five: lim(86), ..NONE };
        let mut x = started(&ss);
        assert_eq!(x.step(1_000, &ss, &five, &["claude_five"]), vec![b(6, BubbleKind::Limit, "Claude 5-hour limit at 86%")]);
        // the same key again: no new bubble, so the end time does not move
        assert_eq!(x.step(20_999, &ss, &five, &["claude_five"]).len(), 1);
        assert_eq!(x.step(21_000, &ss, &five, &["claude_five"]), vec![]);
        // key gone: bubble gone
        let mut x = started(&ss);
        x.step(1_000, &ss, &five, &["claude_five"]);
        assert_eq!(x.step(2_000, &ss, &NONE, &[]), vec![]);
        let week = Limits { claude_week: lim(91), ..NONE };
        assert_eq!(started(&ss).step(1_000, &ss, &week, &["claude_week"]), vec![b(6, BubbleKind::Limit, "Claude weekly limit at 91%")]);
        let codex = Limits { codex_week: lim(80), ..NONE };
        assert_eq!(started(&ss).step(1_000, &ss, &codex, &["codex_week"]), vec![b(5, BubbleKind::Limit, "Codex weekly limit at 80%")]);
        let only = [s(5, Agent::Codex, State::Busy), s(8, Agent::Codex, State::Busy)];
        assert_eq!(started(&only).step(1_000, &only, &five, &["claude_five"]), vec![b(5, BubbleKind::Limit, "Claude 5-hour limit at 86%")]);
        assert_eq!(started(&[]).step(1_000, &[], &five, &["claude_five"]), vec![]);
    }

    #[test] fn most_important_first() {
        let five = Limits { claude_five: lim(86), ..NONE };
        // a Done at 1, a Limit at 2 (first Claude session) and a Waiting at 3, all at once
        let mut x = started(&[s(2, C, State::Busy), s(1, C, State::Busy), s(3, C, State::Busy)]);
        let out = x.step(1_000, &[s(2, C, State::Busy), s(1, C, State::Done), s(3, C, State::Waiting)], &five, &["claude_five"]);
        assert_eq!(pids(&out), vec![3, 2, 1]);
        // two Waiting: the last to start first
        let mut x = started(&[s(1, C, State::Busy), s(2, C, State::Busy)]);
        x.step(1_000, &[s(1, C, State::Waiting), s(2, C, State::Busy)], &NONE, &[]);
        let out = x.step(2_000, &[s(1, C, State::Waiting), s(2, C, State::Waiting)], &NONE, &[]);
        assert_eq!(pids(&out), vec![2, 1]);
        // a Limit bubble gives way to Waiting; a Waiting bubble stays when a limit comes
        let mut x = started(&[s(2, C, State::Busy)]);
        x.step(1_000, &[s(2, C, State::Busy)], &five, &["claude_five"]);
        assert_eq!(x.step(2_000, &[s(2, C, State::Waiting)], &five, &["claude_five"])[0].kind, BubbleKind::Waiting);
        let mut x = started(&[s(3, C, State::Busy)]);
        x.step(1_000, &[s(3, C, State::Waiting)], &NONE, &[]);
        assert_eq!(x.step(2_000, &[s(3, C, State::Waiting)], &five, &["claude_five"])[0].kind, BubbleKind::Waiting);
    }

    #[test] fn bubbles_serialize() {
        assert_eq!(serde_json::to_value(b(7, BubbleKind::Limit, "x")).unwrap(), serde_json::json!({"pid":7,"kind":"limit","text":"x"}));
    }
}
