use crate::ambient::Cast;
use crate::sessions::{Agent, State};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const GAP_MS: u64 = 5_000; // longer silence (Kaido off, pc asleep) ends the block
pub const SAMPLE_MS: u64 = 300_000;

#[derive(Clone, Debug)]
pub struct Live { pub key: String, pub name: String, pub project: String, pub agent: Agent, pub state: State }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span { pub from_ms: u64, pub to_ms: u64, pub state: State }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track { pub key: String, pub name: String, #[serde(default)] pub project: String, pub agent: Agent, pub spans: Vec<Span> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample { pub at_ms: u64, pub claude_five: Option<u8>, pub claude_week: Option<u8>, pub codex_week: Option<u8> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Day { pub day: u64, pub tracks: Vec<Track>, pub samples: Vec<Sample>, #[serde(default)] pub asks: Vec<AskRecord> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome { Approved, Denied, Unanswered }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AskRecord { pub at_ms: u64, pub name: String, pub project: String, pub title: String, pub tool: String, pub command: String, pub outcome: Outcome }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub sessions: usize, pub busy_ms: u64, pub waited_ms: u64,
    pub finished: usize, pub first_ms: Option<u64>, pub longest_name: String, pub longest_ms: u64,
    pub asked: usize, pub approved: usize, pub denied: usize,
}

const DAY_MS: i64 = 86_400_000;

/// Day number for a UTC time and a local offset (local minus UTC, in ms); the day turns at local midnight.
pub fn day_at(now_ms: u64, offset_ms: i64) -> u64 { (now_ms as i64 + offset_ms).div_euclid(DAY_MS) as u64 }

pub fn day_of(now_ms: u64) -> u64 { day_at(now_ms, crate::win::clock::local_offset_ms()) }

impl Day {
    pub fn record(&mut self, now_ms: u64, live: &[Live]) {
        for l in live {
            let i = match self.tracks.iter().position(|t| t.key == l.key) {
                Some(i) => i,
                None => {
                    self.tracks.push(Track { key: l.key.clone(), name: l.name.clone(), project: l.project.clone(), agent: l.agent, spans: vec![] });
                    self.tracks.len() - 1
                }
            };
            let t = &mut self.tracks[i];
            t.name = l.name.clone();
            t.project = l.project.clone();
            match t.spans.last_mut() {
                Some(s) if s.state == l.state && now_ms.saturating_sub(s.to_ms) <= GAP_MS => s.to_ms = now_ms,
                _ => t.spans.push(Span { from_ms: now_ms, to_ms: now_ms, state: l.state }),
            }
        }
    }

    /// One figure per (agent, project), the most recently seen first; an old day file without a project falls back to the name.
    pub fn cast(&self, max: usize) -> Vec<Cast> {
        let end = |t: &Track| t.spans.last().map_or(0, |s| s.to_ms);
        let mut tracks: Vec<&Track> = self.tracks.iter().collect();
        tracks.sort_by(|a, b| end(b).cmp(&end(a)).then_with(|| a.key.cmp(&b.key)));
        let mut out: Vec<Cast> = vec![];
        for t in tracks {
            let project = if t.project.is_empty() { t.name.clone() } else { t.project.clone() };
            if !out.iter().any(|c| c.agent == t.agent && c.project == project) {
                out.push(Cast { agent: t.agent, project, name: t.name.clone(), look: t.key.clone() });
            }
        }
        out.truncate(max);
        out
    }

    pub fn sample(&mut self, now_ms: u64, claude_five: Option<u8>, claude_week: Option<u8>, codex_week: Option<u8>) {
        let due = match self.samples.last() {
            None => true,
            Some(s) => now_ms.saturating_sub(s.at_ms) >= SAMPLE_MS
                || (s.claude_five, s.claude_week, s.codex_week) != (claude_five, claude_week, codex_week),
        };
        if due { self.samples.push(Sample { at_ms: now_ms, claude_five, claude_week, codex_week }); }
    }

    pub fn record_ask(&mut self, mut r: AskRecord) {
        // shortcut: only for the list; the whole command is in the transcript
        r.command = r.command.chars().take(300).collect();
        self.asks.push(r);
    }

    /// The newest approved or denied asks first, at most `n`.
    pub fn answered(&self, n: usize) -> Vec<AskRecord> {
        let mut v: Vec<AskRecord> = self.asks.iter().filter(|r| r.outcome != Outcome::Unanswered).cloned().collect();
        v.sort_by(|a, b| b.at_ms.cmp(&a.at_ms));
        v.truncate(n);
        v
    }

    pub fn summary(&self) -> Summary {
        let busy = |t: &Track| t.spans.iter().filter(|s| s.state == State::Busy).map(|s| s.to_ms - s.from_ms).sum::<u64>();
        let sum = |st: State| self.tracks.iter().flat_map(|t| &t.spans).filter(|s| s.state == st).map(|s| s.to_ms - s.from_ms).sum();
        let longest = self.tracks.iter().map(|t| (busy(t), t)).filter(|(b, _)| *b > 0).max_by_key(|(b, _)| *b);
        let count = |o: Outcome| self.asks.iter().filter(|r| r.outcome == o).count();
        Summary {
            sessions: self.tracks.len(), busy_ms: sum(State::Busy), waited_ms: sum(State::Waiting),
            finished: self.tracks.iter().filter(|t| t.spans.last().is_some_and(|s| s.state == State::Done)).count(),
            first_ms: self.tracks.iter().flat_map(|t| &t.spans).map(|s| s.from_ms).min(),
            longest_name: longest.map_or(String::new(), |(_, t)| t.name.clone()), longest_ms: longest.map_or(0, |(b, _)| b),
            asked: self.asks.len(), approved: count(Outcome::Approved), denied: count(Outcome::Denied),
        }
    }

    pub fn load(dir: &Path, day: u64) -> Day {
        std::fs::read_to_string(dir.join(format!("{day}.json")))
            .ok()
            .and_then(|t| serde_json::from_str::<Day>(&t).ok())
            .map(|d| Day { day, ..d })
            .unwrap_or(Day { day, ..Day::default() })
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        crate::settings::write_atomic(&dir.join(format!("{}.json", self.day)), &serde_json::to_vec(self).map_err(std::io::Error::other)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(state: State) -> Vec<Live> {
        vec![Live { key: "a".into(), name: "a".into(), project: "a".into(), agent: Agent::Claude, state }]
    }
    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("kaido-stats-{}-{}", name, std::process::id()))
    }
    fn span(from_ms: u64, to_ms: u64, state: State) -> Span { Span { from_ms, to_ms, state } }

    #[test]
    fn spans_follow_the_state() {
        let mut d = Day::default();
        d.record(1_000, &a(State::Busy));
        d.record(2_000, &a(State::Busy));
        d.record(3_000, &a(State::Waiting));
        d.record(4_000, &a(State::Waiting));
        assert_eq!(d.tracks[0].spans, vec![span(1_000, 2_000, State::Busy), span(3_000, 4_000, State::Waiting)]);
    }

    #[test]
    fn a_gap_starts_a_new_span() {
        let mut d = Day::default();
        d.record(1_000, &a(State::Busy));
        d.record(2_000, &a(State::Busy));
        d.record(7_200_000, &a(State::Busy));
        assert_eq!(d.tracks[0].spans.len(), 2);
        assert_eq!(d.summary().busy_ms, 1_000);
    }

    #[test]
    fn summary_counts_sessions_and_time() {
        let mut d = Day::default();
        let two = |sa, sb| vec![
            Live { key: "a".into(), name: "a".into(), project: "a".into(), agent: Agent::Claude, state: sa },
            Live { key: "b".into(), name: "b".into(), project: "b".into(), agent: Agent::Codex, state: sb },
        ];
        d.record(0, &two(State::Busy, State::Busy));
        d.record(4_000, &two(State::Busy, State::Busy));
        // simulate a long run with 1 s steps for a, b
        let mut t = 4_000;
        while t < 60_000 { t += 1_000; d.record(t, &two(State::Busy, if t <= 10_000 { State::Busy } else { State::Done })); }
        // a waits 30 s, then its session closes
        d.record(61_000, &a(State::Waiting));
        let mut t = 61_000;
        while t < 90_000 { t += 1_000; d.record(t, &a(State::Waiting)); }
        let s = d.summary();
        assert_eq!(s.sessions, 2);
        assert_eq!(s.busy_ms, 60_000 + 10_000);
        assert_eq!(s.waited_ms, 29_000);
    }

    fn rec(at_ms: u64, outcome: Outcome) -> AskRecord {
        AskRecord { at_ms, name: "harbor-tool · api".into(), project: "harbor-tool".into(), title: "Run the migration".into(), tool: "Bash".into(), command: "npx prisma migrate dev".into(), outcome }
    }

    #[test] fn asks_are_counted_per_day() {
        let mut d = Day::default();
        d.record_ask(rec(1_000, Outcome::Approved)); d.record_ask(rec(2_000, Outcome::Denied)); d.record_ask(rec(3_000, Outcome::Unanswered));
        let s = d.summary();
        assert_eq!((s.asked, s.approved, s.denied), (3, 1, 1));
    }
    #[test] fn answered_is_newest_first_without_unanswered() {
        let mut d = Day::default();
        for (t, o) in [(1, Outcome::Approved), (2, Outcome::Unanswered), (3, Outcome::Denied), (4, Outcome::Approved)] { d.record_ask(rec(t, o)); }
        assert_eq!(d.answered(2).iter().map(|r| r.at_ms).collect::<Vec<_>>(), vec![4, 3]);
        assert_eq!(d.answered(8).len(), 3);
    }
    #[test] fn record_ask_caps_long_commands() {
        let mut d = Day::default();
        d.record_ask(AskRecord { command: "x".repeat(4000), ..rec(1, Outcome::Approved) });
        assert_eq!(d.asks[0].command.chars().count(), 300);
    }
    #[test] fn old_day_file_without_asks_loads() {
        let old: Day = serde_json::from_str(r#"{"day":1,"tracks":[],"samples":[]}"#).unwrap();
        assert!(old.asks.is_empty());
        assert_eq!(serde_json::to_value(rec(1, Outcome::Denied)).unwrap()["outcome"], "denied");
    }
    #[test] fn summary_has_the_calm_numbers() {
        let t = |k: &str, spans| Track { key: k.into(), name: k.into(), project: k.into(), agent: Agent::Claude, spans };
        let d = Day { tracks: vec![
            t("a", vec![span(0, 60_000, State::Busy), span(61_000, 62_000, State::Done)]),
            t("b", vec![span(10_000, 20_000, State::Busy)]),
        ], ..Day::default() };
        let s = d.summary();
        assert_eq!((s.finished, s.first_ms, s.longest_name.as_str(), s.longest_ms), (1, Some(0), "a", 60_000));
        assert_eq!(Day::default().summary().first_ms, None);
    }

    #[test]
    fn the_day_turns_at_local_midnight() {
        let h = 3_600_000u64;
        let off = 2 * h as i64; // UTC+2: 21:30 UTC is 23:30 local, 22:30 UTC is 00:30 the next local day
        let base = 10 * 86_400_000;
        assert_ne!(day_at(base + 21 * h + h / 2, off), day_at(base + 22 * h + h / 2, off));
        assert_eq!(day_at(base + 21 * h + h / 2, 0), day_at(base + 22 * h + h / 2, 0)); // UTC would not split them
    }

    #[test]
    fn samples_at_most_every_five_minutes() {
        let mut d = Day::default();
        d.sample(0, Some(10), None, None);
        d.sample(60_000, Some(10), None, None);
        assert_eq!(d.samples.len(), 1);
        d.sample(120_000, Some(11), None, None);
        assert_eq!(d.samples.len(), 2);
        d.sample(420_000, Some(11), None, None);
        assert_eq!(d.samples.len(), 3);
    }

    #[test]
    fn a_new_day_starts_empty() {
        assert_eq!(day_at(86_399_999, 0), 0);
        assert_eq!(day_at(86_400_000, 0), 1);
        let dir = tmp("newday");
        let d = Day::load(&dir, 7);
        assert_eq!(d.day, 7);
        assert!(d.tracks.is_empty());
    }

    #[test]
    fn cast_is_todays_figures_latest_first() {
        let live = |key: &str, project: &str, agent| Live { key: key.into(), name: format!("{project} · x"), project: project.into(), agent, state: State::Done };
        let mut d = Day::default();
        d.record(1_000, &[live("1", "harbor-tool", Agent::Claude), live("2", "wine-notes", Agent::Codex)]);
        d.record(2_000, &[live("2", "wine-notes", Agent::Codex), live("3", "harbor-tool", Agent::Claude), live("4", "harbor-tool", Agent::Codex)]);
        let c = d.cast(5);
        assert_eq!(c.iter().map(|c| (c.agent, c.project.as_str())).collect::<Vec<_>>(),
            vec![(Agent::Codex, "wine-notes"), (Agent::Claude, "harbor-tool"), (Agent::Codex, "harbor-tool")]);
        assert_eq!(c[0].name, "wine-notes · x");
        assert_eq!(c[0].look, "2");
        assert_eq!(d.cast(2).len(), 2);
        let old: Day = serde_json::from_str(r#"{"day":1,"tracks":[{"key":"9","name":"tide-tables","agent":"claude","spans":[]}],"samples":[]}"#).unwrap();
        assert_eq!(old.cast(5)[0].project, "tide-tables"); // a day file from before: the name stands in for the project
    }

    #[test]
    fn survives_a_broken_file() {
        let dir = tmp("broken");
        let mut d = Day::load(&dir, 3);
        d.record(1_000, &a(State::Busy));
        d.save(&dir).unwrap();
        assert_eq!(Day::load(&dir, 3), d);
        std::fs::write(dir.join("3.json"), "garbage").unwrap();
        let e = Day::load(&dir, 3);
        assert_eq!(e.day, 3);
        assert!(e.tracks.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
