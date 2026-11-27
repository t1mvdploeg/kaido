/* Limit warning on the side display (variant B, Tim's choice): when a limit enters state.warn the whole
   side display shows it for a minute (sign, limit and percentage, reset time); after that only the top square
   keeps the limit and the bottom two go back to the widget or the screensaver. The border flashes in that first
   minute only when the limit is new (one already over at Kaido's start does not flash) and not while the screensaver runs
   (it already changes up to 6 keys per frame). */
(() => {
  const FLASH_TICKS = 180; // one minute at 3 frames per second
  const NAMES = { claude_five: ['Claude', '5 hours', 'Claude 5h'], claude_week: ['Claude', 'week', 'Claude wk'], codex_week: ['Codex', 'week', 'Codex wk'] };
  const BUBBLE = ['1111111', '1110111', '1110111', '1110111', '1111111', '1110111', '1111111', '0110000', '0100000']; // ICON.waiting in render.js
  const ORANGE = '#ffb04a', HOT = '#ffc85a', EDGE = '#ffb02e', GREY = '#8b9099', LIGHT = '#c9ccd2';

  function pick(state) {
    const over = ((state && state.warn) || [])
      .map(key => ({ key, l: NAMES[key] && state.limits && state.limits[key] }))
      .filter(o => o.l && o.l.percent != null)
      .sort((a, b) => b.l.percent - a.l.percent);
    if (!over.length) return null;
    const { key, l } = over[0];
    return { key, who: NAMES[key][0], what: NAMES[key][1], percent: Math.round(l.percent), resets_ms: l.resets_ms == null ? null : l.resets_ms, more: over.length - 1 };
  }

  // which warn keys are known; since: the tick the newest one came in; loud: it came in after the first state
  let known = null, since = 0, loud = false;
  function track(state, tick) {
    const warn = state.warn || [];
    if (!known) { since = tick; loud = false; }
    else if (warn.some(k => !known.has(k))) { since = tick; loud = true; }
    else if (tick < since) since = tick; // the tick started again
    known = new Set(warn);
  }

  // the percentage as big as fits in 74 px (the visible part is 78 wide): the number, then a smaller %
  function percent(ctx, k, n, y, px, col) {
    const s = String(n);
    while (px > 20 && k.width(ctx, s, px) + 2 + k.width(ctx, '%', Math.round(px * .45)) > 74) px--;
    const w1 = k.width(ctx, s, px), w2 = k.width(ctx, '%', Math.round(px * .45)), x0 = Math.round(42.5 - (w1 + 2 + w2) / 2);
    k.text(ctx, s, x0, y, col, px, 700, 'left');
    k.text(ctx, '%', x0 + w1 + 2, y, col, Math.round(px * .45), 700, 'left');
  }

  function whole(ctx, k, part, w, now) {
    if (part === 0) { // the sign: a big bubble with "!" on the orange sun
      k.sky(ctx, k.softSun('waiting', 0, 42.5, 54, 38));
      k.mask(ctx, BUBBLE, 28, 14, '#fff4e2', 4);
      k.text(ctx, 'LIMIT', 42.5, 74, HOT, 16, 700);
      if (w.more) k.text(ctx, `+${w.more} more`, 79, 12, LIGHT, 10, 600, 'right', true);
    } else if (part === 1) { // which limit and the percentage, the biggest thing on the side display
      k.sky(ctx, null);
      k.text(ctx, w.who, 6, 15, '#e9e7e2', 13, 700, 'left');
      k.text(ctx, w.what, 79, 15, GREY, 12, 600, 'right');
      percent(ctx, k, w.percent, 68, 46, ORANGE);
    } else { // when it resets
      k.sky(ctx, null);
      if (w.resets_ms == null) { k.text(ctx, 'reset time', 42.5, 40, GREY, 12, 600); k.text(ctx, 'unknown', 42.5, 56, GREY, 12, 600); return; }
      k.text(ctx, 'resets', 42.5, 18, GREY, 12, 600);
      const at = k.resetAt(w.resets_ms, now);
      let px = 28; while (px > 16 && k.width(ctx, at, px) > 74) px--; // "Mon 22:48"
      k.text(ctx, at, 42.5, 52, '#ffffff', px, 700);
      k.text(ctx, k.left(w.resets_ms, now), 42.5, 73, ORANGE, 14, 600);
    }
  }

  function compact(ctx, k, w, now) { // after the first minute: only the top square
    k.sky(ctx, null);
    k.mask(ctx, BUBBLE, 6, 5, ORANGE, 2);
    const more = w.more ? `+${w.more}` : '';
    let hp = 11; while (hp > 9 && k.width(ctx, NAMES[w.key][2], hp, 600) + k.width(ctx, more, hp, 600) + 3 > 55) hp--; // "Claude wk" and "+2" apart
    k.text(ctx, NAMES[w.key][2], 24, 17, GREY, hp, 600, 'left');
    if (more) k.text(ctx, more, 79, 17, LIGHT, hp, 600, 'right');
    // the bottom few rows can fall under the case (Tim saw the reset line only half), so the lowest text stays above y 78
    percent(ctx, k, w.percent, 56, 34, ORANGE);
    if (w.resets_ms == null) return;
    const at = k.resetAt(w.resets_ms, now), rest = k.left(w.resets_ms, now);
    let px = 11; while (px > 9 && k.width(ctx, at, px, 600) + k.width(ctx, rest, px, 600) > 68) px--;
    k.text(ctx, at, 7, 74, GREY, px, 600, 'left');
    k.text(ctx, rest, 78, 74, LIGHT, px, 600, 'right');
  }

  function draw(ctx, part, state, tick, flashing = true) {
    const k = window.KaidoStrip && window.KaidoStrip.kit;
    if (!k || !state) return false;
    track(state, tick);
    const w = pick(state);
    if (!w) return false;
    const first = tick - since < FLASH_TICKS;
    if (!first && part !== 0) return false; // the widget or the screensaver draws the bottom two
    if (first) whole(ctx, k, part, w, state.now_ms); else compact(ctx, k, w, state.now_ms);
    if (first && loud && flashing && part === 0 && tick % 2 === 0) k.border(ctx, 2, EDGE);
    return true;
  }

  window.KaidoWarning = { FLASH_TICKS, pick, draw };
})();
