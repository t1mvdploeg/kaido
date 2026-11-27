/* The Codex robot as pixel art for Kaido: blue cloud head with a screen face (>_), small round body.
   Grid: blocks of 3×3 screen pixels, same language as Clawd. Head 13 blocks wide (column 0..12, middle 6),
   row 0..8 head, 9..10 body, 11 legs; accessories go up to row -2. The outline goes around everything. */
(() => {
  const P = 3, OUT = '#07070a';
  const R = {
    b: '#4a6cf7', h: '#8ea6ff', d: '#2f47c2', v: '#121834', g: '#8ff0ff', t: '#4fb4d0', o: OUT,
    w: '#f6f3ec', W: '#c9c5d3', y: '#f5c542', k: '#2c2f3d', G: '#4fb35f', s: '#c9d3e8',
  };
  const HEAD = [
    '.hhb.hbb.hbb.',
    'hhbbbbbbbbbbd',
    'hbbbbbbbbbbbd',
    'hbbvvvvvvvbbd',
    'hbvvvvvvvvvbd',
    '.bvvvvvvvvvd.', // notch at the side: the cloud bumps
    'hbvvvvvvvvvdd',
    'bbbvvvvvvvbdd',
    '.dbbbbbbbbdd.',
  ];
  // face on the screen: left box column 3..5, right 7..9, row 4..6
  const FACE = {
    prompt: [[3, 4], [4, 4], [4, 5], [5, 5], [3, 6], [4, 6]], // > (he types the rest, see TYPING)
    happy: [[3, 5], [4, 4], [5, 5], [7, 5], [8, 4], [9, 5]], // ^ ^
    closed: [[3, 5], [4, 6], [5, 5], [7, 5], [8, 6], [9, 5]], // ‿ ‿
    wink: [[3, 5], [4, 4], [5, 5], [7, 5], [8, 5], [9, 5]], // ^ -
  };
  // busy types in his own screen: >_ , >l_ , >l l , > (enter) ; t = typed character (1×2), c = cursor
  const TYPING = [
    { c: [[7, 6], [8, 6]] },
    { t: [[7, 5], [7, 6]], c: [[9, 6], [10, 6]] },
    { t: [[7, 5], [7, 6], [9, 5], [9, 6]] },
    {},
  ];
  // walk/sit/wave are for the figure that walks loose over the taskbar (walk goes right; the app mirrors for left)
  const FRAMES = { waiting: 6, busy: 4, done: 4, walk: 6, sit: 4, wave: 4 };
  // walk: step, close, float (1 px higher, one leg up), other step, close, float. far = farthest leg (dark), near = nearest (light)
  const STEP = [
    { far: [3, 4], near: [8, 9], arm: 1 }, { far: [4, 5], near: [7, 8], arm: 0 }, { near: [6, 7], arm: 0, up: 1 },
    { far: [8, 9], near: [3, 4], arm: -1 }, { far: [7, 8], near: [4, 5], arm: 0 }, { far: [6, 7], arm: 0, up: 1 },
  ];
  const HOP = [0, 1, 0, 1, 0, 0]; // waiting: two hops and then just waving for a moment

  const tmp = document.createElement('canvas').getContext('2d');
  function rgb(c) {
    tmp.fillStyle = '#000'; tmp.fillStyle = c; const s = tmp.fillStyle;
    return s[0] === '#' ? [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16)) : s.match(/[\d.]+/g).slice(0, 3).map(Number);
  }
  const mix = (a, b, t) => `rgb(${a.map((v, i) => Math.round(v + (b[i] - v) * t))})`;

  // accessories: draw(lay, state, frame) lays down rows with a = colour, l = lighter, A = darker, L = very dark.
  // loose = dark edge where the accessory lies on the robot, so that a blue accessory also stands out from the blue head.
  // The order decides which project gets which accessory: do not reorder.
  const ACC = {
    chefhat: { loose: true, draw: z => z(2, -2, ['.www.wwW.', 'wwwwwwwwW', '.wWwwwwW.', '.aaaaaaa.']) },
    cap: { loose: true, draw: z => z(1, -1, ['...laaaa......', '.laaaaaaaa....', 'aaaaaaaaaaAAAA']) },
    headphones: { draw: z => z(-1, -1, ['...laaaaaaaa...', '..aa.......aa..', '.a...........a.', '.a...........a.', 'lk...........kl', 'ak...........ka', 'Ak...........kA']) },
    crown: { loose: true, draw: (z, t, f) => z(3, -2, [f && t === 'waiting' ? 'w..l..w' : 'l..l..l', 'aa.a.aa', 'aaawaaa', 'AAAAAAA']) },
    vikinghelmet: { loose: true, draw: z => z(-1, -2, ['W.....laa.....W', 'ww...laaaa...ww', '.ww.laaaaaa.ww.', '..AAyAAyAAyAA..']) },
    bow: { loose: true, draw: z => z(8, -1, ['la.la', 'aaAaa', 'aA.Aa']) },
    glasses: { draw: z => z(1, 3, ['.aaaaaaaaa.', 'aa...a...aa', '.a...a...a.', '.a...a...a.', '.aaaaaaaaa.']) },
    sunglasses: { draw: z => z(1, 4, ['aaaaaaaaaaa', '.awLLawLLa.', '..aaa.aaa..']) },
    scarf: { loose: true, draw: (z, t, f) => z(0, 8, ['.aalaalaalaa.', '..AaaaaaaaA..', ...((t === 'waiting' || t === 'walk') && f ? ['..al.', '.la..'] : ['...al', '...la'])]) },
    flower: { loose: true, draw: z => z(0, -2, ['.lal.', 'aayaa', '.aAa.', '..GG.']) },
    antenna: { draw: (z, t, f) => z(5, -2, t === 'waiting' && f ? ['lww', 'wwl', '.k.', 'kkk'] : ['laa', 'aaA', '.k.', 'kkk']) },
    partyhat: { loose: true, draw: z => z(3, -2, ['...w...', '..ala..', '.aayaa.', 'alaaala']) },
    beanie: { loose: true, draw: z => z(1, -2, ['....www....', '..laaaaaA..', '.laaaaaaaA.', 'lAlAlAlAlAl']) },
    coffee: { draw: (z, t, f) => {
      z(-2, 7, f ? ['s.', '.s'] : ['.s', 's.']); // steam
      z(-1, 9, ['ww', 'll', 'aA']);
      z(1, 10, ['b']); // little hand around the cup
    } },
  };

  function build(state, frame, accessory, color) {
    const cell = new Map(), acc = new Set();
    let pal = R;
    const set = (c, r, col, isAcc) => { const k = c + ',' + r; cell.set(k, col); if (isAcc) acc.add(k); else acc.delete(k); };
    const lay = isAcc => (c0, r0, rows) => rows.forEach((row, i) => [...row].forEach((ch, j) => {
      if (ch !== '.') set(c0 + j, r0 + i, pal[ch] || R[ch], isAcc);
    }));
    const robot = lay(false);

    robot(0, 0, HEAD);
    robot(3, 9, ['hbbbbbd', '.bbbbd.']);
    set(4, 9, R.g); set(6, 9, R.g); set(7, 9, R.g); // >- on the chest, at this size ' -
    const step = state === 'walk' && STEP[frame];
    if (step) { // feet alternate; farthest leg first, nearest on top
      for (const c of step.far || []) set(c, 11, R.d);
      for (const c of step.near || []) set(c, 11, R.b);
    } else if (state !== 'sit') robot(4, 11, ['bd.bd']);
    const face = state === 'waiting' ? (frame === 4 ? 'wink' : 'happy') : state === 'wave' ? 'happy' : state === 'done' ? 'closed' : 'prompt';
    // when walking he looks to the right: the face shifts one block
    for (const [c, r] of FACE[face]) set(c + (step ? 1 : 0), r, R.g);
    if (step) { set(8, 6, R.g); set(9, 6, R.g); }
    if (state === 'sit' && frame < 2) { set(7, 6, R.g); set(8, 6, R.g); } // cursor blinks slowly

    const arm = [];
    if (step) { // arms swing opposite: hand forward (right) or back
      robot(2, 9, ['b']); robot(10, 9, ['d']);
      set(2 + step.arm, 10, R.h); set(10 - step.arm, 10, R.h);
    } else robot(2, 9, ['b', 'd']); // left arm hangs
    if (step) {} else if (state === 'waiting' || state === 'wave') { // waves with the right: hand alternately high and a bit lower, clear of the head
      const r0 = frame % 2 ? 6 : 5, rows = frame % 2 ? ['....h', '....h', '...b.', 'dbb..'] : ['....h', '....h', '...b.', '..b..', 'db...'];
      rows.forEach((row, i) => [...row].forEach((ch, j) => { if (ch !== '.') { set(10 + j, r0 + i, R[ch]); arm.push((10 + j) + ',' + (r0 + i)); } }));
    } else robot(10, 9, ['d', 'd']);

    if (state === 'busy') { // types >_ in his own screen; the hands tap alternately
      const tap = TYPING[frame];
      for (const [c, r] of tap.t || []) set(c, r, R.t);
      for (const [c, r] of tap.c || []) set(c, r, R.g);
      set(frame % 2 ? 10 : 2, 10, R.h);
    }
    // dark edge between the waving arm and the head behind it
    for (const k of arm) {
      const [c, r] = k.split(',').map(Number);
      for (const [dc, dr] of [[1, 0], [-1, 0], [0, -1]]) {
        const n = (c + dc) + ',' + (r + dr);
        if (r + dr <= 8 && cell.has(n) && !arm.includes(n)) cell.set(n, OUT);
      }
    }

    const a = ACC[accessory];
    if (a) {
      const k = rgb(color || '#e5534b');
      pal = { ...R, a: mix(k, k, 0), l: mix(k, [255, 255, 255], .45), A: mix(k, [0, 0, 0], .38), L: mix(k, [0, 0, 0], .62) };
      const before = new Set(cell.keys());
      a.draw(lay(true), state, frame % 2);
      if (a.loose) for (const k2 of acc) {
        const [c, r] = k2.split(',').map(Number);
        for (const [dc, dr] of [[0, 1], [-1, 0], [1, 0]]) {
          const n = (c + dc) + ',' + (r + dr);
          if (before.has(n) && !acc.has(n) && cell.get(n) !== R.v && cell.get(n) !== R.g) cell.set(n, OUT);
        }
      }
    }
    // done, frame 2 and 3: breathing out. Everything above the body sinks one block, like Clawd slumps too.
    if (state === 'done' && frame >= 2) {
      const breath = new Map([...cell].filter(([k]) => +k.split(',')[1] >= 10));
      for (const [k, col] of cell) { const [c, r] = k.split(',').map(Number); if (r <= 9) breath.set(c + ',' + (r + 1), col); }
      return breath;
    }
    // sit: everything sinks one block, the legs stick out sideways as feet
    if (state === 'sit') {
      const sit = new Map();
      for (const [k, col] of cell) { const [c, r] = k.split(',').map(Number); sit.set(c + ',' + (r + 1), col); }
      for (const c of [3, 9]) sit.set(c + ',11', R.h);
      return sit;
    }
    return cell;
  }

  function draw(ctx, cx, footY, { state = 'busy', frame = 0, accessory, color } = {}) {
    if (!FRAMES[state]) state = 'busy';
    frame = ((frame % FRAMES[state]) + FRAMES[state]) % FRAMES[state];
    const cell = build(state, frame, accessory, color);
    const lift = state === 'waiting' ? HOP[frame] * P : state === 'walk' ? (STEP[frame].up || 0) * 2 : 0;
    const x0 = Math.round(cx - 6.5 * P), y0 = footY - 12 * P - lift;
    ctx.fillStyle = OUT;
    for (const k of cell.keys()) {
      const [c, r] = k.split(',').map(Number);
      for (const [dc, dr] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        if (!cell.has((c + dc) + ',' + (r + dr))) ctx.fillRect(x0 + (c + dc) * P, y0 + (r + dr) * P, P, P);
      }
    }
    for (const [k, col] of cell) {
      const [c, r] = k.split(',').map(Number);
      ctx.fillStyle = col; ctx.fillRect(x0 + c * P, y0 + r * P, P, P);
    }
    if (state === 'done') drawZz(ctx, Math.round(cx + 24), footY - 27, frame); // top right next to the head
  }

  // zz floating up (done), 4 frames. (x, y) = bottom left of a box of 16×22 px.
  // Two little Z's of 4×4 blocks of 2 px run diagonally up, two frames apart, and fade at the top.
  const Z = ['1111', '0010', '0100', '1111'];
  const ZZ_COLOR = ['#5d7a6a', '#a7c4b3', '#a7c4b3', '#5d7a6a'];
  function drawZz(ctx, x, y, frame = 0) {
    for (const phase of [frame % 4, (frame + 2) % 4]) {
      const zx = x + phase * 2, zy = y - 8 - phase * 4, on = (r, c) => Z[r] && Z[r][c] === '1';
      ctx.fillStyle = OUT;
      for (let r = -1; r <= 4; r++) for (let c = -1; c <= 4; c++)
        if (!on(r, c) && (on(r - 1, c) || on(r + 1, c) || on(r, c - 1) || on(r, c + 1))) ctx.fillRect(zx + c * 2, zy + r * 2, 2, 2);
      ctx.fillStyle = ZZ_COLOR[phase];
      for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) if (on(r, c)) ctx.fillRect(zx + c * 2, zy + r * 2, 2, 2);
    }
  }

  window.KaidoFigures = window.KaidoFigures || {};
  // width: column -2..14 plus outline (mug on the left, headphones and waving hand on the right);
  // height: row -2..11 plus outline at the top, plus 3 px jump (the outline at the bottom falls on the horizon; zz falls outside, top right)
  // frames: loop length per state; the deck shows about 3 frames per second
  window.KaidoFigures.codex = { draw, drawZz, frames: FRAMES, width: 57, height: 48, accessories: Object.keys(ACC) };
})();
