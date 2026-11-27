/* Building blocks shared by the app screens: figure, key, icon, stage (a figure with glow), limBar and the text helpers.
   Canvases are returned as elements; key and stage redraw on every KaidoApp.onTick while they are on screen.
   To show a changed session in a stage you already placed, call stage.set(session). */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const FIG = window.KaidoFigures;

  /* ---- wardrobe: every window with these parts follows the settings, before its own screen draws ---- */
  K.onSettings(s => window.KaidoRender.setWardrobe(s && s.wardrobe));
  const traits = (project, look) => window.KaidoRender.traits(project, look);
  // the figure of a session: a pinned look wins, else its look key decides, else (no key) neutral. accessory is undefined for "none"
  const look = s => { const t = traits(s.project || s.name || '', s.look); return { agent: s.agent, accessory: t.accessory === 'none' ? undefined : t.accessory, color: t.color }; };

  // The figures are drawn in 3-px blocks. For a smaller figure draw it at full size on a grid-aligned
  // scratch canvas and copy it at 2/3 without smoothing: every block becomes exactly 2 px.
  const OFF = document.createElement('canvas'); OFF.width = 114; OFF.height = 66;
  const offCtx = OFF.getContext('2d');
  function drawFig(ctx, agent, cx, foot, k, o) {
    const f = FIG[agent === 'codex' ? 'codex' : 'clawd'];
    if (k === 1) return f.draw(ctx, cx, foot, o);
    offCtx.clearRect(0, 0, 114, 66); f.draw(offCtx, 57, 57, o); // 57: figure origin lands on the 3-px grid
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(OFF, Math.round(cx - 57 * k), Math.round(foot - 57 * k), 114 * k, 66 * k);
  }

  /* ---- live canvases: redrawn on every tick while visible; dropped once they left the page ---- */
  let tick = 0;
  const live = new Set();
  K.onTick(t => {
    tick = t;
    for (const cv of live) {
      if (cv.isConnected) { if (cv.getClientRects().length) cv.draw(); }
      else if (cv.born !== tick) live.delete(cv); // not yet placed in the tick it was made: allowed; later: gone
    }
  });
  function canvas(w, h, draw, animate) {
    const cv = document.createElement('canvas'); cv.width = w; cv.height = h;
    const ctx = cv.getContext('2d');
    cv.draw = () => draw(ctx, cv); // the caller draws the first frame once it is set up
    if (animate) { cv.born = tick; live.add(cv); }
    return cv;
  }

  // a figure on its own, standing still (busy frame 4: no keyboard, no zz). The 4th argument is the figure scale
  // like figCv in the mockup: 1 for the accessory grid (64×54), 2/3 for the project list (48×40).
  function figure(agent, accessory, color, sc = 2 / 3) {
    const w = sc === 1 ? 64 : 48, h = sc === 1 ? 54 : 40;
    const cv = canvas(w, h, ctx => {
      ctx.clearRect(0, 0, w, h);
      drawFig(ctx, agent, w / 2, h - 2, sc, { state: 'busy', frame: 4, accessory: accessory === 'none' ? undefined : accessory, color });
    }, false);
    cv.draw(); cv.setAttribute('aria-hidden', 'true');
    return cv;
  }
  // one deck key exactly as the deck draws it; slotFn is called on every tick, so it can follow the latest data
  const key = slotFn => {
    const cv = canvas(85, 85, ctx => window.KaidoRender.drawSlot(ctx, slotFn(), tick), true);
    cv.draw(); cv.setAttribute('aria-hidden', 'true');
    return cv;
  };


  // line icons from the mockup, as markup: `${icon('check')}` gives <svg class="i">; 'logo' is the Ronde K
  const ICONS = {
    logo: '<g stroke-width="36"><path d="M42 26v108"/><path d="M138 26 92 80l46 54"/></g>',
    plus: '<path d="M8 3v10M3 8h10"/>', moon: '<path d="M13.2 9.6A5.6 5.6 0 0 1 6.4 2.8a5.6 5.6 0 1 0 6.8 6.8z"/>',
    deck: '<rect x="1.8" y="3.5" width="12.4" height="9" rx="2"/><path d="M5 6.5h.01M8 6.5h.01M11 6.5h.01M5 9.5h.01M8 9.5h.01M11 9.5h.01"/>',
    left: '<path d="M10 3 5 8l5 5"/>', right: '<path d="m6 3 5 5-5 5"/>', x: '<path d="m3 3 10 10M13 3 3 13"/>', check: '<path d="m3 8.5 3.2 3L13 4.5"/>',
    win: '<rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2"/><path d="M1.8 5.8h12.4"/>',
    folder: '<path d="M1.8 4.6c0-.9.7-1.6 1.6-1.6h2.8l1.6 1.8h4.8c.9 0 1.6.7 1.6 1.6v5.2c0 .9-.7 1.6-1.6 1.6H3.4c-.9 0-1.6-.7-1.6-1.6z"/>',
    copy: '<rect x="5.2" y="5.2" width="8.6" height="8.6" rx="1.8"/><path d="M10.8 5.2V3.8c0-.9-.7-1.6-1.6-1.6H3.8c-.9 0-1.6.7-1.6 1.6v5.4c0 .9.7 1.6 1.6 1.6h1.4"/>',
    code: '<path d="m5.5 4.5-3.5 3.5 3.5 3.5M10.5 4.5l3.5 3.5-3.5 3.5"/>', search: '<circle cx="7" cy="7" r="4.4"/><path d="m10.3 10.3 3.4 3.4"/>',
    gear: '<path d="M6.9 1.8h2.2l.4 1.7 1.2.7 1.6-.6 1.1 1.9-1.3 1.2v1.4l1.3 1.2-1.1 1.9-1.6-.6-1.2.7-.4 1.7H6.9l-.4-1.7-1.2-.7-1.6.6-1.1-1.9 1.3-1.2V7.1L2.6 5.9l1.1-1.9 1.6.6 1.2-.7z"/><circle cx="8" cy="8" r="2"/>',
    bubble: '<path d="M2.5 4.4c0-1 .8-1.8 1.8-1.8h7.4c1 0 1.8.8 1.8 1.8v4.4c0 1-.8 1.8-1.8 1.8H7.2l-3 2.5v-2.5c-1 0-1.7-.8-1.7-1.8z"/>',
    gauge: '<path d="M2.2 11.8a5.8 5.8 0 1 1 11.6 0"/><path d="m8 11.6 2.8-3.6"/>',
    hanger: '<path d="M6.6 4.6a1.4 1.4 0 1 1 1.4 1.4v1.3"/><path d="M8 7.3 2.2 11c-.5.3-.3 1.1.3 1.1h11c.6 0 .8-.8.3-1.1z"/>',
    kid: '<path d="M3.8 13.2V7.6a4.2 4.2 0 0 1 8.4 0v5.6l-1.4-1-1.4 1-1.4-1-1.4 1-1.4-1z"/><path d="M6.4 7.4v.8M9.6 7.4v.8"/>',
    info: '<circle cx="8" cy="8" r="6"/><path d="M8 7.3v3.7M8 5h.01"/>',
    hook: '<path d="M6.8 9.2a2.6 2.6 0 0 0 3.7 0l2-2a2.6 2.6 0 0 0-3.7-3.7l-.6.6"/><path d="M9.2 6.8a2.6 2.6 0 0 0-3.7 0l-2 2a2.6 2.6 0 0 0 3.7 3.7l.6-.6"/>',
    key: '<circle cx="5.4" cy="10.6" r="2.8"/><path d="m7.4 8.6 5.4-5.4M11 5l1.6 1.6M9.6 6.4l1.2 1.2"/>',
    list: '<path d="m2.4 4.2 1 1 1.8-2M2.4 9.2l1 1 1.8-2M7.6 4.6h6M7.6 9.6h6M7.6 13h4"/>',
    branch: '<circle cx="4.5" cy="3.5" r="1.6"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.5" cy="5.5" r="1.6"/><path d="M4.5 5.1v5.8M11.5 7.1c0 2.6-7 1.6-7 3.8"/>',
  };
  const icon = name => `<svg class="i" viewBox="${name === 'logo' ? '0 0 160 160' : '0 0 16 16'}" aria-hidden="true">${ICONS[name] || ''}</svg>`;

  /* ---- text and HTML ---- */
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const clock = ms => new Date(ms).toTimeString().slice(0, 5); // local 24-hour "HH:MM", like render.js
  const date = ms => new Date(ms).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' }); // "Thu 12 Nov"
  function duration(ms) {
    const m = Math.floor(Math.max(0, ms) / 60000);
    if (m < 1) return '<1 min';
    if (m < 60) return `${m} min`;
    return m % 60 ? `${Math.floor(m / 60)} h ${m % 60} min` : `${m / 60} h`;
  }
  function stateText(s, now) {
    const ms = Math.max(0, now - s.since_ms);
    if (s.state === 'waiting') {
      // "6 min" like busy, not "6:00", which reads as a time of day (review M2); seconds only in the first minute
      return 'waiting ' + (ms < 60000 ? `${Math.floor(ms / 1000)} s` : duration(ms));
    }
    if (s.state === 'busy') return 'busy ' + duration(ms);
    return s.state === 'done' ? 'done' : 'idle';
  }
  let lastNow = 0;
  K.onState(st => { lastNow = st.now_ms; });


  /* ---- theme tokens for canvas code: read once per theme, dropped when the theme changes ---- */
  const toks = new Map();
  const tok = name => { if (!toks.has(name)) toks.set(name, getComputedStyle(document.documentElement).getPropertyValue('--' + name).trim()); return toks.get(name); };
  const bust = () => toks.clear();
  new MutationObserver(bust).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', bust);
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  /* ---- names, times ---- */
  const nameParts = s => { const [p, ...rest] = String(s.name || s.project || '').split(' · '); return [p, rest.join(' · ')]; };
  const nameHtml = s => { const [p, sub] = nameParts(s); return `<b>${esc(p)}</b>` + (sub ? ` <em>${esc(sub)}</em>` : ''); };
  const ago = ms => duration(ms); // "6 min", "1 h 50 min", "<1 min"

  /* ---- limit bar: one of the three limits, the mockup's .lim ---- */
  const LIMS = { claude_five: ['Claude 5 hours', 'lim-c5'], claude_week: ['Claude week', 'lim-cw'], codex_week: ['Codex week', 'lim-xw'] };
  function limBar(key) {
    const [name, tint] = LIMS[key], el = document.createElement('div');
    el.className = 'lim';
    el.innerHTML = `<div class="t"><span>${name}</span><b></b></div><div class="bar"><b></b><i></i></div><div class="rs"></div>`;
    const pct = el.querySelector('.t b'), fill = el.querySelector('.bar b'), mark = el.querySelector('.bar i'), rs = el.querySelector('.rs');
    // limit: { percent, resets_ms } or null; warnAt: percent where it turns red (null leaves the mark out)
    el.set = (limit, warnAt = 80, now = lastNow) => {
      const has = limit && Number.isFinite(Number(limit.percent)), p = has ? Math.max(0, Math.min(100, Number(limit.percent))) : 0;
      const hot = has && warnAt != null && p >= warnAt;
      el.classList.toggle('hot', hot);
      pct.textContent = has ? Math.round(p) + '%' : '—';
      fill.style.width = p + '%'; fill.style.background = hot ? 'var(--hot)' : `var(--${tint})`;
      mark.style.display = warnAt == null ? 'none' : ''; mark.style.left = warnAt + '%';
      const r = has && limit.resets_ms;
      rs.textContent = !has ? 'No reading yet' : !r ? '—' : new Date(r).toDateString() === new Date(now).toDateString() ? `Resets ${clock(r)}, in ${ago(r - now)}` : `Resets ${date(r)}, ${clock(r)}`;
    };
    el.set(null, null);
    return el;
  }

  /* ---- stage: a figure with glow on its own canvas, as in main-d1-wachtrij/stage.js (drawn with KaidoPetsDraw) ----
     kind: big and bigc (the question card), q and qc (the queue), nap and fq (calm middle), av and avc (a row).
     opts.calm: a waiting figure without "!" and hop (under a question bubble). state 'none' or no state: standing, no glow, no "!"/zz/dots. w, h, s = px per block,
     cx = middle, foot = floor line, all in css px at scale 1; at other device pixel ratios the block grows to whole device pixels. */
  const SIZES = { big: { w: 196, h: 150, s: 6, cx: 96, foot: 140 }, bigc: { w: 150, h: 124, s: 5, cx: 72, foot: 116 },
    q: { w: 64, h: 68, s: 3, cx: 30, foot: 62 }, qc: { w: 52, h: 52, s: 2, cx: 22, foot: 49 },
    nap: { w: 250, h: 112, s: 6, cx: 108, foot: 104 }, fq: { w: 116, h: 96, s: 4, cx: 58, foot: 92 }, av: { w: 84, h: 46, s: 3, cx: 42, foot: 42 }, avc: { w: 56, h: 34, s: 2, cx: 28, foot: 30 } };
  const JUMP = [0, 3, 8, 11, 8, 3, 0, 0, 0, 0, 0, 0, 0, 0]; // a hop, then a rest (in deck pixels at s = 4)
  const BANG = ['.o.', '.o.', '.o.', '...', '.o.'];
  const GLOWKEY = { waiting: 'wait', busy: 'busy', done: 'done' };
  function paintStage(ctx, s, z, kind, d, t, calm) {
    const D = window.KaidoPetsDraw, f = look(s), none = !s.state || s.state === 'none', st = GLOWKEY[s.state] ? s.state : 'done', key = GLOWKEY[st];
    const sc = z.s * d, cx = Math.round(z.cx * d), foot = Math.round(z.foot * d), pid = s.pid || 0;
    const frame = still ? 0 : t + pid, out = tok('fig-outline'), zzc = [tok('zz-1'), tok('zz-2')];
    const col = tok('glow-' + key), a = +tok('glow-' + key + '-a') || 1, small = kind === 'q' || kind === 'qc', row = kind === 'av' || kind === 'avc';
    ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
    if (none) { // neutral: standing (busy, frame 4), no glow, no marks
      D.figure(ctx, f, 'busy', 4, { cx, foot, s: sc, nz: true, out });
    } else if (row) { // the rows: glow per state, no zz; busy shifts left and types three dots
      const x = cx - (st === 'busy' ? 2 * sc : 0);
      if (GLOWKEY[s.state]) D.glow(ctx, x, foot, Math.min(14 * sc, x), col, a);
      const r = D.figure(ctx, f, st, frame, { cx: x, foot, s: sc, nz: true, out });
      if (s.state === 'busy') { const lit = still ? 3 : frame % 4; for (let i = 0; i < 3; i++) { ctx.fillStyle = i < lit ? tok('busy-dot-on') : tok('busy-dot-off'); ctx.fillRect(r.right + sc + i * 2 * sc, r.top + sc, sc, sc); } }
    } else if (st === 'waiting') { // glow, a hop and a "!" over the head
      D.glow(ctx, cx, foot, Math.min(13 * sc, cx), col, a * (small ? .8 : 1));
      const hop = still || calm ? 0 : JUMP[(t * 2 + pid * 5) % JUMP.length] * sc / 4;
      const r = D.figure(ctx, f, st, frame, { cx, foot: Math.round(foot - hop), s: sc, out });
      const k = small ? 3 * d : Math.max(2, Math.round(sc * .75));
      if (!calm) D.sprite(ctx, BANG, Math.round(r.cx - 1.5 * k), Math.round(r.head - (small ? 6 : 7) * k), k, { o: tok('wait') }, out);
    } else { // busy and done in the big kinds: glow; the sleepers get their zz
      if (GLOWKEY[s.state]) D.glow(ctx, cx, foot, Math.min(13 * sc, cx), col, a);
      D.figure(ctx, f, st === 'busy' ? 'busy' : 'done', frame, { cx, foot, s: sc, out, zzc });
    }
  }
  function stage(session, kind = 'av', opts = {}) {
    const z = SIZES[kind];
    let dpr = 0, d = 1;
    const cv = canvas(z.w, z.h, (ctx, c) => {
      const now = window.devicePixelRatio || 1;
      if (now !== dpr) { // whole device pixels per block keep the figure sharp at 125% and 150%
        dpr = now; d = Math.max(1, Math.round(z.s * dpr)) / z.s;
        c.width = Math.round(z.w * d); c.height = Math.round(z.h * d);
        c.style.width = c.width / dpr + 'px'; c.style.height = c.height / dpr + 'px';
      }
      paintStage(ctx, c.session, z, kind, d, tick, opts.calm);
    }, true);
    cv.session = session; cv.set = s => { cv.session = s; cv.draw(); };
    cv.draw(); cv.setAttribute('aria-hidden', 'true');
    return cv;
  }

  K.parts = { figure, key, icon, stateText, clock, duration, date, esc, traits, look, tok, stage, limBar, nameParts, nameHtml, ago };
})();
