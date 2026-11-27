//! What the deck shows by itself: the rotating widget and the screensaver rules. No Windows calls.
use crate::sessions::Agent;
use crate::settings::Saver;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cast { pub agent: Agent, pub project: String, pub name: String, pub look: String }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SaverView { pub kind: Saver, pub frame: u32, pub cast: Vec<Cast> }

#[derive(Clone, Debug, PartialEq)]
pub struct Config { pub widgets: Vec<String>, pub rotate_min: u32, pub saver: Saver, pub saver_min: u32, pub night: bool }

/// `open`: a subfolder, the project picker or the test pattern is showing. `pids` is sorted.
pub struct Now<'a> { pub waiting: usize, pub busy: usize, pub open: bool, pub pids: &'a [u32] }

pub fn widget_at(widgets: &[String], rotate_min: u32, now_ms: u64) -> Option<&str> {
    if widgets.is_empty() { return None; }
    let slot = now_ms / (rotate_min.max(1) as u64 * 60_000);
    Some(widgets[(slot % widgets.len() as u64) as usize].as_str())
}

type Snap = (usize, usize, bool, Vec<u32>);

struct Run { kind: Saver, tick: u64, cast: Vec<Cast>, at: Snap }

#[derive(Default)]
pub struct Idle { begin: Option<u64>, last: Option<Snap>, run: Option<Run>, prev: Option<Saver>, want: Option<Saver>, shown: bool }

impl Idle {
    /// Once per tick.
    pub fn step(&mut self, tick: u64, now_ms: u64, now: &Now, cfg: &Config, cast: &[Cast]) {
        let snap: Snap = (now.waiting, now.busy, now.open, now.pids.to_vec());
        let calm = now.waiting == 0 && now.busy == 0 && !now.open;
        // "Show now" is an explicit wish and may run at night; an automatic one stops.
        if cfg.night && !self.shown { self.run = None; self.begin = Some(now_ms); }
        if let Some(r) = &self.run {
            if r.at != snap { self.run = None; self.shown = false; self.begin = Some(now_ms); }
        } else {
            if self.begin.is_none() || !calm || self.last.as_ref().is_some_and(|l| l.3 != snap.3) { self.begin = Some(now_ms); }
            let waited = now_ms.saturating_sub(self.begin.unwrap_or(now_ms)) >= cfg.saver_min as u64 * 60_000;
            if self.want.is_some() || (calm && waited && !cfg.night) {
                self.shown = self.want.is_some();
                let asked = self.want.take().unwrap_or(cfg.saver);
                let kind = if asked == Saver::Shuffle { self.next_kind(now_ms) } else { asked };
                self.prev = Some(kind);
                self.run = Some(Run { kind, tick, cast: cast.to_vec(), at: snap.clone() });
            }
        }
        self.last = Some(snap);
    }

    fn next_kind(&self, now_ms: u64) -> Saver {
        match self.prev.and_then(|p| Saver::KINDS.iter().position(|k| *k == p)) {
            Some(i) => Saver::KINDS[(i + 1) % 4],
            None => Saver::KINDS[(now_ms / 1000 % 4) as usize],
        }
    }

    /// A press: the wait starts over; true when the screensaver ran (that press only wakes the deck).
    pub fn touch(&mut self, now_ms: u64) -> bool {
        self.begin = Some(now_ms);
        self.want = None;
        self.shown = false;
        self.run.take().is_some()
    }

    /// "Show now": starts at the next step, calm or not.
    pub fn show(&mut self, kind: Saver) { self.run = None; self.want = Some(kind); }

    pub fn view(&self, tick: u64) -> Option<SaverView> {
        self.run.as_ref().map(|r| SaverView { kind: r.kind, frame: tick.saturating_sub(r.tick) as u32, cast: r.cast.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MIN: u64 = 60_000;
    fn cfg(min: u32, saver: Saver) -> Config { Config { widgets: vec![], rotate_min: 5, saver, saver_min: min, night: false } }
    fn calm(pids: &[u32]) -> Now<'_> { Now { waiting: 0, busy: 0, open: false, pids } }

    #[test]
    fn widgets_rotate_on_the_clock() {
        let w: Vec<String> = ["a3", "c2", "b1"].iter().map(|s| s.to_string()).collect();
        assert_eq!(widget_at(&[], 5, 0), None);
        assert_eq!(widget_at(&w[..1], 5, 99 * MIN), Some("a3"));
        assert_eq!(widget_at(&w, 5, 5 * MIN - 1), Some("a3"));
        assert_eq!(widget_at(&w, 5, 5 * MIN), Some("c2"));
        assert_eq!(widget_at(&w, 5, 15 * MIN), Some("a3"));
        assert_eq!(widget_at(&w, 0, 2 * MIN), Some("b1")); // 0 counts as 1 minute
    }

    #[test]
    fn starts_after_the_wait_and_counts_frames() {
        let (mut i, c) = (Idle::default(), cfg(10, Saver::Ring));
        i.step(0, 0, &calm(&[1]), &c, &[]);
        i.step(1, 10 * MIN - 1, &calm(&[1]), &c, &[]);
        assert_eq!(i.view(1), None);
        let cast = vec![Cast { agent: Agent::Claude, project: "harbor-tool".into(), name: "harbor-tool".into(), look: "1-1".into() }];
        i.step(2, 10 * MIN, &calm(&[1]), &c, &cast);
        assert_eq!(i.view(2), Some(SaverView { kind: Saver::Ring, frame: 0, cast: cast.clone() }));
        i.step(9, 10 * MIN + 2_331, &calm(&[1]), &c, &[]); // the cast is fixed at the start
        assert_eq!(i.view(9), Some(SaverView { kind: Saver::Ring, frame: 7, cast }));
        assert_eq!(i.view(1).map(|v| v.frame), Some(0)); // a tick before the start does not underflow
    }

    #[test]
    fn anything_happening_stops_it() {
        for now in [Now { busy: 1, ..calm(&[1]) }, Now { waiting: 1, ..calm(&[1]) }, Now { open: true, ..calm(&[1]) }, calm(&[1, 2]), calm(&[])] {
            let (mut i, c) = (Idle::default(), cfg(1, Saver::Dance));
            i.step(0, 0, &calm(&[1]), &c, &[]);
            i.step(1, MIN, &calm(&[1]), &c, &[]);
            assert!(i.view(1).is_some());
            i.step(2, MIN + 333, &now, &c, &[]);
            assert_eq!(i.view(2), None);
            i.step(3, 2 * MIN, &calm(now.pids), &c, &[]); // the wait starts over
            assert_eq!(i.view(3), None);
        }
    }

    #[test]
    fn night_keeps_it_off_but_show_now_works() {
        let (mut i, c) = (Idle::default(), Config { night: true, ..cfg(1, Saver::Ring) });
        i.step(0, 0, &calm(&[1]), &c, &[]);
        i.step(1, 5 * MIN, &calm(&[1]), &c, &[]);
        assert_eq!(i.view(1), None);
        i.show(Saver::Dance);
        i.step(2, 5 * MIN + 333, &calm(&[1]), &c, &[]);
        i.step(3, 5 * MIN + 666, &calm(&[1]), &c, &[]);
        assert!(i.view(3).is_some());
        let day = Config { night: false, ..c };
        let (mut j, ) = (Idle::default(),);
        j.step(0, 0, &calm(&[1]), &Config { night: false, ..day.clone() }, &[]);
        j.step(1, MIN, &calm(&[1]), &day, &[]);
        assert!(j.view(1).is_some());
        j.step(2, MIN + 333, &calm(&[1]), &Config { night: true, ..day }, &[]);
        assert_eq!(j.view(2), None); // a running one stops when the night starts
    }

    #[test]
    fn a_press_wakes_and_restarts_the_wait() {
        let (mut i, c) = (Idle::default(), cfg(1, Saver::Giant));
        i.step(0, 0, &calm(&[]), &c, &[]);
        assert!(!i.touch(30_000)); // not running: an ordinary press
        i.step(1, MIN, &calm(&[]), &c, &[]);
        assert_eq!(i.view(1), None); // the press at 30 s moved the start to 90 s
        i.step(2, MIN + 30_000, &calm(&[]), &c, &[]);
        assert!(i.view(2).is_some()); // no sessions at all counts as "all done"
        assert!(i.touch(MIN + 31_000)); // running: this press only wakes the deck
        assert_eq!(i.view(3), None);
    }

    #[test]
    fn shuffle_never_repeats() {
        let (mut i, c, mut seen) = (Idle::default(), cfg(1, Saver::Shuffle), Vec::new());
        for round in 0..12u64 {
            let t = round * 10 * MIN;
            i.step(round * 10, t, &calm(&[]), &c, &[]);
            i.step(round * 10 + 1, t + MIN, &calm(&[]), &c, &[]);
            let kind = i.view(round * 10 + 1).unwrap().kind;
            assert!(Saver::KINDS.contains(&kind));
            assert_ne!(seen.last(), Some(&kind));
            seen.push(kind);
            i.touch(t + MIN + 1);
        }
        assert!(Saver::KINDS.iter().all(|k| seen.contains(k))); // every one gets a turn
    }

    #[test]
    fn show_now_runs_until_something_changes() {
        let (mut i, c) = (Idle::default(), cfg(10, Saver::Shuffle));
        let busy = Now { busy: 1, ..calm(&[1]) };
        i.step(0, 0, &busy, &c, &[]);
        i.show(Saver::Catch);
        i.step(1, 333, &busy, &c, &[]);
        assert_eq!(i.view(1).map(|v| (v.kind, v.frame)), Some((Saver::Catch, 0)));
        i.step(2, 666, &busy, &c, &[]);
        assert!(i.view(2).is_some());
        i.step(3, 999, &Now { waiting: 1, ..calm(&[1]) }, &c, &[]);
        assert_eq!(i.view(3), None);
        i.step(4, 1_200, &calm(&[1]), &c, &[]);
        i.show(Saver::Catch);
        i.step(5, 1_500, &calm(&[1]), &c, &[]);
        i.show(Saver::Ring); // while one runs: the new kind starts over
        i.step(6, 1_800, &calm(&[1]), &c, &[]);
        assert_eq!(i.view(6).map(|v| (v.kind, v.frame)), Some((Saver::Ring, 0)));
    }
}
