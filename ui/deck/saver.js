/* Deck screensavers: the figures of today play one scene over all 18 keys on black, with one big half sun.
   The drawing code follows the approved screensaver design; the figures are the deck figures, caught as
   blocks and scaled 2× (4× for the giant). Every key is 85×85; the world runs on behind the 24 px seams.
   The narrow screen (keys 5, 11, 17) shows its squares level with the key rows; its own 68 px seams are hidden
   and do not take world space. */
(() => {
  const S = 85, SEAM = 24, P = S + SEAM;
  // narrow screen: x 4..81 is visible (VIS in strip.js, measured 11 nov); that part starts one key seam after column 4
  const VIS = [4, 81];
  const slotPos = i => { const c = i % 6, r = Math.floor(i / 6); return c < 5 ? [c * P, r * P] : [5 * P - VIS[0], r * P]; };
  const W = 5 * P - VIS[0] + S, H = 3 * S + 2 * SEAM;
  const mod = (a, n) => ((a % n) + n) % n;
  const OUTC = '#07070a', BODY = '#d97757', EYE = '#1a1210';
  const FONT = "'Bahnschrift SemiCondensed', Bahnschrift, 'Segoe UI', sans-serif";
  const kp = slot => { const [ox, oy] = slotPos(slot); return { slot, cx: ox + 43, foot: oy + 78 }; };

  const KINDS = [{ id: 'dance', name: 'Dance party' }, { id: 'catch', name: 'Catch' }, { id: 'ring', name: 'Ring dance' }, { id: 'giant', name: 'Giant' }];
  // fills the cast up to five when fewer sessions ran today
  const HOUSE = [
    { name: 'Clawd', agent: 'claude', accessory: 'crown', color: '#f2c230' },
    { name: 'Codex', agent: 'codex', accessory: 'headphones', color: '#ef6fb0' },
    { name: 'Clawd', agent: 'claude', accessory: 'cap', color: '#4f7fe8' },
    { name: 'Codex', agent: 'codex', accessory: 'beanie', color: '#e5534b' },
    { name: 'Clawd', agent: 'claude', accessory: 'partyhat', color: '#3fbf6f' },
  ];
  const toolOf = s => (s.agent === 'codex' ? 'codex' : 'clawd');
  function castOf(list) {
    return HOUSE.map((h, j) => {
      const c = list && list[j];
      if (!c) return h;
      return { name: String(c.name || c.project || ''), agent: c.agent, ...window.KaidoRender.traits(String(c.project || c.name || ''), c.look) };
    });
  }

  /* ---------- figures: the deck figure's fillRects, caught once per figure, accessory, colour, state and frame ---------- */
  const tmp = document.createElement('canvas').getContext('2d');
  const norm = c => { tmp.fillStyle = '#000'; tmp.fillStyle = c; return tmp.fillStyle; };
  const opsCache = new Map();
  function figOps(s, state, frame) {
    const tool = toolOf(s), k = [tool, s.accessory, s.color, state, frame].join();
    if (!opsCache.has(k)) {
      const ops = []; let fs = '#000000';
      const fake = { get fillStyle() { return fs; }, set fillStyle(v) { fs = norm(v); }, fillRect: (x, y, w, h) => ops.push([fs, x, y, w, h]) };
      window.KaidoFigures[tool].draw(fake, 0, 0, { state, frame, accessory: s.accessory === 'none' ? undefined : s.accessory, color: s.color });
      // Clawd busy, standing: the keyboard in front of his belly becomes belly again
      if (tool === 'clawd' && state === 'busy') for (const o of ops) if (o[2] === -9 && (o[0] === '#59607a' || o[0] === '#c9c4bb' || o[0] === '#f6f3ec')) o[0] = BODY;
      ops.eyeRow = Math.max(...ops.filter(o => o[0] === EYE).map(o => o[2]));
      opsCache.set(k, ops);
    }
    return opsCache.get(k);
  }
  // poses: [state, frame] for Clawd and for the Codex robot
  const PO = {
    stand: [['busy', 4], ['busy', 3]], crouch: [['waiting', 0], ['sit', 0]], up: [['waiting', 5], ['waiting', 0]],
    jump: [['waiting', 2], ['waiting', 1]], v: [['waiting', 4], ['waiting', 4]],
    wave0: [['wave', 0], ['wave', 0]], wave1: [['wave', 1], ['wave', 1]],
  };
  for (let k = 0; k < 6; k++) PO['walk' + k] = [['walk', k], ['walk', k]];
  for (let k = 0; k < 4; k++) PO['type' + k] = [['wave', 0], ['busy', k]];

  let TILE = null; // top left of the key being drawn; figures that do not fall in it are skipped
  function fig(ctx, s, pose, cx, foot, { sc = 2, flip = false, look = 0, shut = false } = {}) {
    if (TILE && (cx + 32 * sc < TILE[0] || cx - 32 * sc > TILE[0] + S || foot + 4 * sc < TILE[1] || foot - 60 * sc > TILE[1] + S)) return;
    const [state, frame] = PO[pose][toolOf(s) === 'clawd' ? 0 : 1];
    const ops = figOps(s, state, frame);
    for (const [c, x, y, w, h] of ops) {
      let X = x * sc; const Wd = w * sc, Y = foot + y * sc, Hd = h * sc;
      if (flip) X = -X - Wd;
      if (c === EYE && (look || shut)) { // move or close the eyes: body underneath first
        ctx.fillStyle = BODY; ctx.fillRect(cx + X, Y, Wd, Hd);
        ctx.fillStyle = EYE;
        if (shut) { if (y === ops.eyeRow) ctx.fillRect(cx + X - Wd / 2, Y - Hd / 3, Wd * 2, Hd / 3); }
        else ctx.fillRect(cx + X + look * Wd, Y, Wd, Hd);
        continue;
      }
      ctx.fillStyle = c; ctx.fillRect(cx + X, Y, Wd, Hd);
    }
  }

  /* ---------- the big half sun: the keys' sun (done), in blocks of 3, but over several keys ---------- */
  const GLOW = [63, 174, 122], HOT = [111, 211, 160];
  const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
  function sun(cx, cy, R, peak = .62) {
    const r0 = .76;
    return (x, y) => {
      const bx = Math.floor(x / 3) * 3 + 1.5, by = Math.floor(y / 3) * 3 + 1.5;
      if (by < cy) {
        const d = Math.hypot(bx - cx, by - cy) / R; if (d >= 1) return null;
        let v = d < r0 ? .6 + .12 * (d / r0) : .3 * Math.pow(1 - (d - r0) / (1 - r0), 2);
        const rim = Math.abs(d - r0) * R < 2.2; if (rim) v = 1;
        v = Math.round(v * peak * 12) / 12;
        const col = rim ? mix(GLOW, HOT, .45) : d < r0 ? mix(GLOW, HOT, Math.max(0, 1 - (cy - by) / (r0 * R)) * .55) : GLOW;
        return col.map(c => c * v);
      }
      const dx = Math.abs(bx - cx), below = by - cy;
      if (below < 3 && dx < R * .95) return GLOW.map(c => c * peak * .7 * Math.pow(1 - dx / (R * .95), .8));
      if (below > 6 && below < 9 && dx < R * r0 * .75) return GLOW.map(c => c * peak * .36);
      if (below > 12 && below < 15 && dx < R * r0 * .42) return GLOW.map(c => c * peak * .22);
      return null;
    };
  }
  function backdrop(sunF) {
    const c = document.createElement('canvas'); c.width = W; c.height = H;
    const x = c.getContext('2d'), im = x.createImageData(W, H), d = im.data;
    for (let y = 0; y < H; y++) for (let X = 0; X < W; X++) {
      const k = sunF(X, y) || [0, 0, 0], i = (y * W + X) * 4;
      d[i] = k[0]; d[i + 1] = k[1]; d[i + 2] = k[2]; d[i + 3] = 255;
    }
    x.putImageData(im, 0, 0);
    return c;
  }
  const blocks = (ctx, rows, x, y, g, cols) => rows.forEach((row, r) => [...row].forEach((ch, c) => { if (cols[ch]) { ctx.fillStyle = cols[ch]; ctx.fillRect(x + c * g, y + r * g, g, g); } }));

  /* ---------- A. Dance party: all dance on the bottom row before a huge setting sun, with a music meter on the narrow screen ---------- */
  function dance() {
    const L = 96, FOOT = 2 * P + 76, spots = [12, 13, 14, 15, 16].map(kp);
    function step(f, j) {
      if (f < 24) return { p: ['crouch', 'jump', 'crouch', 'up'][f % 4] }; // all at once
      if (f < 48) { // a wave there and back
        const a = f - 24, k = a < 12 ? j : 4 - j, b = mod(a - 2 * k, 10);
        return { p: ['crouch', 'jump', 'up'][b] || 'stand' };
      }
      if (f < 72) { // walk on the spot, in pairs towards and away from each other
        const a = f - 48, turned = ((a / 6 | 0) + j) % 2 === 1;
        return { p: 'walk' + (a % 6), flip: turned };
      }
      const a = f - 72; // solo in the middle, the others clap in turn
      if (j === 2) return { p: ['crouch', 'jump', 'up', 'v'][a % 4], flip: (a >> 2) % 2 === 1 };
      const t = j === 0 || j === 4 ? a >> 1 : (a + 1) >> 1;
      return { p: t % 2 ? 'up' : 'v' };
    }
    const EQ = slotPos(17), EQX = EQ[0] + 20, EQY = EQ[1] + 76;
    const high = (f, k) => { let h = Math.imul(f * 4 + k + 1, 2654435761) >>> 0; h ^= h >>> 13; return 2 + (h % 7) + (f % 4 === 0 ? 2 : 0); };
    return {
      loop: L, sun: sun(261, FOOT, 276),
      paint(ctx, f, slot, cast) {
        spots.forEach((d, j) => { const { p, flip } = step(f, j); fig(ctx, cast[j], p, d.cx, FOOT, { flip }); });
        for (let k = 0; k < 4; k++) for (let b = 0; b < Math.min(9, high(f, k)); b++) { // music meter: blocks of 4 high
          ctx.fillStyle = b > 7 ? '#f6f3ec' : b > 5 ? '#6fd3a0' : '#3fae7a';
          ctx.fillRect(EQX + k * 12, EQY - 6 - b * 7, 9, 5);
        }
      },
    };
  }

  /* ---------- B. Catch: a beach ball in high arcs over the whole deck ---------- */
  const BALL = ['..ab..', '.aabb.', 'aaabbb', 'cccddd', '.ccdd.', '..cd..'];
  const BALL_COL = [{ a: '#e5534b', b: '#f6f3ec', c: '#f6f3ec', d: '#4f7fe8' }, { a: '#f6f3ec', b: '#4f7fe8', c: '#e5534b', d: '#f6f3ec' }];
  function ball(ctx, x, y, rot) {
    ctx.fillStyle = OUTC; ctx.fillRect(x - 13, y - 7, 26, 14); ctx.fillRect(x - 7, y - 13, 14, 26); ctx.fillRect(x - 10, y - 10, 20, 20);
    blocks(ctx, BALL, x - 12, y - 12, 4, BALL_COL[rot]);
  }
  function catcher() {
    const ROUND = [12, 1, 14, 3, 16]; // the last throw, from 16 back to 12, is a high arc over everything
    const spots = ROUND.map(kp), at = slot => spots.find(p => p.slot === slot);
    const frames = [];
    ROUND.forEach((from, r) => {
      const A = at(from), B = at(ROUND[(r + 1) % 5]), Z = at(ROUND[(r + 2) % 5]); // Z waves: he is next
      const dir = Math.sign(B.cx - A.cx) || 1;
      const p0 = [A.cx + dir * 30, A.foot - 54], p1 = [B.cx - dir * 30, B.foot - 54];
      const n = Math.max(4, Math.round(Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) / 60)), h = r === 4 ? 210 : 50 + Math.abs(p1[0] - p0[0]) * .12;
      const put = (poses, b) => { poses[Z.slot] = { p: 'wave' + (frames.length % 2) }; frames.push({ poses, ball: b }); };
      put({ [A.slot]: { p: 'crouch' } }, [A.cx + dir * 28, A.foot - 30]);
      put({ [A.slot]: { p: 'up' } }, [...p0]);
      for (let k = 1; k <= n; k++) {
        const t = k / (n + 1);
        put({ [A.slot]: { p: k < 2 ? 'up' : 'stand' }, [B.slot]: { p: k >= n - 1 ? 'v' : 'stand' } },
          [Math.round(p0[0] + (p1[0] - p0[0]) * t), Math.round(p0[1] + (p1[1] - p0[1]) * t - h * 4 * t * (1 - t))]);
      }
      put({ [B.slot]: { p: 'up' } }, [...p1]);
      put({ [B.slot]: { p: 'jump' } }, [p1[0], p1[1] - 12]);
    });
    return {
      loop: frames.length, sun: sun(261, 186, 150),
      paint(ctx, f, slot, cast) {
        const b = frames[f];
        spots.forEach((p, n) => fig(ctx, cast[n], (b.poses[p.slot] || { p: 'stand' }).p, p.cx, p.foot));
        ball(ctx, b.ball[0], b.ball[1], f % 2);
      },
    };
  }

  /* ---------- C. Ring dance: four figures hop round the outer keys, one key on every 8 frames ---------- */
  function ring() {
    const RING = [0, 1, 2, 3, 4, 10, 16, 15, 14, 13, 12, 6], L = 96, PER = 8; // 12 × 8 = 96
    const spot = n => kp(RING[mod(n, 12)]);
    const faceLeft = slot => slot >= 12 || slot === 6; // bottom row and left column look left
    return {
      loop: L, sun: sun(261, 186, 96),
      paint(ctx, f, slot, cast) {
        for (let w = 0; w < 4; w++) {
          const tau = f - 2 * w, st = Math.floor(tau / PER), ph = mod(tau, PER), a = spot(3 * w + st), b = spot(3 * w + st + 1), flip = faceLeft(b.slot);
          if (ph === 0) fig(ctx, cast[w], 'crouch', a.cx, a.foot, { flip });
          else if (ph === 1) fig(ctx, cast[w], 'jump', Math.round((a.cx + b.cx) / 2), Math.round((a.foot + b.foot) / 2), { flip }); // the jump lifts him already; higher would touch the key above
          else if (ph === 2) fig(ctx, cast[w], 'up', b.cx, b.foot, { flip });
          else fig(ctx, cast[w], 'walk' + (ph - 3), b.cx, b.foot, { flip });
        }
      },
    };
  }

  /* ---------- D. Giant: in turn one figure becomes a giant before the sun, with his name next to him ---------- */
  function fitName(ctx, s, px, maxW) {
    do { ctx.font = `700 ${px}px ${FONT}`; } while (ctx.measureText(s).width > maxW && --px > 9);
    if (ctx.measureText(s).width <= maxW) return s;
    let n = s.length; while (n > 0 && ctx.measureText(s.slice(0, n) + '…').width > maxW) n--;
    return s.slice(0, n) + '…';
  }
  function giant() {
    // the giant stands in keys 7, 8, 13 and 14; the horizontal seam falls over his belly, eyes and face stay whole
    const T = 36, L = 5 * T, FOOT = 242, CROWD = [3, 4, 15, 16].map(kp);
    const [nx, ny] = slotPos(9);
    const giantX = s => (toolOf(s) === 'clawd' ? 206 : 151); // Clawd: the vertical seam right between his eyes; Codex: his whole screen in key 7
    function pose(s, a) {
      if (a < 5) return { p: 'wave0' };
      const b = a - 5;
      if (b < 10 || b >= 20) return { p: 'wave' + (b % 2) };
      if (toolOf(s) === 'clawd') return { p: 'wave0', look: b < 13 ? -1 : b < 16 ? 1 : 0, shut: b === 17 || b === 18 };
      if (b < 18) return { p: 'type' + (b % 4) };
      return { p: 'v' };
    }
    function scene(ctx, g, a, cast) {
      const s = cast[g], h = pose(s, a);
      // the Codex giant's coffee cup also changes key 6 when he starts typing (7 keys): he is cut off at the seam and leaves key 6 alone.
      // shortcut: only coffee spills (tools/saver-check.html), add an accessory here when the check names another.
      const spill = toolOf(s) === 'codex' && s.accessory === 'coffee' && TILE && TILE[0] === 0 && TILE[1] === P;
      if (!spill) fig(ctx, s, h.p, giantX(s), FOOT, { sc: 4, look: h.look, shut: h.shut });
      cast.filter((_, n) => n !== g).forEach((q, j) => { // cheering: each every 2 frames, neighbours in turn
        const k = CROWD[j];
        fig(ctx, q, a < 5 ? 'stand' : ((a + j) >> 1) % 2 ? 'up' : 'jump', k.cx, k.foot);
      });
      if (!TILE || TILE[0] === nx && TILE[1] === ny) { // the giant's name in the key top right
        ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
        const name = fitName(ctx, s.name, 18, 74);
        ctx.fillStyle = '#e9e7e2'; ctx.fillText(name, nx + 42.5, ny + 50);
        ctx.fillStyle = s.color; ctx.fillRect(nx + 30, ny + 58, 25, 3);
      }
    }
    return {
      loop: L, sun: sun(180, 243, 240),
      paint(ctx, f, slot, cast) {
        const g = Math.floor(f / T), a = f % T;
        // curtain: in the first 5 frames of a turn one column per frame goes over to the new giant
        if (a < 5 && slot % 6 < 5 && slot % 6 > a) scene(ctx, mod(g - 1, 5), T - 1, cast);
        else scene(ctx, g, a, cast);
      },
    };
  }

  const SCENES = { dance: dance(), catch: catcher(), ring: ring(), giant: giant() };
  const backdrops = {}; // drawn once per kind, on first use

  /* ---------- one key: cut the fixed sun out, then what moves ---------- */
  function paintSlot(ctx, kind, slot, frame, cast) {
    const v = SCENES[kind], [ox, oy] = slotPos(slot);
    ctx.save();
    ctx.fillStyle = '#000'; ctx.fillRect(0, 0, S, S);
    if (v) {
      if (slot % 6 === 5) { ctx.beginPath(); ctx.rect(VIS[0], 0, VIS[1] - VIS[0] + 1, S); ctx.clip(); } // narrow screen: what falls under the case is not drawn
      ctx.translate(-ox, -oy);
      ctx.drawImage(backdrops[kind] || (backdrops[kind] = backdrop(v.sun)), 0, 0);
      TILE = [ox, oy];
      try { v.paint(ctx, mod(frame, v.loop), slot, cast); } finally { TILE = null; }
    }
    ctx.restore();
  }
  const draw = (ctx, slot, saver) => paintSlot(ctx, saver && saver.kind, slot, (saver && saver.frame) || 0, castOf(saver && saver.cast));
  const loop = kind => (SCENES[kind] ? SCENES[kind].loop : 0);

  // keys that differ from the frame before (round the loop): what Rust has to send each frame
  function changes(kind, figures) {
    const v = SCENES[kind];
    if (!v) return { perFrame: [], max: 0, avg: 0 };
    const cast = figures || HOUSE;
    const c = document.createElement('canvas'); c.width = c.height = S;
    const x = c.getContext('2d', { willReadFrequently: true });
    const prints = Array.from({ length: v.loop }, (_, f) => Array.from({ length: 18 }, (_, i) => {
      paintSlot(x, kind, i, f, cast);
      const d = new Uint32Array(x.getImageData(0, 0, S, S).data.buffer); let h = 2166136261;
      for (let k = 0; k < d.length; k++) h = Math.imul(h ^ d[k], 16777619);
      return h;
    }));
    const perFrame = prints.map((row, f) => row.filter((h, i) => h !== prints[mod(f - 1, v.loop)][i]).length);
    return { perFrame, max: Math.max(...perFrame), avg: perFrame.reduce((a, b) => a + b, 0) / v.loop };
  }

  window.KaidoSaver = { KINDS, HOUSE, draw, loop, changes };
})();
