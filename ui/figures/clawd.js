/* Clawd, the orange critter from the Claude Code start screen, as pixel art for Kaido.
   Grid: blocks of 3×3 screen pixels. Clawd is 18 blocks wide and 10 high
   (18×5 characters of 3×6 in the terminal, here each character split into two rows). */
(() => {
  const P = 3;
  const BODY = '#d97757', EYE = '#1a1210', OUT = '#07070a';
  const FIX = { w: '#f6f3ec', c: '#c9c4bb', k: '#15151b', h: '#59607a', y: '#f5c542', g: '#4fb35f', o: BODY, e: EYE };

  // poses: rows from top to bottom; ey = top row of the eyes, look = [dx, dy] of the eyes,
  // closed = eyes closed, rh = top row of the coffee mug, lift = jump in px, extra = loose cells above the head,
  // key = keyboard with this key pressed (-1: none), hat = hats float this many rows off the head
  const HEAD = '...############...', BAND = '.################.', LEGS = '....#.#....#.#....';
  const TYPE_L = [HEAD, HEAD, HEAD, '...##############.', '...##############.', '.##############...', '.##############...', HEAD, LEGS, LEGS];
  const TYPE_R = [HEAD, HEAD, HEAD, '.##############...', '.##############...', '...##############.', '...##############.', HEAD, LEGS, LEGS];
  const STAND = [HEAD, HEAD, HEAD, HEAD, BAND, BAND, HEAD, HEAD, LEGS, LEGS];
  const CROUCH = [HEAD, HEAD, HEAD, HEAD, HEAD, BAND, BAND, HEAD, LEGS];
  const ARMS_V = ['#..############..#', '#..############..#', '.#.############.#.', '..##############..', '..##############..', '..##############..', HEAD, HEAD];
  const ARMS_UP = ['.#.############.#.', '.#.############.#.', '.#.############.#.', '.#.############.#.', BAND, '..##############..', HEAD, HEAD];
  const UP = [[1, -1], [16, -1]];
  const L = { ey: 2, look: [1, 0], rh: 2, key: 1 }, R = { ey: 2, look: [1, 0], rh: 4, key: 15 };
  const POSES = {
    busy: [ // types left, right, left, right and then briefly looks up from his work
      { rows: TYPE_L, ...L }, { rows: TYPE_R, ...R }, { rows: TYPE_L, ...L, key: 2 }, { rows: TYPE_R, ...R, key: 14 },
      { rows: STAND, ey: 2, look: [0, -1], rh: 3, key: -1 }, { rows: STAND, ey: 2, look: [-1, -1], rh: 3, key: -1 },
    ],
    waiting: [ // run-up, jump, highest point, landing (hat still floats a moment), arms slanted and straight up
      { rows: CROUCH, ey: 2, look: [0, 1], rh: 4 },
      { rows: [...ARMS_UP, LEGS, LEGS], ey: 2, look: [0, 0], rh: -1, lift: 3, extra: UP },
      { rows: [...ARMS_V, LEGS], ey: 2, look: [0, 0], rh: 0, lift: 6 },
      { rows: [HEAD, HEAD, HEAD, HEAD, HEAD, '##################', BAND, HEAD, LEGS], ey: 2, look: [0, 1], rh: 4, hat: -1 },
      { rows: [...ARMS_V, LEGS, LEGS], ey: 2, look: [0, 0], rh: 0 },
      { rows: [...ARMS_UP, LEGS, LEGS], ey: 2, look: [0, 0], rh: -1, extra: UP },
    ],
    done: [ // slumped on his legs, eyes closed; breathes in and out very slowly
      ...Array(3).fill({ rows: CROUCH, ey: 2, closed: true, rh: 4 }),
      ...Array(3).fill({ rows: [HEAD, HEAD, HEAD, HEAD, BAND, BAND, HEAD, LEGS], ey: 2, closed: true, rh: 3 }),
    ],
    // for the desktop (transparent, without zz or keyboard):
    walk: [ // trot to the right: legs alternate, arms swing opposite, body bobs up on every step
      { rows: [...TYPE_L.slice(0, 8), LEGS, '....#......#......'], ey: 2, look: [1, 0], rh: 2 },
      { rows: [...TYPE_L.slice(0, 8), '....#..#...#..#...', '....#......#......'], ey: 2, look: [1, 0], rh: 2, lift: 2 },
      { rows: [...STAND.slice(0, 8), LEGS, LEGS], ey: 2, look: [1, 0], rh: 3 },
      { rows: [...TYPE_R.slice(0, 8), LEGS, '......#......#....'], ey: 2, look: [1, 0], rh: 4 },
      { rows: [...TYPE_R.slice(0, 8), '.....##.....##....', '......#......#....'], ey: 2, look: [1, 0], rh: 4, lift: 2 },
      { rows: [...STAND.slice(0, 8), LEGS, LEGS], ey: 2, look: [1, 0], rh: 3 },
    ],
    sit: [ // sits on his legs and calmly looks left and right
      { rows: CROUCH, ey: 2, look: [-1, 0], rh: 4 }, { rows: CROUCH, ey: 2, look: [-1, 0], rh: 4 },
      { rows: CROUCH, ey: 2, look: [1, 0], rh: 4 }, { rows: CROUCH, ey: 2, look: [1, 0], rh: 4 },
    ],
    wave: [ // stands and waves his right arm at the viewer
      ...Array(2).fill([
        { rows: ['...############..#', '...############..#', '...############.#.', '...#############..', '.###############..', '.###############..', HEAD, HEAD, LEGS, LEGS], ey: 2, look: [0, 0], rh: 0 },
        { rows: ['...############.#.', '...############.#.', '...############.#.', '...############.#.', BAND, '.###############..', HEAD, HEAD, LEGS, LEGS], ey: 2, look: [0, 0], rh: -1, extra: [[16, -1]] },
      ]).flat(),
    ],
  };
  const FRAMES = Object.fromEntries(Object.entries(POSES).map(([k, v]) => [k, v.length]));

  // accessories: x = left column, y = row relative to the anchor (top = top of head, eye = ey, hand = rh).
  // a = colour, l = lighter, d = darker; fixed tints in FIX. alt = every odd frame for busy and waiting.
  // The order decides which project gets which accessory: do not reorder.
  const ACC = {
    chefhat: { x: 4, y: -4, rows: ['.ww.ww.ww.', 'wwwwwwwwww', '.wcwwwwcw.', '.aaaaaaaa.'] },
    cap: { x: 3, y: -3, rows: ['.....dd........', '...laaaaa......', '..laaaaaaa.....', 'aaaaaaaaaaaaddd'] },
    headphones: { x: 2, y: -2, rows: ['...aaaaaaaa...', '..a........a..', '.a..........a.', 'la..........al', 'aa..........aa', 'dd..........dd'] },
    crown: { x: 5, y: -3, rows: ['y..yy..y', 'yy.yy.yy', 'awaaaawa'], alt: ['w..yy..y', 'yy.yy.yy', 'awaaaawa'] },
    vikinghelmet: { x: 1, y: -3, rows: ['w..............w', 'ww....laaa....ww', '.ww.laaaaaaa.ww.', '..dddyddddyddd..'] },
    bow: { x: 9, y: -2, rows: ['la...la', 'aaadaaa', 'aa...aa'] },
    glasses: { anchor: 'eye', fixed: true, x: 3, y: -1, rows: ['.aaa....aaa.', 'aa.aaaaaa.aa', '.a.a....a.a.', '.aaa....aaa.'] },
    sunglasses: { anchor: 'eye', x: 3, y: -1, doneDy: -3, rows: ['aaaaaaaaaaaa', '.khkkaakhkk.', '..kkk..kkk..'] },
    scarf: { anchor: 'eye', x: 3, y: 2, rows: ['aallaallaall', 'llaallaallaa', '.........aa.', '.........l.l'],
      alt: ['aallaallaall', 'llaallaallaa', '..........aa', '..........l.l'] },
    flower: { x: 10, y: -4, rows: ['.lla.', 'layal', '.aaa.', '..gg.'] },
    antenna: { x: 3, y: -4, rows: ['la........la', 'aa........aa', '..d......d..', '...d....d...'],
      alt: ['ww........ww', 'ww........ww', '..d......d..', '...d....d...'] },
    partyhat: { x: 5, y: -4, rows: ['...ww...', '..laaa..', '.layaaa.', 'laaaayaa'],
      alt: ['....ww..', '..laaa..', '.laaaya.', 'layaaaaa'] },
    beanie: { x: 3, y: -4, rows: ['.....ww.....', '...lawwaaa..', '..laaaaaaa..', '.laaaaaaaaa.', 'dldldldldldl'] },
    coffee: { anchor: 'hand', x: 14, y: -3, rows: ['.c..', '..c.', '.c..', 'wkw.', 'aaad', 'aaad', 'ddd.'],
      alt: ['..c.', '.c..', '..c.', 'wkw.', 'aaad', 'aaad', 'ddd.'],
      doneRows: ['....', '....', '....', 'wkw.', 'aaad', 'aaad', 'ddd.'] }, // coffee gone cold, no steam through the zz
  };

  const parse = (ctx, color) => { // let the canvas turn any css colour into #rrggbb
    const old = ctx.fillStyle; ctx.fillStyle = color; const v = ctx.fillStyle; ctx.fillStyle = old;
    return /^#[0-9a-f]{6}$/i.test(v) ? [1, 3, 5].map(i => parseInt(v.slice(i, i + 2), 16)) : [229, 83, 75];
  };
  const tint = (rgb, t) => `rgb(${rgb.map(v => Math.round(t > 0 ? v + (255 - v) * t : v * (1 + t))).join(',')})`;

  function draw(ctx, cx, footY, { state = 'busy', frame = 0, accessory, color = '#e5534b' } = {}) {
    const poses = POSES[state] || POSES.busy, pose = poses[((frame % poses.length) + poses.length) % poses.length];
    const acc = ACC[accessory];
    const cells = new Map(), put = (x, y, c) => cells.set(x + ',' + y, c);
    pose.rows.forEach((row, y) => [...row].forEach((ch, x) => { if (ch === '#') put(x, y, BODY); }));
    for (const [x, y] of pose.extra || []) put(x, y, BODY);
    const { ey } = pose;
    if (pose.closed) for (const x of [4, 5, 12, 13]) put(x, ey + 1, EYE);
    else { const [dx, dy] = acc && acc.fixed ? [0, 0] : pose.look; for (const x of [5, 12]) { put(x + dx, ey + dy, EYE); put(x + dx, ey + dy + 1, EYE); } }
    if (pose.key !== undefined) for (let x = 1; x <= 16; x++) // keyboard in front of his belly; the key under the typing arm lights up
      put(x, 7, x === pose.key || x === pose.key + 1 ? FIX.w : x % 2 ? FIX.h : FIX.c);
    if (acc) {
      let rgb = parse(ctx, color);
      // too close to his orange (red, orange): darker, or glasses or a scarf disappear into his body
      if (Math.hypot(rgb[0] - 217, rgb[1] - 119, rgb[2] - 87) < 70) rgb = rgb.map(v => Math.round(v * .6));
      const pal = { ...FIX, a: tint(rgb, 0), l: tint(rgb, .45), d: tint(rgb, -.35) };
      const rows = state === 'done' ? acc.doneRows || acc.rows : acc.alt && frame % 2 ? acc.alt : acc.rows;
      const y0 = acc.y + (acc.anchor === 'eye' ? ey : acc.anchor === 'hand' ? pose.rh : pose.hat || 0) + (state === 'done' && acc.doneDy || 0);
      rows.forEach((row, i) => [...row].forEach((ch, j) => { if (ch !== '.') put(acc.x + j, y0 + i, pal[ch]); }));
    }
    const ox = Math.round(cx - 9 * P), oy = footY - pose.rows.length * P - (pose.lift || 0);
    // dark outline around the whole, so he stands out from the glow
    ctx.fillStyle = OUT;
    const outline = new Set();
    for (const k of cells.keys()) {
      const [x, y] = k.split(',').map(Number);
      for (const [nx, ny] of [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]]) if (!cells.has(nx + ',' + ny)) outline.add(nx + ',' + ny);
    }
    for (const k of outline) { const [x, y] = k.split(',').map(Number); ctx.fillRect(ox + x * P, oy + y * P, P, P); }
    for (const [k, c] of cells) { const [x, y] = k.split(',').map(Number); ctx.fillStyle = c; ctx.fillRect(ox + x * P, oy + y * P, P, P); }
    if (state === 'done') drawZz(ctx, Math.round(cx + 21), footY - 22, frame);
  }

  // rising "zz": small z, middle and large appear one after another diagonally up and only fade once they are 'up'.
  // (x, y) = bottom left of the small z; the whole is 19 wide and 26 high (incl. outline). Loop of 6 frames.
  const Z4 = ['1111', '0010', '0100', '1111'], Z5 = ['11111', '00010', '00100', '01000', '11111'];
  const ZZ = [{ g: Z4, s: 1, x: 0, y: 0, from: 0 }, { g: Z4, s: 2, x: 4, y: -6, from: 1 }, { g: Z5, s: 2, x: 9, y: -14, from: 2 }];
  function drawZz(ctx, x, y, frame) {
    const t = ((frame % 6) + 6) % 6;
    for (const z of ZZ) {
      const age = t - z.from; if (age < 0 || age > 2) continue;
      const n = z.g.length, x0 = x + z.x, y0 = y + z.y - n * z.s - age; // rises 1 px per frame
      for (const fill of [OUT, age === 2 ? '#6f8a7b' : '#a7c4b3']) {
        ctx.fillStyle = fill;
        z.g.forEach((row, r) => [...row].forEach((ch, c) => {
          if (ch === '1') fill === OUT ? ctx.fillRect(x0 + c * z.s - 1, y0 + r * z.s - 1, z.s + 2, z.s + 2) : ctx.fillRect(x0 + c * z.s, y0 + r * z.s, z.s, z.s);
        }));
      }
    }
  }

  window.KaidoFigures = window.KaidoFigures || {};
  // width: column -1..18 incl. outline (arms when waiting, the cap's brim and the mug's handle stick out);
  // height: up to 15 px accessory + body + jump, never more than 48 px above the feet (zz falls outside, top right)
  // frames: loop length per state; the deck shows about 3 frames per second
  window.KaidoFigures.clawd = { draw, drawZz, frames: FRAMES, width: 60, height: 48, accessories: Object.keys(ACC) };
})();
