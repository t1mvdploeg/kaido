/* Draws one 85×85 deck key per SlotView. Ported from the approved mockup:
   same pixels, English names and text. */
(() => {
  const S = 85, HORIZON = 48, DROP = 7; // key size, horizon, how far a session key is moved down
  const hex = h => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
  const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
  const css = c => typeof c === 'string' ? c : `rgb(${c[0]},${c[1]},${c[2]})`;
  const BG = hex('#0a0a0d'), OUT = hex('#07070a');
  const FONT = "'Bahnschrift SemiCondensed', Bahnschrift, 'Segoe UI', sans-serif";
  const ST = {
    waiting: { glow: hex('#ff7f1f'), hot: hex('#ffc85a'), text: '#ffb04a', peak: 1 },
    busy: { glow: hex('#4f86ff'), hot: hex('#9cc2ff'), text: '#93b2ff', peak: .74 },
    done: { glow: hex('#3fae7a'), hot: hex('#6fd3a0'), text: '#73a88b', peak: .34 },
    doneBright: { glow: hex('#3fae7a'), hot: hex('#6fd3a0'), text: '#73a88b', peak: .72 }, // only while rising
    neutral: { glow: hex('#8a8f9c'), hot: hex('#c9ccd2'), text: '#9aa0aa', peak: .28 },
  };
  function sky(ctx, fn) {
    const im = ctx.createImageData(S, S), d = im.data;
    for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
      const c = (fn && fn(x, y)) || BG, i = (y * S + x) * 4;
      d[i] = c[0]; d[i + 1] = c[1]; d[i + 2] = c[2]; d[i + 3] = 255;
    }
    ctx.putImageData(im, 0, 0);
  }
  // sun strength per state; was ST.peak (1 / .74 / .34), but on the deck done vanished into the deep black
  const SUN = { waiting: 1, busy: .86, done: .56, doneBright: .72, neutral: .4 };
  function softSun(st, f, cx = 42.5, cy = HORIZON, R = 42, refl = true) {
    const p = ST[st]; let peak = SUN[st] ?? p.peak;
    if (st === 'busy' && f) { peak *= 1.1; R += 2; }
    if (st === 'waiting' && f) { peak *= .8; R -= 2; }
    const r0 = .76; // larger core, so it stays visible around the figure
    return (x, y) => {
      const px = x + .5, dx = Math.abs(px - cx);
      if (y < cy) {
        const d = Math.hypot(px - cx, y + .5 - cy) / R;
        if (d >= 1) return null;
        // bright core (60-72%), sharp edge at full colour, a short glow outside it
        let v = d < r0 ? .6 + .12 * (d / r0) : .3 * Math.pow(1 - (d - r0) / (1 - r0), 2);
        const edge = Math.abs(d - r0) * R < 1;
        if (edge) v = 1;
        v = Math.round(v * peak * 12) / 12;
        const col = edge ? mix(p.glow, p.hot, .45) : d < r0 ? mix(p.glow, p.hot, Math.max(0, 1 - (cy - y) / (r0 * R)) * .55) : p.glow;
        return mix(BG, col, v);
      }
      if (y === cy && dx < 40) return mix(BG, p.glow, peak * .7 * Math.pow(1 - dx / 40, .8));
      if (refl && (y === cy + 2 || y === cy + 4)) {
        const w = R * r0 * (y === cy + 2 ? .75 : .42);
        if (dx < w) return mix(BG, p.glow, peak * (y === cy + 2 ? .36 : .22));
      }
      return null;
    };
  }
  // the app's glow (KaidoPetsDraw.glow, dark-theme tokens) instead of the pixel sun on a session key (Tim, 12 nov)
  const GLOW_APP = { waiting: [hex('#ff9e5c'), .75], busy: [hex('#38bdf8'), .8], done: [hex('#3fae7a'), .7] };
  const GLOW_BOOST = 1.6; // the deck's black eats the soft glow: stronger and larger than in the app (Tim)
  function appGlow(st, cx = 42.5, cy = HORIZON, r = 48) {
    const g = GLOW_APP[st];
    if (!g) return softSun(st, 0);
    return (x, y) => { // radial stops 0 → .8a, .5 → .314a, 1 → 0; under the floor line weaker, so it shines through the name (Tim)
      const px = x + .5, py = y + .5;
      const d = Math.hypot(px - cx, py - cy) / r;
      if (d >= 1) return null;
      const v = (d < .5 ? .8 + (.314 - .8) * d / .5 : .314 * (1 - (d - .5) / .5)) * g[1] * GLOW_BOOST * (py > cy ? .45 : 1);
      return mix(BG, g[0], Math.min(1, v));
    };
  }
  // sun that sinks or rises: the same glow, but shifted and cut off below the horizon
  function sinkingSun(st, f, sink) {
    const inner = softSun(st, f, 42.5, HORIZON + sink, 40, false), vis = Math.max(0, 1 - sink / 40);
    return (x, y) => y < HORIZON ? inner(x, y) : y === HORIZON && Math.abs(x - 42.5) < 40 ? mix(BG, ST[st].glow, ST[st].peak * .5 * vis * (1 - Math.abs(x - 42.5) / 40)) : null;
  }
  // fixed "random" numbers, so every frame is always the same
  const rnd = i => { let h = Math.imul(i + 1, 2654435761) >>> 0; h ^= h >>> 15; h = Math.imul(h, 2246822519) >>> 0; return (h >>> 8) / 16777216; };
  const CONFETTI = ['#ff5c7a', '#ffd23f', '#5fd3ff', '#7bea8c', '#c79bff', '#ffffff'];
  function confetti(ctx, age) { // 16 pieces falling over the whole key, age 0-11
    for (let i = 0; i < 16; i++) {
      const x = Math.round(4 + rnd(i * 5) * 76 + Math.sin(age + i) * 1.5), y = Math.round(-4 - rnd(i * 5 + 1) * 20 + age * (4 + rnd(i * 5 + 2) * 3));
      ctx.fillStyle = CONFETTI[i % CONFETTI.length]; ctx.fillRect(x, y, 2, (age + i) % 2 ? 2 : 3);
    }
  }
  const JUMP = [3, 8, 11, 8, 3, 0], SHAKE = [-3, 3, -3, 3, -2, 2];
  function border(ctx, w, col) { ctx.fillStyle = col; ctx.fillRect(0, 0, S, w); ctx.fillRect(0, S - w, S, w); ctx.fillRect(0, 0, w, S); ctx.fillRect(S - w, 0, w, S); }
  function rrect(ctx, x, y, w, h, col) { ctx.fillStyle = css(col); ctx.fillRect(x + 1, y, w - 2, h); ctx.fillRect(x, y + 1, w, h - 2); }
  function mask(ctx, rows, x, y, col, sc = 1, outline = true) {
    const on = (r, c) => rows[r] && rows[r][c] === '1';
    if (outline) {
      ctx.fillStyle = css(OUT);
      for (let r = -1; r <= rows.length; r++) for (let c = -1; c <= rows[0].length; c++)
        if (!on(r, c) && (on(r - 1, c) || on(r + 1, c) || on(r, c - 1) || on(r, c + 1))) ctx.fillRect(x + c * sc, y + r * sc, sc, sc);
    }
    ctx.fillStyle = css(col);
    rows.forEach((row, r) => [...row].forEach((ch, c) => { if (ch === '1') ctx.fillRect(x + c * sc, y + r * sc, sc, sc); }));
  }
  function stateIcon(ctx, state, f) { // exclamation mark (waiting) or typing dots (busy), top right
    if (state === 'waiting') {
      const y = f ? 3 : 5, x = 68, a = hex('#ffb02e'), d = hex('#1d1100');
      rrect(ctx, x - 1, y - 1, 16, 17, OUT); rrect(ctx, x, y, 14, 15, f ? d : a);
      if (f) { ctx.fillStyle = css(a); ctx.fillRect(x + 1, y, 12, 1); ctx.fillRect(x + 1, y + 14, 12, 1); ctx.fillRect(x, y + 1, 1, 13); ctx.fillRect(x + 13, y + 1, 1, 13); }
      ctx.fillStyle = css(f ? a : d); ctx.fillRect(x + 6, y + 3, 2, 6); ctx.fillRect(x + 6, y + 11, 2, 2);
    } else if (state === 'busy') {
      const x = 67, y = 8;
      rrect(ctx, x - 1, y - 1, 19, 11, OUT); rrect(ctx, x, y, 17, 9, hex('#1c2540'));
      ctx.fillStyle = css(OUT); ctx.fillRect(x + 1, y + 9, 3, 3);
      ctx.fillStyle = css(hex('#1c2540')); ctx.fillRect(x + 2, y + 9, 1, 2);
      [0, 1, 2].forEach(i => { ctx.fillStyle = css(hex((i + f) % 3 === 2 ? '#3a4f86' : '#a9c3ff')); ctx.fillRect(x + 3 + i * 4, y + 3, 3, 3); });
    }
  }
  function text(ctx, s, x, y, col, px, weight = 700, align = 'center') {
    ctx.font = `${weight} ${px}px ${FONT}`; ctx.textAlign = align; ctx.textBaseline = 'alphabetic'; ctx.fillStyle = css(col); ctx.fillText(s, x, y);
  }
  const NAME_PX = 21, NAME_W = 83, NAME_MIN = .88;
  // shortening rule: if the name does not fit (not even 12% narrower), keep as many whole parts from the start as fit
  // (cutting before - . _), otherwise cut off with …
  function shortName(ctx, name) {
    ctx.font = `700 ${NAME_PX}px ${FONT}`;
    const fits = t => ctx.measureText(t).width <= NAME_W / NAME_MIN;
    if (fits(name)) return name;
    let t = '';
    for (const part of name.split(/(?=[-._])/)) { if (!fits(t + part)) break; t += part; }
    if (t) return t;
    t = name; while (t.length > 1 && !fits(t + '…')) t = t.slice(0, -1);
    return t + '…';
  }
  function nameLine(ctx, name, y, col = '#ffffff') {
    const t = shortName(ctx, name), sx = Math.min(1, NAME_W / ctx.measureText(t).width);
    ctx.save(); ctx.translate(42.5, y); ctx.scale(sx, 1);
    ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic'; ctx.fillStyle = css(col); ctx.fillText(t, 0, 0);
    ctx.restore();
  }
  function fit(ctx, s, px, maxW, weight = 700) { // same shortening rule as the names, for smaller letters
    ctx.font = `${weight} ${px}px ${FONT}`;
    const fits = t => ctx.measureText(t).width <= maxW;
    if (fits(s)) return s;
    let t = ''; for (const part of s.split(/(?=[-._ ])/)) { if (!fits(t + part)) break; t += part; }
    if (t) return t.trim();
    t = s; while (t.length > 1 && !fits(t + '…')) t = t.slice(0, -1);
    return t + '…';
  }

  const fig = (ctx, tool, state, frame, accessory, color, cx = 42.5, foot = HORIZON) =>
    window.KaidoFigures[tool].draw(ctx, cx, foot, { state, frame, accessory: accessory === 'none' ? undefined : accessory, color });
  // the figure a third larger: drawn with its 3-px blocks on the grid, then each block becomes 4 px
  const big = document.createElement('canvas'); big.width = big.height = S;
  function bigFig(ctx, tool, state, frame, foot) {
    const bx = big.getContext('2d'), cx = tool === 'clawd' ? 42 : 43.5; // these put the blocks on the 3-px grid
    bx.clearRect(0, 0, S, S); fig(bx, tool, state, frame, undefined, undefined, cx, HORIZON);
    ctx.save(); ctx.imageSmoothingEnabled = false;
    ctx.drawImage(big, Math.round(42.5 - cx * 4 / 3), foot - HORIZON * 4 / 3, S * 4 / 3, S * 4 / 3);
    ctx.restore();
  }
  // a regular session key; o.pose differs from o.st for the unknown state
  function key(ctx, t, o) {
    sky(ctx, o.sun || appGlow(o.st));
    if (o.tool) fig(ctx, o.tool, o.pose || o.st, o.frame ?? t, o.acc, o.color, 42.5 + (o.dx || 0), HORIZON - (o.dy || 0));
    if (o.icon !== false) stateIcon(ctx, o.st, t % 2);
    nameLine(ctx, o.name, 69, o.st === 'done' ? '#e4e7e3' : '#ffffff');
    // No status line under the name: the sun's colour says it. Move the picture down so it sits in the middle.
    const im = ctx.getImageData(0, 0, S, S - DROP);
    sky(ctx, null); ctx.putImageData(im, 0, DROP);
  }
  // figure per project name: the hash picks accessory and colour. Keep both lists in this order.
  const HATC = ['#e5534b', '#4f7fe8', '#3fbf6f', '#f2c230', '#9b5ae8', '#2ec4b6', '#f08a3a', '#ef6fb0'];
  const ACCESSORIES = ['chefhat', 'cap', 'headphones', 'crown', 'vikinghelmet', 'bow', 'glasses', 'sunglasses', 'scarf', 'flower', 'antenna', 'partyhat', 'beanie', 'coffee'];
  function hash(s) { let h = 2166136261; for (const c of s) { h ^= c.charCodeAt(0); h = Math.imul(h, 16777619); } return h >>> 0; }
  // the wardrobe from the settings wins over the hash; an unknown value falls back to the hash
  let wardrobe = {};
  const setWardrobe = map => { wardrobe = map || {}; };
  // a pinned look (wardrobe[project]) wins; else the hash of the session's look key; a project without a session is neutral
  const figTraits = (project, look) => {
    const w = wardrobe[project] || {}, c = String(w.color).toLowerCase(), h = look ? hash(String(look)) : null;
    return {
      accessory: w.accessory === 'none' || ACCESSORIES.includes(w.accessory) ? w.accessory : h == null ? 'none' : ACCESSORIES[(h >>> 3) % ACCESSORIES.length],
      color: HATC.includes(c) ? c : HATC[h == null ? 0 : (h >>> 9) % HATC.length],
    };
  };
  // the look key of the newest session of a project (the one a project key or a Pin preview should show)
  const newestLook = (project, sessions) => {
    let best = null;
    for (const s of sessions || []) if (s.project === project && s.look && (!best || s.started_ms > best.started_ms)) best = s;
    return best ? best.look : null;
  };

  const ICON = {
    waiting: ['1111111', '1110111', '1110111', '1110111', '1111111', '1110111', '1111111', '0110000', '0100000'],
    back: ['000100000', '001100000', '011111111', '111111111', '011111111', '001100000', '000100000'],
    next: ['000001000', '000001100', '111111110', '111111111', '111111110', '000001100', '000001000'],
    tick: ['000000011', '000000111', '000001110', '110011100', '111111000', '011110000', '001100000'],
    cross: ['1100011', '1110111', '0111110', '0011100', '0111110', '1110111', '1100011'],
    window: ['11111111111', '11111111111', '10000000001', '10000000001', '10000000001', '10000000001', '11111111111'],
    quiet: ['100010000', '010111100', '001011110', '010101110', '011010110', '011101010', '111110101', '000111010', '000000001'], // bell with a slash
    new: ['0011100', '0011100', '1111111', '1111111', '1111111', '0011100', '0011100'],
  };
  const CONTROL_COLOR = { back: '#ffffff', window: '#93b2ff', next: '#9aa0aa' };
  function control(ctx, t, icon, color, label, sub) { // control key: black, icon, label
    sky(ctx, null);
    const m = ICON[icon] || ICON.waiting, w = m[0].length * 3, h = m.length * 3;
    mask(ctx, m, Math.round(42.5 - w / 2), 44 - h - (icon === 'waiting' && t % 2 ? 2 : 0), hex(color), 3);
    text(ctx, label, 42.5, 69, '#e9e7e2', 17);
    if (sub) text(ctx, fit(ctx, sub, 11, 79, 600), 42.5, 83, '#8b9099', 11, 600);
  }

  const OK = '#4fd37f', NO = '#ff5a4a';
  function wrapLines(ctx, s, px, maxW, max) { // text over several lines; the last line is shortened with … when there is more
    ctx.font = `700 ${px}px ${FONT}`;
    const out = []; let r = '';
    for (const w of s.split(' ')) { const p = r ? r + ' ' + w : w; if (ctx.measureText(p).width <= maxW || !r) r = p; else { out.push(r); r = w; } }
    if (r) out.push(r);
    if (out.length > max) { out.length = max; out[max - 1] += '…'; }
    // a single word wider than the tile (a path, a long command) is shortened too
    return out.map(l => fit(ctx, l, px, maxW));
  }
  function choice(ctx, allow) { // approve or deny
    sky(ctx, null);
    const col = allow ? OK : NO, m = ICON[allow ? 'tick' : 'cross'];
    mask(ctx, m, Math.round(42.5 - m[0].length * 2), 14, hex(col), 4);
    text(ctx, allow ? 'approve' : 'deny', 42.5, 68, col, 16);
  }

  // detail page tiles: small label on top, a big value, black with one accent colour
  function tile(ctx, label, accent) {
    sky(ctx, null);
    ctx.font = `600 10px ${FONT}`; ctx.letterSpacing = '1px';
    text(ctx, label, 42.5, 14, accent, 10, 600);
    ctx.letterSpacing = '0px';
  }
  const TILE = {
    model(ctx, s, a) {
      tile(ctx, 'MODEL', a);
      text(ctx, fit(ctx, s.model, 18, 79), 42.5, 50, '#ffffff', 18);
      text(ctx, s.agent === 'claude' ? 'Claude Code' : 'Codex', 42.5, 70, '#8b9099', 11, 600);
    },
    effort(ctx, s, a) {
      tile(ctx, 'EFFORT', a);
      text(ctx, fit(ctx, s.level, 21, 79), 42.5, 48, '#ffffff', 21);
      for (let i = 0; i < 4; i++) { ctx.fillStyle = i < s.blocks ? a : '#23262e'; ctx.fillRect(18 + i * 13, 60, 10, 10); }
    },
    context(ctx, s, a) {
      tile(ctx, 'CONTEXT', a);
      text(ctx, `${s.percent}%`, 42.5, 47, '#ffffff', 24);
      ctx.fillStyle = '#23262e'; ctx.fillRect(10, 56, 65, 5);
      ctx.fillStyle = s.percent >= 80 ? '#ffb02e' : a; ctx.fillRect(10, 56, Math.round(65 * s.percent / 100), 5);
      text(ctx, s.tokens, 42.5, 77, '#8b9099', 11, 600);
    },
    limits(ctx, s, a) { // Claude 5-hour and week limit, one row each; null means unknown
      tile(ctx, 'USAGE', a);
      [['5h', s.five, 31, false], ['week', s.week, 61, true]].forEach(([l, v, y, day]) => {
        text(ctx, l, 10, y, '#8b9099', 11, 600, 'left');
        text(ctx, v ? `${v.percent}%` : '…', 75, y, '#ffffff', 15, 700, 'right');
        ctx.fillStyle = '#23262e'; ctx.fillRect(10, y + 4, 65, 4);
        if (!v) return;
        ctx.fillStyle = v.percent >= 80 ? '#ffb02e' : a; ctx.fillRect(10, y + 4, Math.round(65 * v.percent / 100), 4);
        const d = new Date(v.resets_ms), at = d.toTimeString().slice(0, 5);
        text(ctx, fit(ctx, `reset ${day ? d.toLocaleDateString('en-US', { weekday: 'short' }) + ' ' : ''}${at}`, 10, 79, 600), 42.5, y + 18, '#8b9099', 10, 600);
      });
    },
    limit(ctx, s, a) { // Codex weekly limit; percent null means unknown
      tile(ctx, 'USAGE', a);
      const p = s.percent;
      text(ctx, p == null ? '…' : `${p}%`, 42.5, 47, '#ffffff', 24);
      ctx.fillStyle = '#23262e'; ctx.fillRect(10, 56, 65, 5);
      if (p != null) { ctx.fillStyle = p >= 80 ? '#ffb02e' : a; ctx.fillRect(10, 56, Math.round(65 * p / 100), 5); }
      if (s.resets_ms) {
        const d = new Date(s.resets_ms);
        text(ctx, fit(ctx, `reset ${d.toLocaleDateString('en-US', { weekday: 'short' })} ${d.toTimeString().slice(0, 5)}`, 11, 79, 600), 42.5, 77, '#8b9099', 11, 600);
      }
    },
    asks(ctx, s) {
      tile(ctx, 'ASKS', '#ffb04a');
      wrapLines(ctx, s.text, 14, 73, 3).forEach((l, i) => text(ctx, l, 42.5, 34 + i * 16, '#ffffff', 14));
    },
    confirm(ctx, s) { // the big sign after a press
      sky(ctx, null);
      const m = ICON[s.allow ? 'tick' : 'cross'];
      mask(ctx, m, Math.round(42.5 - m[0].length * 3), Math.round(42 - m.length * 3), hex(s.allow ? OK : NO), 6);
    },
    time(ctx, s, a) {
      tile(ctx, 'TIME', a);
      text(ctx, s.elapsed, 42.5, 47, '#ffffff', 22);
      // started_ms 0 means the start is unknown; toTimeString starts with the local 24-hour "HH:MM"
      if (s.started_ms) text(ctx, `since ${new Date(s.started_ms).toTimeString().slice(0, 5)}`, 42.5, 66, '#8b9099', 11, 600);
    },
  };

  // test pattern for the narrow screen: keys 5, 11 and 17 are one standing strip, 85 wide, with seams of unknown height.
  // Five lanes of 17 px, one per seam height. In each lane a slanted line runs through the whole strip as if the seam
  // were that high (strip y = y + part × (85 + seam)); on the deck it runs straight over the seam in the right lane.
  const SEAMS = [56, 60, 64, 68, 72]; // measured on a photo (11 nov): about 65 px. The pattern repeats every 34 px of seam, so these five stay distinct
  function pattern(ctx, part) {
    sky(ctx, null);
    ctx.fillStyle = '#ffffff';
    // middle square: an edge ruler, 8 steps per side, the top step in the outermost column; the steps you can count tell how far the case covers the screen
    if (part === 1) { for (let x = 0; x < 8; x++) { ctx.fillRect(x, 8 + x * 9, 1, 7); ctx.fillRect(S - 1 - x, 8 + x * 9, 1, 7); } return; }
    // 1 px right per 2 px down, wrapping inside the lane; the +1 keeps the lanes in order at the top of part 1 and 2
    SEAMS.forEach((g, i) => { for (let y = 0; y < S; y++) ctx.fillRect(i * 17 + Math.floor((y + part * (S + g)) / 2 + 1) % 17, y, 1, 1); });
    for (let x = 0; x < S; x += 5) { ctx.fillRect(x, 0, 1, 3); ctx.fillRect(x, S - 3, 1, 3); } // a tick every 5 px along top and bottom
    if (part === 0) SEAMS.forEach((g, i) => {
      ctx.fillStyle = '#000000'; ctx.fillRect(i * 17 + 2, 5, 13, 10);
      text(ctx, String(g), i * 17 + 8.5, 14, '#ffffff', 11, 600);
    });
  }

  // flash: 0 or 1 for the two frames after a press, otherwise null/undefined
  function drawSlot(ctx, slot, tick, flash) {
    let t = tick;
    if (slot.kind === 'session') {
      const tr = figTraits(slot.project ?? slot.name, slot.look), unknown = slot.state === 'unknown';
      const st = unknown ? 'neutral' : slot.state, a = slot.done_age;
      // a resting key stands still: every moving key costs the deck ~26 ms a frame, and above ~10 it hears no presses (11 nov)
      if ((st === 'done' && a == null) || unknown) t = 0;
      const o = {
        tool: slot.agent === 'claude' ? 'clawd' : 'codex', st, pose: unknown ? 'done' : slot.state,
        acc: tr.accessory, color: tr.color, name: slot.name,
        icon: st === 'busy' || st === 'waiting',
      };
      const fresh = st === 'done' && a != null; // just done: the blue sun sets, the figure jumps, a green sun rises
      if (fresh && a < 10) Object.assign(o, { st: 'busy', pose: 'busy', icon: true, sun: sinkingSun('busy', t % 2, a * 4.5) });
      else if (fresh && a < 12) Object.assign(o, { pose: 'busy', sun: sinkingSun('done', 0, 45) });
      else if (fresh && a < 18) Object.assign(o, { pose: 'waiting', frame: a - 12, dy: JUMP[a - 12], sun: sinkingSun('doneBright', 0, 40 - (a - 12) * 5) });
      else if (fresh && a < 20) o.sun = sinkingSun('doneBright', 0, 40 - (a - 12) * 5);
      if (st === 'waiting') Object.assign(o, { sun: appGlow('waiting'), dx: SHAKE[t % 6] });
      key(ctx, t, o);
      if (fresh && a >= 12) confetti(ctx, a - 12);
      if (st === 'waiting' && t % 2 === 0) border(ctx, 2, '#ffb02e');
    } else if (slot.kind === 'control' && (slot.icon === 'approve' || slot.icon === 'deny')) {
      choice(ctx, slot.icon === 'approve');
    } else if (slot.kind === 'control' && slot.icon === 'new') { // grey without projects
      control(ctx, t, 'new', slot.active ? '#ffffff' : '#4a4d55', slot.label, slot.sub);
    } else if (slot.kind === 'control') {
      control(ctx, t, slot.icon, CONTROL_COLOR[slot.icon] || (slot.icon === 'quiet' ? (slot.active ? '#b48cff' : '#7a7f8a') : slot.active ? '#ffb02e' : '#4a4d55'), slot.label, slot.sub);
    } else if (slot.kind === 'project') { // a project to start a session in: sleeping Clawd in its own outfit, neutral sun
      const tr = figTraits(slot.name);
      // still (tick 0): twelve moving keys keep the deck so busy writing (~400 ms a round) that it reports no presses (11 nov)
      key(ctx, 0, { tool: 'clawd', st: 'neutral', pose: 'done', acc: tr.accessory, color: tr.color, name: slot.name, icon: false });
    } else if (slot.kind === 'agent') { // Claude or Codex, large and waving, blue sun
      const claude = slot.agent === 'claude';
      key(ctx, t, { st: 'busy', name: claude ? 'Claude' : 'Codex', icon: false });
      bigFig(ctx, claude ? 'clawd' : 'codex', 'wave', t, HORIZON + DROP);
    } else if (slot.kind === 'pattern') {
      pattern(ctx, slot.part);
    } else if (TILE[slot.kind]) {
      TILE[slot.kind](ctx, slot, (ST[slot.state] || ST.neutral).text); // unknown uses the neutral accent
    } else if (slot.kind === 'more') { // as in the catalogue: two faded figures behind the count
      sky(ctx, softSun('done', 0, 42.5, HORIZON, 38, false));
      const tmp = document.createElement('canvas'); tmp.width = tmp.height = S; const tx = tmp.getContext('2d');
      fig(tx, 'codex', 'busy', 0, 'cap', '#f08a3a', 64); fig(tx, 'clawd', 'busy', 2, 'crown', '#f2c230', 26); // still, like a resting key
      ctx.globalAlpha = .5; ctx.drawImage(tmp, 0, 0); ctx.globalAlpha = 1;
      nameLine(ctx, `+${slot.count}`, 69);
      text(ctx, 'more sessions', 42.5, 83, '#9aa0aa', 11, 600);
    } else {
      sky(ctx, null);
    }
    if (flash === 0 || flash === 1) { // the key lights up briefly after a press
      ctx.fillStyle = `rgba(255,255,255,${flash ? .08 : .18})`; ctx.fillRect(0, 0, S, S);
      border(ctx, 1, `rgba(255,255,255,${flash ? .35 : .9})`);
    }
  }

  // the deck wants each key a quarter turn counter-clockwise: the top of the key ends up on the left
  const turned = document.createElement('canvas'); turned.width = turned.height = S;
  function toDeckJpeg(canvas, dx = 0) { // dx: shift right, for the side display
    const ctx = turned.getContext('2d');
    ctx.setTransform(0, -1, 1, 0, 0, S); ctx.fillStyle = '#000000'; ctx.fillRect(0, 0, S, S); ctx.drawImage(canvas, dx, 0); ctx.setTransform(1, 0, 0, 1, 0, 0);
    return turned.toDataURL('image/jpeg', 0.8).slice('data:image/jpeg;base64,'.length);
  }

  const B = { kind: 'blank' };
  const DEMO_VIEW = {
    tick: 0, connected: false, sessions: 10,
    slots: [
      { kind: 'session', agent: 'claude', state: 'waiting', name: 'harbor-tool', status: null },
      { kind: 'session', agent: 'claude', state: 'busy', name: 'wine-notes', status: '12 min' },
      { kind: 'session', agent: 'codex', state: 'busy', name: 'pixel-forge-studio', status: '4 min' },
      { kind: 'session', agent: 'claude', state: 'done', name: 'recipe-box.app', status: '2 h' },
      { kind: 'control', icon: 'waiting', label: '2 waiting', sub: 'harbor-tool', active: true },
      B,
      { kind: 'session', agent: 'codex', state: 'waiting', name: 'garden-log', status: null },
      { kind: 'session', agent: 'claude', state: 'unknown', name: 'a-very-long-project-name-without-end', status: '1 h' },
      { kind: 'session', agent: 'codex', state: 'done', name: 'tide-tables', status: '5 h' },
      { kind: 'more', count: 3 },
      B, B, B, B, B, B,
      { kind: 'control', icon: 'quiet', label: 'quiet', sub: 'sound on', active: false },
      B,
    ],
  };

  // the detail page of the first mockup session (harbor-tool), as Rust would send it
  const st = 'waiting';
  const DEMO_PAGE = {
    tick: 0, connected: false, sessions: 10,
    slots: [
      DEMO_VIEW.slots[0],
      { kind: 'model', state: st, model: 'Opus 5.5', agent: 'claude' },
      { kind: 'effort', state: st, level: 'high', blocks: 3 },
      { kind: 'context', state: st, percent: 62, tokens: '124k/200k' },
      { kind: 'control', icon: 'back', label: 'back', sub: 'to overview' },
      B,
      { kind: 'limits', state: st, five: { percent: 24, resets_ms: new Date().setHours(new Date().getHours() + 3, 0, 0, 0) },
        week: { percent: 83, resets_ms: new Date(Date.now() + 4 * 86400000).setHours(9, 0, 0, 0) } },
      { kind: 'time', state: st, elapsed: '47 min', started_ms: new Date().setHours(14, 5, 0, 0) },
      B, B,
      { kind: 'control', icon: 'window', label: 'open', sub: 'window' },
      B,
      { kind: 'asks', state: st, text: 'Run the test suite' },
      { kind: 'control', icon: 'approve', label: 'approve', sub: '', active: true },
      { kind: 'control', icon: 'deny', label: 'deny', sub: '', active: true },
      B,
      { kind: 'control', icon: 'next', label: 'next', sub: 'wine-notes' },
      B,
    ],
  };

  // the detail page of a Codex session: the usage tile shows the weekly limit
  const DEMO_CODEX_PAGE = {
    ...DEMO_PAGE,
    slots: [
      { kind: 'session', agent: 'codex', state: 'waiting', name: 'garden-log', project: 'garden-log', status: null },
      { kind: 'model', state: st, model: 'gpt-6.1-sol', agent: 'codex' },
      { kind: 'effort', state: st, level: 'high', blocks: 3 },
      { kind: 'context', state: st, percent: 5, tokens: '23k/475k' },
      DEMO_PAGE.slots[4],
      B,
      { kind: 'limit', state: st, percent: 7, resets_ms: new Date(Date.now() + 3 * 86400000).setHours(14, 0, 0, 0) },
      DEMO_PAGE.slots[7],
      ...DEMO_PAGE.slots.slice(8),
    ],
  };

  // the transitions, in a loop of 36 ticks: done (jump, sunset), waiting (shake), a press (flash)
  function DEMO_TRANSITIONS(tick) {
    const p = tick % 36, f = p % 12;
    const fresh = (agent, name) => ({ kind: 'session', agent, name, state: p < 6 ? 'busy' : 'done', done_age: p >= 6 && p < 30 ? p - 6 : null });
    const s = (agent, state, name) => ({ kind: 'session', agent, state, name });
    return {
      tick, connected: false, sessions: 5,
      slots: [
        fresh('claude', 'wine-notes'), fresh('codex', 'garden-log'),
        s('claude', 'waiting', 'harbor-tool'), s('codex', 'waiting', 'tide-tables'),
        { kind: 'control', icon: 'waiting', label: '2 waiting', sub: 'harbor-tool', active: true },
        B, s('claude', 'busy', 'bike-fleet'),
        B, B, B, B, B, B, B, B, B, B, B,
      ],
      flash: f < 2 ? { slot: 6, age: f } : f === 6 || f === 7 ? { slot: 4, age: f - 6 } : null,
    };
  }

  // the deck's boot image: plain black, so the seams of the narrow screen are black
  function blackJpeg(w, h) {
    const c = document.createElement('canvas'); c.width = w; c.height = h;
    const ctx = c.getContext('2d'); ctx.fillStyle = '#000000'; ctx.fillRect(0, 0, w, h);
    return c.toDataURL('image/jpeg', 0.8).slice('data:image/jpeg;base64,'.length);
  }

  // icon next to the clock: the round K (logo round 5) in the colour of the most urgent session; when someone
  // waits, a badge with the number sits on the lower leg. Drawn in a 160 box; transparent, for a light and a dark taskbar.
  const DIGITS = ['111101101101111', '010110010010111', '111001111100111', '111001111001111', '101101111001001',
    '111100111001111', '111100111101111', '111001010010010', '111101111101111', '111101111001111'];
  function drawLogo(ctx, colour) {
    ctx.strokeStyle = colour; ctx.lineWidth = 36; ctx.lineCap = ctx.lineJoin = 'round';
    ctx.beginPath(); ctx.moveTo(42, 26); ctx.lineTo(42, 134); ctx.moveTo(138, 26); ctx.lineTo(92, 80); ctx.lineTo(138, 134); ctx.stroke();
  }
  function drawTray(canvas, { waiting = 0, busy = 0, done = 0 } = {}) {
    const ctx = canvas.getContext('2d');
    const p = ST[waiting > 0 ? 'waiting' : busy > 0 ? 'busy' : done > 0 ? 'done' : 'neutral'];
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.save(); ctx.scale(canvas.width / 160, canvas.height / 160);
    drawLogo(ctx, css(p.glow));
    if (waiting > 0) { // 3×5 digits on a 10-unit grid (2 px at 32 px), centred in a badge cut loose from the K
      ctx.globalCompositeOperation = 'destination-out';
      ctx.beginPath(); ctx.arc(115, 115, 54, 0, Math.PI * 2); ctx.fill();
      ctx.globalCompositeOperation = 'source-over';
      ctx.fillStyle = css(p.glow); ctx.beginPath(); ctx.arc(115, 115, 44, 0, Math.PI * 2); ctx.fill();
      const s = String(Math.min(waiting, 99)), x0 = 115 - (s.length * 40 - 10) / 2;
      ctx.fillStyle = '#1d1100';
      [...s].forEach((ch, k) => [...DIGITS[ch]].forEach((b, i) => { if (b === '1') ctx.fillRect(x0 + k * 40 + (i % 3) * 10, 90 + Math.floor(i / 3) * 10, 10, 10); }));
    }
    ctx.restore();
  }

  // starting a session on the deck (step 1 and 2), and the overview with the test pattern; made-up projects
  const PICKS = ['harbor-tool', 'wine-notes', 'trail-map', 'pixel-forge', 'recipe-box', 'a-rather-long-project-name', 'tide-tables',
    'bike.fleet', 'sky_notes', 'chess-clock', 'book-shelf', 'moon-phase'];
  const PICK_SLOTS = [0, 1, 2, 3, 6, 7, 8, 9, 12, 13, 14, 15];
  const BACK = { kind: 'control', icon: 'back', label: 'back', sub: 'to overview', active: true };
  const DEMO_PICKER = {
    tick: 0, connected: false, sessions: 10,
    slots: Array.from({ length: 18 }, (_, i) => PICK_SLOTS.includes(i) ? { kind: 'project', name: PICKS[PICK_SLOTS.indexOf(i)] }
      : i === 4 ? BACK : i === 16 ? { kind: 'control', icon: 'next', label: 'more', sub: '1/2', active: true } : B),
  };
  const DEMO_AGENT = {
    tick: 0, connected: false, sessions: 10,
    slots: [{ kind: 'project', name: 'harbor-tool' }, { kind: 'agent', agent: 'claude' }, { kind: 'agent', agent: 'codex' }, B,
      { ...BACK, sub: 'to projects' }, B, B, B, B, B, B, B, B, B, B, B, B, B],
  };
  const DEMO_PATTERN = {
    ...DEMO_VIEW,
    slots: DEMO_VIEW.slots.map((s, i) => i % 6 === 5 ? { kind: 'pattern', part: (i - 5) / 6 }
      : i === 10 ? { kind: 'control', icon: 'new', label: 'new', sub: 'session', active: true } : s),
  };

  window.KaidoRender = {
    drawSlot, toDeckJpeg, setWardrobe, traits: figTraits, newestLook, ACCESSORIES, COLORS: HATC, blackJpeg, drawTray, drawLogo,
    DEMO_VIEW, DEMO_PAGE, DEMO_CODEX_PAGE, DEMO_TRANSITIONS, DEMO_PICKER, DEMO_AGENT, DEMO_PATTERN,
  };
})();
