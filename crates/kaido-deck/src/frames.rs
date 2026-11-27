//! Desired vs. shown image per slot, so only changes are sent.
use crate::protocol::SLOT_COUNT;

/// Per-slot JPEG bookkeeping: what we want on each key and what the deck currently shows.
pub struct Frames {
    desired: [Option<Vec<u8>>; SLOT_COUNT],
    shown: [Option<Vec<u8>>; SLOT_COUNT],
}

impl Default for Frames {
    fn default() -> Self { Self::new() }
}

impl Frames {
    pub fn new() -> Self {
        Self { desired: Default::default(), shown: Default::default() }
    }
    pub fn set(&mut self, slot: usize, jpeg: Vec<u8>) {
        if slot < SLOT_COUNT { self.desired[slot] = Some(jpeg); }
    }
    pub fn pending(&self) -> Vec<usize> {
        (0..SLOT_COUNT).filter(|&i| self.desired[i].is_some() && self.desired[i] != self.shown[i]).collect()
    }
    /// At most `max` pending slots, starting at `from` and wrapping round, so every changed key gets its turn.
    pub fn next(&self, from: usize, max: usize) -> Vec<usize> {
        let mut p = self.pending();
        let split = p.iter().position(|&i| i >= from).unwrap_or(p.len());
        p.rotate_left(split);
        p.truncate(max);
        p
    }
    pub fn desired(&self, slot: usize) -> Option<&[u8]> {
        self.desired.get(slot)?.as_deref()
    }
    pub fn mark_shown(&mut self, slot: usize) {
        if slot < SLOT_COUNT { self.shown[slot] = self.desired[slot].clone(); }
    }
    pub fn forget_shown(&mut self) {
        self.shown = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn frames_send_only_changes() {
        let mut f = Frames::new();
        assert!(f.pending().is_empty());
        f.set(3, vec![1]); f.set(0, vec![2]);
        assert_eq!(f.pending(), vec![0, 3]);
        f.mark_shown(0); f.mark_shown(3);
        f.set(3, vec![1]);                       // same image: nothing to do
        assert!(f.pending().is_empty());
        f.set(3, vec![9]);
        assert_eq!(f.pending(), vec![3]);
        f.mark_shown(3);
        f.forget_shown();                        // reconnected
        assert_eq!(f.pending(), vec![0, 3]);
    }

    #[test] fn next_takes_turns() {
        let mut f = Frames::new();
        for i in 0..18 { f.set(i, vec![i as u8]); }
        assert_eq!(f.next(0, 6), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(f.next(16, 6), vec![16, 17, 0, 1, 2, 3]); // wraps round
        for i in 0..6 { f.mark_shown(i); }
        assert_eq!(f.next(6, 6), vec![6, 7, 8, 9, 10, 11]);
        assert_eq!(f.next(0, 3), vec![6, 7, 8]);              // from a slot that has nothing to send
        assert!(Frames::new().next(5, 6).is_empty());
    }
}
