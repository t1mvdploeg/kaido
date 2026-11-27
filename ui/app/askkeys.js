/* Rules for the A/D/O keys on a permission question, shared by the main window and the Flyout.
   KaidoApp.ask = { press(key, repeat, shownMs, nowMs), tracker(), rotate(pids, front, step), flash(buttons) }.
   Key repeat never answers, and Approve/Deny wait MIN_AGE ms after a question became the target of A/D (tracker().see), so a
   press meant for the previous question does not land on the new one, also when that question was already in the list. */
(() => {
  const MIN_AGE = 500;
  const ask = {
    MIN_AGE,
    // 'a' | 'd' | 'o': do it; 'ignore': the key is ours but this press does nothing; null: not our key
    press(key, repeat, shownMs, now) {
      if (key !== 'a' && key !== 'd' && key !== 'o') return null;
      if (repeat) return 'ignore';
      if (key !== 'o' && shownMs != null && now - shownMs < MIN_AGE) return 'ignore';
      return key;
    },
    // one per box that A/D act on: see(askId or null, now) notes when the target changed; .at is when the current one became it
    tracker() {
      let key = null, at = null;
      return { see(k, now) { if (k !== key) { key = k; at = k == null ? null : now; } return at; }, get at() { return at; } };
    },
    // the next (step 1) or previous (-1) pid after `front`, round; `front` not in the list: the first; empty: null
    rotate(pids, front, step) {
      if (!pids.length) return null;
      const i = pids.indexOf(front);
      return i < 0 ? pids[0] : pids[(i + step + pids.length) % pids.length];
    },
    // a press the wait swallowed: the buttons blink once (class .wait in theme.css)
    flash(buttons) {
      buttons.forEach(b => { b.classList.remove('wait'); void b.offsetWidth; b.classList.add('wait'); clearTimeout(b.waitTimer); b.waitTimer = setTimeout(() => b.classList.remove('wait'), 450); });
    },
  };
  if (window.KaidoApp) window.KaidoApp.ask = ask;
  window.KaidoAskKeys = ask;
})();
