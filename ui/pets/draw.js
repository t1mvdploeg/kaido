/* The Sidekicks, the session figures on the taskbar: the chosen design (figure A, bubble E,
   pairs G, H and J in turn). Figure A is the deck figure itself, block for block, only bigger: scene.scale
   screen pixels per deck block (4, 6 or 8). Knows nothing of Tauri, the mouse or KaidoApp:
   draw(ctx, scene) clears, paints one frame in CSS pixels and returns the areas a click may land on. */
(() => {
  const FIG = window.KaidoFigures;
  const OUT = '#07070a', MAX = 8;
  const SCALES = [4, 6, 8], HEAD = 15, LANE = 27.5, SPAN = 23; // in deck blocks: highest point (hat plus jump, measured), lane width, Clawd to robot in a pair
  const KIND = { waiting: '#ff8a2a', done: '#4fc98a', limit: '#ff5a4a' };
  const GLOW = { busy: '#4f86ff', waiting: '#ff8a2a', done: '#3fae7a' };
  const FONT = "600 12px 'Bahnschrift SemiCondensed', Bahnschrift, 'Segoe UI', sans-serif";
  const ZZ = new Set(['167,196,179', '111,138,123', '93,122,106']); // the deck's own zz; ours is drawn apart
  const GLYPH = '143,240,255', SCREEN = '18,24,52', DARK = '7,7,10';
  const N4 = [[1, 0], [-1, 0], [0, 1], [0, -1]];
  const off = document.createElement('canvas'); off.width = 150; off.height = 105;
  const oc = off.getContext('2d', { willReadFrequently: true });
  const cache = new Map(), spans = new Map();

  const scaleOf = s => (SCALES.includes(s) ? s : 6);
  // the window: room for eight figures that stroll; a jumping figure with a hat, and above it room for the bubble (6 blocks)
  // or the hover card (80 px). Large: 1600 × 204, which pets_ready in pets.rs must allow.
  const size = scale => { const s = scaleOf(scale); return { width: 200 * s, height: Math.ceil(s * (HEAD + .5)) + 80 }; };

  // the deck figure read back block by block (3 px each), without its outline (ours is drawn finer) and without its zz
  function cells(agent, pose, frame, accessory, color) {
    const n = FIG[agent].frames[pose];
    frame = ((frame % n) + n) % n;
    const key = [agent, pose, frame, accessory, color].join();
    if (cache.has(key)) return cache.get(key);
    oc.clearRect(0, 0, 150, 105);
    const cx = agent === 'clawd' ? 60 : 61.5; // puts the deck grid on multiples of 3
    FIG[agent].draw(oc, cx, 90, { state: pose, frame, accessory, color });
    const d = oc.getImageData(0, 0, 150, 105).data, raw = new Map();
    for (let by = 0; by < 35; by++) for (let bx = 0; bx < 50; bx++) {
      const i = ((by * 3 + 1) * 150 + bx * 3 + 1) * 4;
      if (d[i + 3] < 200) continue;
      const k = `${d[i]},${d[i + 1]},${d[i + 2]}`;
      if (!ZZ.has(k)) raw.set(bx + ',' + by, k);
    }
    const cel = new Map();
    for (const [p, k] of raw) {
      const [bx, by] = p.split(',').map(Number);
      // dark cells inside the body stay; the outer outline goes
      if (k === DARK && !N4.every(([dx, dy]) => { const m = raw.get((bx + dx) + ',' + (by + dy)); return m && m !== DARK; })) continue;
      cel.set((bx - 20) + ',' + (by - 30), k.split(',').map(Number));
    }
    const res = { cel, mid: agent === 'clawd' ? 0 : .5 };
    cache.set(key, res);
    return res;
  }

  // left, right and top cell over every frame of a pose: the click area stays put while the figure jumps or walks
  function span(agent, pose, accessory, color) {
    const key = [agent, pose, accessory, color].join();
    if (!spans.has(key)) {
      let x0 = Infinity, x1 = -Infinity, y0 = Infinity;
      for (let f = 0; f < FIG[agent].frames[pose]; f++) for (const k of cells(agent, pose, f, accessory, color).cel.keys()) {
        const [x, y] = k.split(',').map(Number);
        x0 = Math.min(x0, x); x1 = Math.max(x1, x + 1); y0 = Math.min(y0, y);
      }
      spans.set(key, { x0, x1, y0 });
    }
    return spans.get(key);
  }

  // one figure, cx = middle, foot = under the feet, s = px per block. Returns this frame's top, left and right,
  // and box: the click area (the pose's width, this frame's height). flip = facing left.
  // nz: no zz; out: outline colour; zzc: [far, near] colours of the zz (the app windows pass theme colours, the Sidekicks keep these defaults)
  function figure(ctx, f, pose, frame, { cx, foot, s, flip = false, nz = false, out = OUT, zzc }) {
    const agent = f.agent === 'codex' ? 'codex' : 'clawd';
    const { cel: src, mid } = cells(agent, pose, frame, f.accessory, f.color);
    const cel = new Map();
    for (const [k, c] of src) { const [x, y] = k.split(',').map(Number); cel.set((flip ? 2 * mid - x - 1 : x) + ',' + y, c); }
    if (flip && agent === 'codex') { // mirrored, >_ would read _<: the letters stay readable, only the gaze turns
      const letters = [...src].filter(([, c]) => c.join() === GLYPH || c.join() === '79,180,208').map(([k, c]) => [...k.split(',').map(Number), c]);
      for (const [x, y] of letters) cel.set(-x + ',' + y, N4.some(([dx, dy]) => String(cel.get((-x + dx) + ',' + (y + dy))) === SCREEN) ? SCREEN.split(',').map(Number) : [74, 108, 247]);
      for (const [x, y, c] of letters) cel.set((x - (pose === 'walk' && y < -4 ? 2 : 0)) + ',' + y, c);
    }
    const ox = Math.round(cx - mid * s), o = s / 2;
    let top = Infinity, left = Infinity, right = -Infinity;
    ctx.fillStyle = out;
    for (const k of cel.keys()) {
      const [fx, fy] = k.split(',').map(Number), X = ox + fx * s, Y = foot + fy * s;
      if (!cel.has((fx - 1) + ',' + fy)) ctx.fillRect(X - o, Y - (o - 1), o, s + 2 * (o - 1));
      if (!cel.has((fx + 1) + ',' + fy)) ctx.fillRect(X + s, Y - (o - 1), o, s + 2 * (o - 1));
      if (!cel.has(fx + ',' + (fy - 1))) ctx.fillRect(X - (o - 1), Y - o, s + 2 * (o - 1), o);
      if (!cel.has(fx + ',' + (fy + 1))) ctx.fillRect(X - (o - 1), Y + s, s + 2 * (o - 1), o);
      top = Math.min(top, Y); left = Math.min(left, X); right = Math.max(right, X + s);
    }
    for (const [k, p] of cel) {
      const [fx, fy] = k.split(',').map(Number);
      ctx.fillStyle = `rgb(${p})`; ctx.fillRect(ox + fx * s, foot + fy * s, s, s);
    }
    const zk = s / 2;
    if (pose === 'done' && !nz) zz(ctx, flip ? left - 10 * zk : right + zk, top + 4 * zk, frame, zk, zzc);
    const sp = span(agent, pose, f.accessory, f.color), x0 = flip ? 2 * mid - sp.x1 : sp.x0, x1 = flip ? 2 * mid - sp.x0 : sp.x1;
    // as wide as the whole pose (no jumping sideways while it walks), as high as this frame: the top of the pose's
    // highest frame made the click area stick out above the figure (review fase 4)
    const box = { x: ox + x0 * s - o, y: top - o, w: (x1 - x0) * s + 2 * o, h: foot - top + o };
    return { top, left, right, box, cx: ox + (x0 + x1) / 2 * s, head: foot + sp.y0 * s - o }; // head: the pose's highest point, a steady anchor for the bubble
  }

  // small pixel pictures with a dark rim; k = screen px per cell
  function sprite(ctx, rows, x, y, k, pal, out = OUT) {
    const on = (r, c) => rows[r] && rows[r][c] && rows[r][c] !== '.';
    ctx.fillStyle = out;
    rows.forEach((row, r) => [...row].forEach((ch, c) => {
      if (ch === '.') return;
      const X = x + c * k, Y = y + r * k;
      if (!on(r, c - 1)) ctx.fillRect(X - 1, Y, 1, k);
      if (!on(r, c + 1)) ctx.fillRect(X + k, Y, 1, k);
      if (!on(r - 1, c)) ctx.fillRect(X, Y - 1, k, 1);
      if (!on(r + 1, c)) ctx.fillRect(X, Y + k, k, 1);
    }));
    rows.forEach((row, r) => [...row].forEach((ch, c) => { if (ch !== '.') { ctx.fillStyle = pal[ch]; ctx.fillRect(x + c * k, y + r * k, k, k); } }));
  }

  const Z = ['zzzz', '..z.', '.z..', 'zzzz'];
  function zz(ctx, x, y, frame, k, [far, near] = ['#5d7a6a', '#a7c4b3'], out) { // two little z's rising at a slant and fading
    for (const ph of [frame % 4, (frame + 2) % 4]) sprite(ctx, Z, x + ph * 2 * k, y - ph * 3 * k, k, { z: ph > 2 ? far : near }, out);
  }

  const MUG = ['cccc..', 'wwwww.', 'wwww.w', 'wwwww.', 'dddd..'];
  function mug(ctx, x, y, k, f) {
    sprite(ctx, f % 2 ? ['.s..', 's...'] : ['s...', '.s..'], x + k, y - 3 * k, k, { s: '#8b9099' });
    sprite(ctx, MUG, x, y, k, { c: '#6b3f22', w: '#f6f3ec', d: '#c9c4bb' });
  }

  function glow(ctx, x, y, r, col, a = 1) { // half a sun rising from the taskbar edge, in the colour of the state; a = strength (1 is the Sidekicks')
    const h = v => Math.min(255, Math.round(v * a * 255)).toString(16).padStart(2, '0');
    const g = ctx.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, col + h(.8)); g.addColorStop(.5, col + h(.314)); g.addColorStop(1, col + '00');
    ctx.save(); ctx.beginPath(); ctx.rect(x - r, y - r, 2 * r, r); ctx.clip(); ctx.fillStyle = g; ctx.fillRect(x - r, y - r, 2 * r, 2 * r); ctx.restore();
  }

  // ---------- the bubble (E): dark, a rim in the colour of the kind, a stepped tail ----------
  function block(ctx, x, y, w, h, rim, fill) { // 1-unit rim with clipped corners
    ctx.fillStyle = rim; ctx.fillRect(x + 1, y, w - 2, h); ctx.fillRect(x, y + 1, w, h - 2);
    ctx.fillStyle = fill; ctx.fillRect(x + 2, y + 1, w - 4, h - 2); ctx.fillRect(x + 1, y + 2, w - 2, h - 4);
  }
  function fit(ctx, s, max) { // cut the text with … until it fits in max units
    if (ctx.measureText(s).width <= max) return s;
    while (s && ctx.measureText(s + '…').width > max) s = s.slice(0, -1);
    return s + '…';
  }
  // laid out at the mockup's size and drawn r times bigger (r = scale / 4); the tail's tip lands on (tipX, tipY)
  function bubble(ctx, b, tipX, tipY, r, W) {
    const col = KIND[b.kind] || KIND.waiting, T = 5, h = 19, room = W / r;
    ctx.save();
    ctx.scale(r, r); ctx.font = FONT; ctx.textBaseline = 'alphabetic'; ctx.textAlign = 'left';
    const name = b.kind === 'limit' || !b.name ? '' : fit(ctx, b.name, 150) + ' ', nw = ctx.measureText(name).width;
    const text = fit(ctx, b.text || '', room - 2 - 14 - nw), w = Math.round(nw + ctx.measureText(text).width + 14);
    const tx0 = tipX / r, x = Math.round(Math.max(1, Math.min(room - w - 1, tx0 - 6))), y = Math.round(tipY / r) - T - h + 1;
    const tx = Math.round(Math.max(x + 3, Math.min(x + w - T - 4, tx0)));
    block(ctx, x, y, w, h, col, '#111216');
    ctx.fillStyle = col; for (let i = 0; i <= T; i++) ctx.fillRect(tx - 1, y + h - 1 + i, T - i + 2, 1);
    ctx.fillStyle = '#111216'; for (let i = 0; i < T; i++) ctx.fillRect(tx, y + h - 1 + i, T - i, 1);
    ctx.fillStyle = '#8b9099'; ctx.fillText(name, x + 7, y + 14);
    ctx.fillStyle = '#f2f0ec'; ctx.fillText(text, x + 7 + nw, y + 14);
    ctx.restore();
    return { pid: b.pid, x: x * r, y: y * r, w: w * r, h: (h + T) * r };
  }

  // ---------- Clawd and the robot of one project together: G, H and J in turn ----------
  // t counts at 6 a second (twice the tick), like the mockup's 8; x = Clawd's middle, the robot rests SPAN blocks right
  function together(ctx, c, r, t, x, foot, s) {
    const f = Math.floor(t / 2), k = s / 2, d = SPAN * s, out = {};
    const C = (pose, fr, cx, o = {}) => (out.c = figure(ctx, c, pose, fr, { cx: Math.round(cx), foot: foot - (o.up || 0), s, flip: !!o.flip }));
    const R = (pose, fr, cx, o = {}) => (out.r = figure(ctx, r, pose, fr, { cx: Math.round(cx), foot: foot - (o.up || 0), s, flip: o.flip ?? true }));
    const p = t % 56, v = 'GHJ'[Math.floor(t / 56) % 3];
    if (v === 'G') { // chatting: in turn a little bubble with dots; who talks, bobs along
      const who = Math.floor(t / 16) % 2, talk = f % 2 ? s : 0;
      const b = R('sit', f, x + d, { up: who === 1 ? talk : 0 }), a = C('sit', 2, x, { up: who === 0 ? talk : 0 });
      const n = Math.floor(t / 3) % 4;
      if (n) {
        const left = who === 1, bx = left ? b.left - 12 * k : a.right - 3 * k, by = Math.min(a.top, b.top) - 10 * k;
        block(ctx, bx, by, 15 * k, 8 * k, OUT, '#f3efe6');
        const sx = left ? bx + 10 * k : bx + 3 * k, q = (dx, dy, w, h) => ctx.fillRect(sx + dx * k, by + dy * k, w * k, h * k);
        ctx.fillStyle = OUT; q(-1, 8, 4, 1); q(left ? 2 : -1, 9, 1, 1);
        ctx.fillStyle = '#f3efe6'; q(0, 7, 2, 2); q(left ? 2 : -1, 8, 1, 1);
        ctx.fillStyle = '#1c1712'; for (let i = 0; i < n; i++) ctx.fillRect(bx + (3 + i * 4) * k, by + 3 * k, 2 * k, 2 * k);
      }
    } else if (v === 'H') { // high five: towards each other, hands together (the robot hops up), a jump of joy, apart again
      if (p < 12) { R('walk', f, x + (SPAN - p / 4) * s); C('walk', f, x + p * s / 4); }
      else if (p < 20) {
        R('wave', 0, x + (SPAN - 3) * s, { up: p < 18 ? 2 * s : 0 }); C('wave', 0, x + 3 * s);
        if (p >= 13 && p < 18) { // a spark where the hands meet
          const rr = (p - 12) * 2 * k, hx = x + 12 * s, hy = foot - 10 * s;
          ctx.fillStyle = p < 15 ? '#ffffff' : '#f5c542';
          for (const [dx, dy] of [[1, 0], [-1, 0], [0, -1], [.7, -.7], [-.7, -.7], [.7, .7], [-.7, .7]]) ctx.fillRect(Math.round(hx + dx * rr), Math.round(hy + dy * rr), 2 * k, 2 * k);
        }
      } else if (p < 26) { R('waiting', p - 20, x + (SPAN - 3) * s); C('waiting', p - 20, x + 3 * s); }
      else if (p < 38) { R('walk', f, x + (SPAN - 3 + (p - 26) / 4) * s, { flip: false }); C('walk', f, x + (3 - (p - 26) / 4) * s, { flip: true }); }
      else { R('sit', f, x + d); C('sit', 2, x); }
    } else { // Clawd throws the robot a mug of coffee; the robot waves happily and puts it down
      const from = [x + 9 * s + 2, foot - 2 * s - 5 * k], to = [x + d - 9 * s - 6 * k, foot - 3 * s - 5 * k];
      if (p < 10) { R('sit', f, x + d); C('sit', 2, x); mug(ctx, from[0], from[1], k, f); }
      else if (p < 18) {
        R('sit', 2, x + d); C('wave', f, x);
        const q = (p - 10) / 8, mx = from[0] + (to[0] - from[0]) * q, my = from[1] + (to[1] - from[1]) * q - Math.sin(Math.PI * q) * 7 * s;
        mug(ctx, Math.round(mx), Math.round(my), k, f);
      } else { R(p < 34 ? 'wave' : 'sit', f, x + d); C('sit', 2 + (f % 2), x); mug(ctx, to[0], to[1], k, f); }
    }
    return out;
  }

  // what a figure on its own does now: waiting jumps, done sleeps, busy strolls to and fro, sits and waves
  function act(f, tick, home, range) {
    if (f.state === 'waiting') return { pose: 'waiting', x: home };
    if (f.state === 'done') return { pose: 'done', x: home };
    if (f.state !== 'busy') return { pose: 'sit', x: home };
    const p = (tick + f.pid * 7) % 40;
    if (p < 12) return { pose: 'walk', x: home - range + 2 * range * p / 12 };
    if (p < 20) return { pose: 'sit', x: home + range };
    if (p < 32) return { pose: 'walk', flip: true, x: home + range - 2 * range * (p - 20) / 12 };
    if (p < 36) return { pose: 'wave', x: home - range };
    return { pose: 'sit', x: home - range };
  }

  function draw(ctx, scene) {
    const s = scaleOf(scene.scale), { width: sw, height: H } = size(s), W = scene.width || sw, foot = H, pad = 2 * s, tick = scene.tick || 0;
    ctx.clearRect(0, 0, W, H);
    const all = scene.figures || [], b = scene.bubble;
    // the oldest eight, but the one with the bubble always gets a place
    const bf = b && all.find(f => f.pid === b.pid);
    const keep = bf && all.indexOf(bf) >= MAX ? MAX - 1 : MAX;
    const shown = all.filter((f, i) => i < keep || f === bf);
    // a Clawd and a robot of the same project share a double lane, Clawd on the left
    const codex = f => f.agent === 'codex', units = [];
    for (const f of shown) {
      const mate = f.project && units.find(u => !u.r && u.c.project === f.project && codex(u.c) !== codex(f));
      if (mate) { mate.r = codex(f) ? f : mate.c; mate.c = codex(f) ? mate.c : f; } else units.push({ c: f });
    }
    const more = all.length - shown.length; // the rest wait behind a "+N" token that takes the last lane
    const lanes = units.reduce((n, u) => n + (u.r ? 2 : 1), 0) + (more > 0 ? 1 : 0);
    const lane = lanes ? Math.min(LANE * s, (W - 2 * pad) / lanes) : 0, range = Math.min(9 * s, lane * .45);
    const at = new Map(); // pid → { f, x, pose, flip, frame }
    let used = 0;
    for (const u of units) {
      const mid = pad + lane * (used + (u.r ? 1 : .5));
      used += u.r ? 2 : 1;
      if (!u.r) { const a = act(u.c, tick, mid, range); at.set(u.c.pid, { f: u.c, ...a, x: Math.round(Math.max(pad + 10 * s, Math.min(W - pad - 10 * s, a.x))) }); continue; }
      const cx = Math.round(mid - SPAN * s / 2);
      if (u.c.state === 'busy' && u.r.state === 'busy') { at.set(u.c.pid, { f: u.c, pair: u.r, x: cx }); continue; }
      for (const [f, home] of [[u.c, cx], [u.r, cx + SPAN * s]]) at.set(f.pid, { f, ...act(f, tick, home, Math.min(range, 2 * s)) });
    }
    // glows first, so no figure stands in another's light
    for (const a of at.values()) {
      if (a.pair) { glow(ctx, a.x, H, 13 * s, GLOW.busy); glow(ctx, a.x + SPAN * s, H, 13 * s, GLOW.busy); }
      else if (GLOW[a.f.state]) glow(ctx, a.x, H, 13 * s, GLOW[a.f.state]);
    }
    const hits = [], boxes = new Map();
    const hover = (f, box) => { if (scene.hover === f.pid) { ctx.fillStyle = 'rgba(242,240,236,.55)'; ctx.fillRect(box.x + s / 2, H - 2, box.w - s, 2); } };
    const bang = (fig, f) => { // a waiting figure without a bubble: a small "!" above its head
      if (f.state !== 'waiting' || (b && b.pid === f.pid)) return;
      const k = Math.max(3, Math.round(s * .75)), x = Math.round(fig.box.x + fig.box.w / 2 - 1.5 * k), y = Math.round(fig.head - 7 * k);
      sprite(ctx, ['.o.', '.o.', '.o.', '...', '.o.'], x, y, k, { o: KIND.waiting });
    };
    for (const a of at.values()) {
      let got;
      if (a.pair) {
        const t = 2 * tick + a.f.pid * 7, o = together(ctx, a.f, a.pair, t, a.x, foot, s);
        got = [[a.pair, o.r], [a.f, o.c]];
      } else got = [[a.f, figure(ctx, a.f, a.pose, a.pose === 'walk' ? tick : tick + a.f.pid, { cx: a.x, foot, s, flip: a.flip })]];
      for (const [f, fig] of got) { hover(f, fig.box); bang(fig, f); boxes.set(f.pid, fig); hits.push({ pid: f.pid, ...fig.box }); }
    }
    if (more > 0) { // "+N": a click opens the main window
      const w = Math.round(lane * .8), h = 7 * s, x = Math.round(pad + lane * (lanes - .5) - w / 2), y = H - h - 2;
      block(ctx, x, y, w, h, '#8b9099', '#111216');
      ctx.font = `600 ${Math.round(3.4 * s)}px 'Bahnschrift SemiCondensed', Bahnschrift, 'Segoe UI', sans-serif`; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.fillStyle = '#f2f0ec'; ctx.fillText('+' + more, x + w / 2, y + h / 2 + 1); ctx.textAlign = 'left'; ctx.textBaseline = 'alphabetic';
      hits.push({ pid: null, more, x, y, w, h });
    }
    if (b) {
      const fig = boxes.get(b.pid) || boxes.values().next().value;
      const tipX = fig ? Math.round(fig.box.x + fig.box.w / 2) + 2 : pad + 10 * s, tipY = (fig ? fig.head : H - HEAD * s) - 2;
      hits.push(bubble(ctx, b, tipX, tipY, s / 4, W));
    }
    return hits;
  }

  window.KaidoPetsDraw = { ...size(6), size, draw, figure, glow, sprite, zz };
})();
