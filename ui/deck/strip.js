/* The nine widgets for the side display: three 85×85 squares above each other, with seams between them.
   Ported from the approved mockup: same pixels and colours, English text, real data.
   Each widget draws one square (part 0 top, 1 middle, 2 bottom). Pictures that run on across the seams
   work in "world" coordinates: square r starts at r × (85 + seam). */
(() => {
  const S = 85;
  let seam = 68; // measured on the deck (11 nov)
  const WY = r => r * (S + seam); // top of square r in the world
  const HIGH = () => 3 * S + 2 * seam; // height of the whole side display
  const PACE = 1; // widgets draw frame floor(tick / PACE); 2 halves what they cost the deck
  const hex = h => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
  const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
  const css = c => typeof c === 'string' ? c : `rgb(${c[0]},${c[1]},${c[2]})`;
  // pure black, like the seams, so you cannot see where a square ends (the keys use #0a0a0d)
  const BG = hex('#000000'), OUT = hex('#000000');
  const FONT = "'Bahnschrift SemiCondensed', Bahnschrift, 'Segoe UI', sans-serif";
  const ST = {
    waiting: { glow: hex('#ff7f1f'), hot: hex('#ffc85a'), text: '#ffb04a' },
    busy: { glow: hex('#4f86ff'), hot: hex('#9cc2ff'), text: '#93b2ff' },
    done: { glow: hex('#3fae7a'), hot: hex('#6fd3a0'), text: '#73a88b' },
    doneBright: { glow: hex('#3fae7a'), hot: hex('#6fd3a0'), text: '#73a88b' },
    neutral: { glow: hex('#8a8f9c'), hot: hex('#c9ccd2'), text: '#9aa0aa' },
  };
  const SUN = { waiting: 1, busy: .86, done: .56, doneBright: .72, neutral: .4 };
  const GREY = '#8b9099', DIM = '#23262e', DASH = '–';

  // ---- drawing kit, a copy of ui/render.js with a black sky, peakMul and a colour-map mask ----
  function sky(ctx, fn) {
    const im = ctx.createImageData(S, S), d = im.data;
    for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
      const c = (fn && fn(x, y)) || BG, i = (y * S + x) * 4;
      d[i] = c[0]; d[i + 1] = c[1]; d[i + 2] = c[2]; d[i + 3] = 255;
    }
    ctx.putImageData(im, 0, 0);
  }
  function softSun(st, f, cx = 42.5, cy = 48, R = 42, refl = true, peakMul = 1) {
    const p = ST[st]; let peak = SUN[st] * peakMul;
    if (st === 'waiting' && f) { peak *= .8; R -= 2; }
    const r0 = .76;
    return (x, y) => {
      const px = x + .5, dx = Math.abs(px - cx);
      if (y < cy) {
        const d = Math.hypot(px - cx, y + .5 - cy) / R;
        if (d >= 1) return null;
        let v = d < r0 ? .6 + .12 * (d / r0) : .3 * Math.pow(1 - (d - r0) / (1 - r0), 2);
        const edge = Math.abs(d - r0) * R < 1;
        if (edge) v = 1;
        v = Math.round(v * peak * 12) / 12;
        const col = edge ? mix(p.glow, p.hot, .45) : d < r0 ? mix(p.glow, p.hot, Math.max(0, 1 - (cy - y) / (r0 * R)) * .55) : p.glow;
        return mix(BG, col, v);
      }
      const hw = Math.min(40, R + 4);
      if (y === cy && dx < hw) return mix(BG, p.glow, peak * .7 * Math.pow(1 - dx / hw, .8));
      if (refl && (y === cy + 2 || y === cy + 4)) {
        const w = R * r0 * (y === cy + 2 ? .75 : .42);
        if (dx < w) return mix(BG, p.glow, peak * (y === cy + 2 ? .36 : .22));
      }
      return null;
    };
  }
  // a sinking sun: sink 0 = fully up, sink R = down. Only visible above the horizon.
  function sinkSun(st, f, H, R, sink) {
    const inner = softSun(st, f, 42.5, H + sink, R, false), p = ST[st], vis = Math.max(0, 1 - sink / R), pk = SUN[st];
    return (x, y) => {
      if (y < H) return inner(x, y);
      const dx = Math.abs(x + .5 - 42.5);
      if (y === H && dx < 38) return mix(BG, p.glow, pk * (.3 + .4 * vis) * Math.pow(1 - dx / 38, .8));
      if (y === H + 2 || y === H + 4) {
        const w = R * .76 * (y === H + 2 ? .75 : .42) * (.4 + .6 * vis);
        if (dx < w) return mix(BG, p.glow, pk * (y === H + 2 ? .3 : .18));
      }
      return null;
    };
  }
  const any = (...fns) => (x, y) => { for (const f of fns) { const c = f(x, y); if (c) return c; } return null; };
  function mask(ctx, rows, x, y, col, sc = 1, outline = true) {
    const on = (r, c) => rows[r] && rows[r][c] !== undefined && rows[r][c] !== '.' && rows[r][c] !== '0';
    if (outline) {
      ctx.fillStyle = css(OUT);
      for (let r = -1; r <= rows.length; r++) for (let c = -1; c <= rows[0].length; c++)
        if (!on(r, c) && (on(r - 1, c) || on(r + 1, c) || on(r, c - 1) || on(r, c + 1))) ctx.fillRect(x + c * sc, y + r * sc, sc, sc);
    }
    rows.forEach((row, r) => [...row].forEach((ch, c) => {
      if (!on(r, c)) return;
      ctx.fillStyle = css(typeof col === 'object' && !Array.isArray(col) ? col[ch] : col);
      ctx.fillRect(x + c * sc, y + r * sc, sc, sc);
    }));
  }
  function text(ctx, s, x, y, col, px, weight = 700, align = 'center', halo = false) {
    ctx.font = `${weight} ${px}px ${FONT}`; ctx.textAlign = align; ctx.textBaseline = 'alphabetic';
    if (halo) { ctx.lineWidth = 4; ctx.lineJoin = 'round'; ctx.strokeStyle = css(OUT); ctx.strokeText(s, x, y); }
    ctx.fillStyle = css(col); ctx.fillText(s, x, y);
  }
  const width = (ctx, s, px, weight = 700) => { ctx.font = `${weight} ${px}px ${FONT}`; return ctx.measureText(s).width; };
  const VIS = [4, 81]; // the columns you see on the deck, after the 3 px shift in main.js
  function border(ctx, w, col) { // inside the visible columns, else the case hides the left edge
    const [a, b] = VIS, n = b - a + 1;
    ctx.fillStyle = col; ctx.fillRect(a, 0, n, w); ctx.fillRect(a, S - w, n, w); ctx.fillRect(a, 0, w, S); ctx.fillRect(b - w + 1, 0, w, S);
  }
  const rnd = i => { let h = Math.imul(i + 1, 2654435761) >>> 0; h ^= h >>> 15; h = Math.imul(h, 2246822519) >>> 0; return (h >>> 8) / 16777216; };

  // a figure at 2/3: 3-px blocks become 2 px. On a 90 canvas (divisible by 3), so every block stays whole.
  const tmp = document.createElement('canvas'); tmp.width = tmp.height = 90; const tx = tmp.getContext('2d');
  const acc = a => a === 'none' ? undefined : a;
  function figSmall(ctx, tool, state, frame, accessory, color, x, foot) {
    tx.clearRect(0, 0, 90, 90);
    const cx = tool === 'clawd' ? 42 : 43.5; // puts the figure's grid on a multiple of 3
    window.KaidoFigures[tool].draw(tx, cx, 78, { state, frame, accessory: acc(accessory), color });
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(tmp, Math.round(x - cx * 2 / 3), foot - 52, 60, 60);
  }
  const fig = (ctx, tool, state, frame, accessory, color, cx, foot) =>
    window.KaidoFigures[tool].draw(ctx, cx, foot, { state, frame, accessory: acc(accessory), color });
  const toolOf = agent => agent === 'claude' ? 'clawd' : 'codex';
  const traits = (project, look) => window.KaidoRender.traits(project || '', look);

  // ---- time, local and from now_ms only ----
  const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const two = n => String(n).padStart(2, '0');
  const hm = d => `${d.getHours()}:${two(d.getMinutes())}`;
  const resetAtMs = (ms, now) => { const d = new Date(ms); return d.toDateString() === new Date(now).toDateString() ? hm(d) : `${DAYS[d.getDay()]} ${hm(d)}`; };
  const leftMs = (ms, now) => { const m = Math.max(0, Math.round((ms - now) / 60000)); return m >= 1440 ? `in ${Math.floor(m / 1440)}d` : `in ${Math.floor(m / 60)}h${two(m % 60)}`; };
  const resetAt = (L, now) => (L.percent == null || L.resets_ms == null ? '' : resetAtMs(L.resets_ms, now));
  const left = (L, now) => (L.percent == null || L.resets_ms == null ? '' : leftMs(L.resets_ms, now));
  const dayLine = now => { const d = new Date(now); return `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`; };
  const clockText = now => { const d = new Date(now); return `${two(d.getHours())}:${two(d.getMinutes())}`; };
  const minutesOf = now => { const d = new Date(now); return d.getHours() * 60 + d.getMinutes(); };

  // ---- StripData from app:state and the settings ----
  const ORDER = ['waiting', 'busy', 'done'];
  const LIMITS = [
    ['claude_five', 'Claude', '5 hours', 'Claude 5h'],
    ['claude_week', 'Claude', 'week', 'Claude wk'],
    ['codex_week', 'Codex', 'week', 'Codex wk'],
  ];
  function data(state, settings) {
    if (!state) return null;
    const at = (settings && settings.limit_warning_percent) || 80;
    const limits = LIMITS.map(([key, who, what, short]) => {
      const l = (state.limits || {})[key], percent = l && l.percent != null ? l.percent : null;
      return { who, what, short, percent, resets_ms: l && l.resets_ms != null ? l.resets_ms : null, hot: percent != null && percent >= at };
    });
    const sessions = { waiting: [], busy: [], done: [] };
    for (const s of state.sessions || []) (sessions[s.state] || sessions.done).push({ agent: s.agent, project: s.project, look: s.look });
    const counts = { waiting: sessions.waiting.length, busy: sessions.busy.length, done: sessions.done.length };
    return { now_ms: state.now_ms, limits, counts, sessions };
  }

  // B1 and B2 flash for two frames when a counter changes. A gap in the frames (the widget was away) starts afresh.
  const seen = {};
  function flashAge(st, n, f) {
    const m = seen[st];
    if (!m || f < m.f || f > m.f + 1) { seen[st] = { n, at: -9, f }; return null; }
    if (n !== m.n) { m.n = n; m.at = f; }
    m.f = f;
    return f - m.at < 2 ? f - m.at : null;
  }
  function flash(ctx, age) {
    if (age == null) return;
    ctx.fillStyle = `rgba(255,255,255,${age ? .06 : .14})`; ctx.fillRect(0, 0, S, S);
  }
  const pct = L => L.percent == null ? DASH : `${L.percent}%`;
  const fill = L => Math.max(0, Math.min(100, L.percent || 0));
  function clock(ctx, D) {
    sky(ctx, null);
    text(ctx, clockText(D.now_ms), 42.5, 47, '#ffffff', 30);
    text(ctx, dayLine(D.now_ms), 42.5, 66, GREY, 12, 600);
  }

  // ---------------------------------------------------------------- widgets
  const DRAW = {};
  const WIDGETS = [];
  const add = (id, group, name, txt, draw) => { WIDGETS.push({ id, group, name, text: txt }); DRAW[id] = draw; };

  // ---- Limits ----
  add('a1', 'Limits', 'Sinking sun',
    'One limit per square. The sun sinks as you use more; when it is down, the limit is used up. It turns orange at your warning level.',
    (ctx, r, t, D) => {
      const L = D.limits[r], st = L.percent == null ? 'neutral' : L.hot ? 'waiting' : 'doneBright', H = 53, R = 38;
      sky(ctx, sinkSun(st, L.hot ? t % 2 : 0, H, R, Math.round(fill(L) / 100 * R * .9)));
      text(ctx, `${L.who} ${L.what}`, 42.5, 12, GREY, 11, 600);
      text(ctx, pct(L), 42.5, 73, '#ffffff', 19);
      const at = resetAt(L, D.now_ms);
      if (at) text(ctx, `resets ${at}`, 42.5, 84, GREY, 10, 600);
    });
  add('a2', 'Limits', 'Big number',
    'One limit per square, like a scoreboard: the number big, ten blocks, on the left when it resets and on the right how long until then.',
    (ctx, r, t, D) => {
      const L = D.limits[r], color = L.hot ? '#ffa03a' : '#55c48d', used = fill(L);
      sky(ctx, null);
      text(ctx, L.who, 6, 14, '#e9e7e2', 12, 700, 'left');
      text(ctx, L.what, 79, 14, GREY, 11, 600, 'right');
      if (L.percent == null) text(ctx, DASH, 42.5, 52, '#ffffff', 36);
      else {
        const n = String(L.percent), w1 = width(ctx, n, 36), w2 = width(ctx, '%', 15), x0 = Math.round(42.5 - (w1 + 2 + w2) / 2);
        text(ctx, n, x0, 52, '#ffffff', 36, 700, 'left');
        text(ctx, '%', x0 + w1 + 2, 52, GREY, 15, 700, 'left');
      }
      const full = Math.floor(used / 10), part = used / 10 - full;
      for (let i = 0; i < 10; i++) {
        let c = i < full ? color : DIM;
        if (i === full && part > 0) c = css(mix(hex(DIM), hex(color), part));
        if (L.hot && i === full - 1 && t % 2) c = '#ffd08a'; // the last block blinks when it gets tight
        ctx.fillStyle = c; ctx.fillRect(8 + i * 7, 58, 6, 5);
      }
      const at = resetAt(L, D.now_ms), rest = left(L, D.now_ms);
      let px = 11; while (px > 9 && width(ctx, at, px, 600) + width(ctx, rest, px, 600) > 68) px--; // "Wed 22:48" with "in 23h59"
      text(ctx, at, 7, 80, GREY, px, 600, 'left');
      text(ctx, rest, 78, 80, '#c9ccd2', px, 600, 'right');
    });
  function a3(ctx, D) { // all three limits in one square
    sky(ctx, null);
    D.limits.forEach((L, i) => {
      const y = 4 + i * 27, color = L.hot ? '#ffa03a' : '#55c48d';
      text(ctx, L.short, 6, y + 10, GREY, 11, 600, 'left');
      text(ctx, pct(L), 79, y + 11, '#ffffff', 14, 700, 'right');
      ctx.fillStyle = DIM; ctx.fillRect(6, y + 15, 40, 4);
      ctx.fillStyle = color; ctx.fillRect(6, y + 15, Math.round(40 * fill(L) / 100), 4);
      text(ctx, resetAt(L, D.now_ms), 79, y + 26, GREY, 10, 600, 'right'); // below the bar: "Mon 22:48" is wider than the gap beside it
    });
  }
  function b3(ctx, D) { // the three counters in one square, each with a small sun; no flicker, so A3 costs almost nothing
    const suns = ORDER.map((st, i) => {
      const n = D.counts[st];
      return softSun(n ? st : 'neutral', 0, 15.5, 6 + i * 27 + 17, 12, false, n ? 1.1 : .7);
    });
    sky(ctx, any(...suns));
    ORDER.forEach((st, i) => {
      const n = D.counts[st], y = 6 + i * 27 + 17;
      ctx.fillStyle = css(mix(BG, (n ? ST[st] : ST.neutral).glow, .6)); ctx.fillRect(3, y, 25, 1); // horizon
      const big = width(ctx, String(n), 20) + 4 + width(ctx, st, 12, 600) <= 50, a = big ? 20 : 16, b = big ? 12 : 10; // "16 waiting" is smaller
      text(ctx, String(n), 34, y, n ? '#ffffff' : '#5a5e66', a, 700, 'left');
      text(ctx, st, 34 + width(ctx, String(n), a) + (big ? 4 : 3), y, n ? ST[st].text : '#5a5e66', b, 600, 'left');
    });
  }
  add('a3', 'Limits', 'All in one',
    'All three limits in the top square, the three counters in the middle and a clock at the bottom.',
    (ctx, r, t, D) => { if (r === 0) a3(ctx, D); else if (r === 1) b3(ctx, D); else clock(ctx, D); });

  // ---- Counters ----
  add('b1', 'Counters', 'Three suns',
    'Top: who is waiting, middle: who is busy, bottom: who is done. The number sits on a sun in the colour of the keys; the orange sun flickers while someone waits.',
    (ctx, r, t, D) => {
      const st = ORDER[r], n = D.counts[st], live = n > 0;
      sky(ctx, softSun(live ? st : 'neutral', st === 'waiting' && live ? t % 2 : 0, 42.5, 52, 40));
      text(ctx, String(n), 42.5, 45, live ? '#ffffff' : '#6b6f78', 34, 700, 'center', true);
      text(ctx, st, 42.5, 75, live ? ST[st].text : '#5a5e66', 15);
      flash(ctx, flashAge(st, n, t));
    });
  add('b2', 'Counters', 'Three floors',
    'A house three floors high: the waiting jump at the top, the busy type in the middle, the done sleep at the bottom. The seams are the floors.',
    (ctx, r, t, D) => {
      const st = ORDER[r], n = D.counts[st], floor = 72;
      sky(ctx, softSun(n ? st : 'neutral', 0, 42.5, floor, 36, true, .8));
      const who = D.sessions[st].slice(0, 2), xs = who.length === 1 ? [42.5] : [22, 63];
      who.forEach((s, i) => { const tr = traits(s.project, s.look); figSmall(ctx, toolOf(s.agent), st, t + i * 3, tr.accessory, tr.color, xs[i], floor); });
      text(ctx, String(n), 6, 19, '#ffffff', 19, 700, 'left', true);
      text(ctx, st, 8 + width(ctx, String(n), 19), 19, n ? ST[st].text : '#5a5e66', 12, 600, 'left', true);
      if (n > 2) text(ctx, `+${n - 2}`, 79, 19, GREY, 12, 600, 'right', true);
      flash(ctx, flashAge(st, n, t));
    });

  // ---- Just for fun ----
  // C1: today's sun crosses the whole side display, up at 8:00 and down at 17:00; at night moon and stars.
  function starField(n, top, bottom) {
    return Array.from({ length: n }, (_, i) => ({ x: 3 + Math.floor(rnd(i * 3) * 79), y: top + Math.floor(rnd(i * 3 + 1) * (bottom - top)), big: i % 7 === 0, tw: i % 5 === 0, i }));
  }
  function drawStars(ctx, stars, r, t, alpha = 1) {
    for (const s of stars) {
      const y = s.y - WY(r); if (y < -2 || y > S + 1) continue;
      const on = !s.tw || (t + s.i * 3) % 9 < 7;
      ctx.fillStyle = css(mix(BG, hex(s.big ? '#e9e7e2' : '#7d828c'), (on ? 1 : .35) * alpha));
      ctx.fillRect(s.x, y, 1, 1);
      if (s.big && on) { ctx.fillStyle = css(mix(BG, hex('#7d828c'), alpha)); ctx.fillRect(s.x - 1, y, 1, 1); ctx.fillRect(s.x + 1, y, 1, 1); ctx.fillRect(s.x, y - 1, 1, 1); ctx.fillRect(s.x, y + 1, 1, 1); }
    }
  }
  function moon(ctx, cx, cy, R = 7) {
    for (let y = -R; y <= R; y++) for (let x = -R; x <= R; x++) {
      if (Math.hypot(x, y) > R + .3) continue;
      if (Math.hypot(x - R * .55, y + R * .3) < R * .82) continue; // the cut-out makes it a crescent
      ctx.fillStyle = Math.hypot(x, y) > R - 1 ? '#a9adb6' : '#dfe1e6'; ctx.fillRect(cx + x, cy + y, 1, 1);
    }
  }
  add('c1', 'Just for fun', "Today's sun",
    'A clock: the sun rises at the bottom, climbs across the three squares and sets in the evening. At night there are a moon and stars.',
    (ctx, r, t, D) => {
      const m = minutesOf(D.now_ms), Hw = WY(2) + 46, s = (m - 480) / 540; // up at 8:00, down at 17:00
      const sx = 8 + s * 69, sy = Hw - Math.sin(Math.PI * s) * (Hw - 28);
      const up = s > -.08 && s < 1.08, height = Hw - sy, sun = ST.waiting;
      const low = Math.max(0, 1 - height / 60);
      sky(ctx, (x, y) => {
        const yw = WY(r) + y, dx = Math.abs(x + .5 - sx);
        if (up && yw < Hw) {
          const d = Math.hypot(x + .5 - sx, yw + .5 - sy);
          if (d < 8) return mix(BG, mix(sun.hot, sun.glow, Math.min(1, d / 8) * .7), .92);
          if (d < 9) return mix(BG, sun.hot, .75);
          if (d < 17) return mix(BG, sun.glow, Math.round(.32 * Math.pow(1 - (d - 9) / 8, 2) * 12) / 12);
        }
        if (yw === Hw) return mix(BG, sun.glow, .15 + (up ? .6 * low * Math.max(0, 1 - dx / 34) : 0));
        if (up && low > 0 && (yw === Hw + 2 || yw === Hw + 4) && dx < (yw === Hw + 2 ? 10 : 6) * low) return mix(BG, sun.glow, .3 * low);
        return null;
      });
      const night = m < 7 * 60 + 40 || m > 17 * 60 + 20;
      if (night) {
        drawStars(ctx, starField(26, 3, WY(2) + 40), r, t);
        const ms = (((m - 17 * 60 - 30) + 1440) % 1440) / 840; // moon from 17:30 to 7:30
        if (ms <= 1) { const my = Hw - Math.sin(Math.PI * ms) * (Hw - 30) - WY(r); if (my > -10 && my < S + 10) moon(ctx, Math.round(10 + ms * 65), Math.round(my)); }
      }
      if (r === 2) {
        text(ctx, clockText(D.now_ms), 42.5, 69, '#ffffff', 22);
        text(ctx, dayLine(D.now_ms), 42.5, 82, GREY, 10, 600);
      }
    });

  // C2: a figure on a balloon floats up past the three windows
  const BALLOON = ['..#####..', '.#hh####.', '#hh######', '#h#######', '#########', '#########', '.#######.', '.#######.', '..#####..', '...#d#...', '....d....'];
  const sprite = document.createElement('canvas'); sprite.width = 60; sprite.height = 74; const sp = sprite.getContext('2d');
  // without sessions: the three rides from the mockup. Only Clawd: the strings are drawn on his hands.
  const RIDES = [['partyhat', '#2ec4b6'], ['crown', '#f2c230'], ['headphones', '#9b5ae8']];
  const BALLOONS = ['#e5534b', '#4f7fe8', '#f2c230'];
  function line(ctx, x0, y0, x1, y1) { // a pixel string
    const n = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0));
    for (let i = 0; i <= n; i++) ctx.fillRect(Math.round(x0 + (x1 - x0) * i / n), Math.round(y0 + (y1 - y0) * i / n), 1, 1);
  }
  const CLOUD = ['...####.....', '..######.##.', '.###########', '############'];
  add('c2', 'Just for fun', 'Balloon',
    'Clawd hangs from a balloon and floats slowly up past the three squares, as if past three windows. Each ride he wears the hat of one of your sessions.',
    (ctx, r, t, D) => {
      const travel = HIGH() + 90, len = Math.ceil(travel / 3) + 6, k = Math.floor(t / len), a = t % len;
      const open = [...D.sessions.waiting, ...D.sessions.busy, ...D.sessions.done];
      let accessory, color;
      if (open.length) ({ accessory, color } = traits(open[k % open.length].project, open[k % open.length].look));
      else [accessory, color] = RIDES[k % RIDES.length];
      let bal = BALLOONS[k % 3]; if (bal === color) bal = BALLOONS[(k + 1) % 3];
      sky(ctx, null);
      [[4, 20], [50, 58], [12, WY(1) + 30], [54, WY(2) + 12], [24, WY(2) + 64]].forEach(([x, y], i) => {
        const ly = y - WY(r); if (ly < -10 || ly > S) return;
        mask(ctx, i % 2 ? CLOUD.map(s => [...s].reverse().join('')) : CLOUD, x, ly, '#1f2229', 2, false);
      });
      // build the sprite: balloon on top, strings, the figure below (arms up from the waiting pose)
      sp.clearRect(0, 0, 60, 74);
      const frame = Math.floor(a / 2) % 2 ? 5 : 4, sway = 2 * Math.round(Math.sin(a / 5) * 3);
      figSmall(sp, 'clawd', 'waiting', frame, accessory, color, 30, 70);
      sp.fillStyle = '#9aa0aa';
      const hands = frame === 4 ? [[13, 50], [47, 50]] : [[15, 48], [45, 48]];
      hands.forEach(([hx, hy]) => line(sp, 30, 26, hx, hy));
      const b = hex(bal);
      mask(sp, BALLOON, 21, 4, { '#': bal, h: css(mix(b, [255, 255, 255], .45)), d: css(mix(b, [0, 0, 0], .35)) }, 2);
      const top = HIGH() + 8 - a * 3;
      ctx.drawImage(sprite, 12 + sway, top - WY(r));
    });

  // C3: Clawd sleeps at the bottom; his z's rise through the whole side display and become stars at the top
  const Z5 = ['11111', '00011', '00110', '01100', '11111'];
  add('c3', 'Just for fun', 'Sleep tower',
    "Clawd sleeps at the bottom. His z's rise, grow and turn into little stars near the moon at the top. When nobody is busy or waiting it says all done.",
    (ctx, r, t, D) => {
      const H = 60;
      sky(ctx, r === 2 ? softSun('done', 0, 42.5, H, 40) : null);
      if (r === 0) { moon(ctx, 22, 22, 8); drawStars(ctx, starField(8, 6, 70), 0, t, .7); }
      if (r === 1) drawStars(ctx, starField(4, WY(1) + 6, WY(1) + 80).map(s => ({ ...s, tw: false, big: false })), 1, t, .5);
      if (r === 2) {
        fig(ctx, 'clawd', 'done', t, 'beanie', '#4f7fe8', 42.5, H);
        if (!D.counts.waiting && !D.counts.busy) text(ctx, 'all done', 42.5, 80, ST.done.text, 11, 600);
      }
      const startY = WY(2) + 6, topY = 34;
      for (let k = Math.floor(t / 12) - 12; k <= Math.floor(t / 12); k++) {
        const age = t - k * 12; if (age < 0) continue;
        const yw = startY - age * 3;
        const x = Math.round(60 - age * .5 + Math.sin(age / 4 + k * 2) * 7);
        if (yw > topY) {
          const sc = age < 14 ? 2 : 3, ly = yw - WY(r);
          if (ly > -20 && ly < S + 2) mask(ctx, Z5, x, ly, age < 40 ? '#a7c4b3' : '#c8dccf', sc);
        } else {
          const st = (topY - yw) / 3; if (st > 14) continue; // a star for a while, then gone
          const ly = topY - WY(r) - Math.round(st * .5); if (ly < -3 || ly > S + 3) continue;
          const on = st % 2 < 1, c = on ? '#fff3c4' : '#c9b77a';
          ctx.fillStyle = c; ctx.fillRect(x + 4, ly, 1, 1);
          if (on) { ctx.fillRect(x + 2, ly, 5, 1); ctx.fillRect(x + 4, ly - 2, 1, 5); }
        }
      }
    });

  // C4: snow falls past the three windows; at the bottom Clawd and the Codex robot sit in the snow
  const FLAKES = Array.from({ length: 36 }, (_, i) => ({ x: Math.floor(rnd(i * 7) * 85), o: rnd(i * 7 + 1), v: 1 + i % 3, ph: i * 5 }));
  add('c4', 'Just for fun', 'Snow',
    'Snow falls past the three squares. At the bottom Clawd and the Codex robot sit in the snow with a hat and a scarf.',
    (ctx, r, t) => {
      const G = 72, Hh = HIGH();
      sky(ctx, null);
      if (r === 2) {
        figSmall(ctx, 'clawd', 'sit', Math.floor(t / 2), 'beanie', '#e5534b', 23, G - 1);
        figSmall(ctx, 'codex', 'sit', Math.floor(t / 2) + 1, 'scarf', '#f2c230', 63, G - 1);
        for (let x = 0; x < S; x++) {
          const top = G - Math.round(1 + 1.5 * (1 + Math.sin(x / 6)));
          ctx.fillStyle = '#d6d9df'; ctx.fillRect(x, top, 1, G + 3 - top);
          ctx.fillStyle = '#8f949d'; ctx.fillRect(x, G + 3, 1, 1);
        }
      }
      for (const f of FLAKES) {
        const yw = Math.floor((f.o * Hh + t * f.v) % (Hh + 4)) - 2, y = yw - WY(r);
        if (y < -2 || y > S) continue;
        if (r === 2 && y > G - 4) continue; // falls into the snow
        const x = (f.x + Math.round(Math.sin((t + f.ph) / 6) * 2) + S) % S;
        ctx.fillStyle = f.v === 3 ? '#f2f3f5' : f.v === 2 ? '#aeb2ba' : '#5f636c';
        ctx.fillRect(x, y, f.v === 3 ? 2 : 1, f.v === 3 ? 2 : 1);
      }
    });

  function draw(ctx, id, part, D, tick) {
    if (!D || !DRAW[id]) { sky(ctx, null); return; }
    DRAW[id](ctx, part, Math.floor(tick / PACE), D);
  }

  window.KaidoStrip = {
    WIDGETS, PACE, data, draw,
    setSeam(px) { seam = Number(px) || 68; },
    kit: { S, VIS, FONT, ST, hex, mix, sky, softSun, text, width, mask, border, resetAt: resetAtMs, left: leftMs },
  };
})();
