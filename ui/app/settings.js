/* Settings, the new style: General, Deck, Asks, Limits, Sidekicks and About.
   Registers KaidoApp.views.settings = { mount(el), update(state, settings) }, mounted in #view-settings.
   Groups carry data-cat (the shell shows one category at a time); class "aside" is the right column, "wide" spans both.
   Every change saves the whole SettingsIn at once; the markup is built once and update() only syncs values. */
(function () {
  const K = window.KaidoApp;
  if (!K) return;
  const P = K.parts, esc = P.esc, R = window.KaidoRender, PD = window.KaidoPetsDraw, STRIP = window.KaidoStrip;

  // SettingsIn: SettingsView without autostart plus api_key: null keeps, '' removes (the view only has api_key_hint)
  const UNIT = { ask_wait_s: ' s', limit_warning_percent: '%', brightness: '%' };
  const SAVERS = [{ id: 'shuffle', name: 'Shuffle' }, ...window.KaidoSaver.KINDS];
  const SEAMS = [56, 60, 64, 68, 72]; // measured on a photo (11 nov): about 65 px. The pattern repeats every 34 px of seam, so these five stay distinct
  const PET_SIZES = [[4, 'Small'], [6, 'Medium'], [8, 'Large']]; // screen pixels per deck block
  const THEMES = [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']];
  const HK_NOTE = 'Brings the session that waits longest to the front.';
  const VERSION_FALLBACK = '0.1.0'; // src-tauri/tauri.conf.json, for the browser demo
  const DECK_MODEL = 'Mirabox HSV293S';
  const SAMPLE = { project: 'harbor-tool', tool: 'Bash', text: 'Install electron-builder', command: 'npm install --save-dev electron-builder' };
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // static markup only: every text that comes from Rust goes in with textContent
  const set = (label, sub, ctl, cls = '', attrs = '') => `<div class="set ${cls}"${attrs}><div class="lb"><b>${label}</b>${sub ? `<small>${sub}</small>` : ''}</div><div class="ctl">${ctl}</div><p class="err" role="alert" hidden></p></div>`;
  const sw = (k, label) => `<button class="sw" role="switch" aria-checked="false" data-k="${k}" aria-label="${label}"></button>`;
  const range = (k, min, max, label) => `<span class="rng"><input type="range" min="${min}" max="${max}" step="5" data-k="${k}" aria-label="${label}"><output data-o="${k}"></output></span>`;
  const seg = (attr, items, label) => `<div class="seg" role="group" aria-label="${label}">${items.map(([v, name]) => `<button data-${attr}="${esc(v)}" aria-pressed="false">${esc(name)}</button>`).join('')}</div>`;
  const sh = (title, r = '') => `<div class="sh"><span>${title}</span>${r ? `<span class="r">${r}</span>` : ''}</div>`;
  // one block per group: head, list, note; cls "aside" / "wide" place it in the grid of the page
  const blk = (cat, id, title, rows, note = '', cls = '') => `<section class="ss ${cls}" data-cat="${cat}"${id ? ` id="${id}"` : ''}>${sh(title)}<div class="list">${rows}</div>${note ? `<p class="gnote">${note}</p>` : ''}</section>`;
  const mac = K.platform === 'mac', OS = mac ? 'macOS' : 'Windows';
  const kbd3 = mac ? '<kbd>⌃</kbd><kbd>⌥</kbd><kbd>K</kbd>' : '<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>K</kbd>';

  const MARKUP = [
    blk('general', 'set-appearance', 'Appearance',
      set('Theme', `System follows the light or dark mode of ${OS}, and changes along with it.`, seg('th', THEMES, 'Theme'))),
    blk('general', 'set-windows', OS,
      set(mac ? 'Start Kaido at login' : 'Start Kaido with Windows', '', `<button class="sw" role="switch" aria-checked="false" data-act="autostart" aria-label="${mac ? 'Start Kaido at login' : 'Start Kaido with Windows'}"></button>`) +
      set(`Shortcut ${kbd3}`, `<span class="hk-note">${HK_NOTE}</span>`, sw('hotkey', mac ? 'Shortcut ⌃⌥K' : 'Shortcut Ctrl+Alt+K'), '', ' data-row="hotkey"')),
    blk('general', 'set-alerts', 'Sound',
      set('Chime when a session waits for you', 'Plays once per question.', `<button class="btn" data-act="test"><i class="ic">&#xE767;</i>Test</button>${sw('sound', 'Chime when a session waits for you')}`)),
    // right column: what the shortcut brings to the front
    `<section class="ss aside" data-cat="general">${sh(`${kbd3} brings to the front`, 'waits longest')}<div class="list" id="set-next"></div>
      <p class="cap2">If another app already uses the shortcut, the row says so: "Taken by another app: close it or switch this off."</p></section>`,

    blk('deck', 'set-deck', 'Deck',
      set('Deck brightness', '', range('brightness', 10, 100, 'Deck brightness')) +
      set('Screensaver after', 'Only when every session is done and you have not pressed anything.',
        `<span class="step"><button class="btn icon" data-step="-5" aria-label="Screensaver 5 minutes sooner">−</button><output data-o="screensaver_min" aria-live="polite"></output><button class="btn icon" data-step="5" aria-label="Screensaver 5 minutes later">+</button></span>`) +
      set('Screensaver', '<span class="shuffle-note">A different one every time.</span>',
        `${seg('saver', SAVERS.map(s => [s.id, s.name]), 'Screensaver')}<button class="btn" data-act="saver">Show now</button>`, 'stack')),
    blk('deck', null, 'Calibration',
      set('Show seam test pattern', 'Lines across the narrow screen, to check the seams.', '<button class="sw" role="switch" aria-checked="false" data-act="seam" aria-label="Show seam test pattern"></button>') +
      set('Seam of the side display', 'The lane where the test pattern runs straight.', `${seg('seam', SEAMS.map(px => [px, px]), 'Seam of the side display in pixels')}<span class="unit">px</span>`),
      'Only needed when the lines of the test pattern do not run straight across the seams.'),

    blk('asks', 'set-questions', 'Questions from sessions',
      set('Answer questions on the deck', 'Off: questions only show in the terminal.', sw('asks_enabled', 'Answer questions on the deck')) +
      set('Wait for the deck', 'After this, the question shows in the terminal as usual.', range('ask_wait_s', 5, 30, 'Wait for the deck'), '', ' data-needs="asks"') +
      set('Anthropic API key', 'Used for the short summaries. Without a key, questions get a short built-in summary. Stays on this PC, in the app data folder.',
        `<label class="in ph grow"><i class="ic">&#xE8D7;</i><input type="password" class="keyin" autocomplete="off" spellcheck="false" aria-label="Anthropic API key"></label><button class="btn no" data-act="rmkey" hidden>Remove</button>`, 'stack') +
      set('Summarise questions with', 'The short line on the key. Haiku is faster, Sonnet writes better lines.', seg('model', [['haiku', 'Haiku'], ['sonnet', 'Sonnet']], 'Summarise questions with'), '', ' data-needs="asks"')),
    // right column: the question as the terminal shows it and as the deck makes of it
    `<section class="ss aside" data-cat="asks"><div class="blk">${sh('In the terminal', '<span data-a="ask-project"></span>')}
        <div class="cmd"><span class="tool" data-a="ask-tool"></span><code data-a="ask-cmd"></code></div></div>
      <div class="blk">${sh('On the deck', '<span data-a="ask-by"></span>')}
        <div class="keys">${[0, 1, 2].map(i => `<canvas width="85" height="85" data-key="${i}"></canvas>`).join('')}</div>
        <div class="kcap"><span>The question</span><span>Approve</span><span>Deny</span></div></div>
      <p class="cap2"><span data-o="ask_wait_s"></span></p></section>`,

    blk('limits', 'set-limits', 'Limit warning',
      set('Warn about a limit at', '', `${range('limit_warning_percent', 50, 95, 'Warn at')}${sw('limit_warning', 'Warn about a limit')}`),
      'Above this level the bar turns red and the side display shows a warning.') +
    `<section class="ss" data-cat="limits">${sh('How a bar looks', 'the line is your warning level')}<div class="list"><div class="lrow" data-a="bar-ok"></div><div class="lrow" data-a="bar-hot"></div></div></section>`,
    `<section class="ss aside" data-cat="limits">${sh('On the side display', '<span data-a="strip-by"></span>')}
      <div class="dev mid"><div class="strip">${[0, 1, 2].map(i => `<canvas width="85" height="85" data-strip="${i}"></canvas>`).join('')}</div></div>
      <p class="cap2">For a minute the whole side display; after that only the top square.</p></section>`,

    blk('sidekicks', 'set-sidekicks', 'Sidekicks',
      set(`Show Sidekicks ${mac ? 'above the Dock' : 'on the taskbar'}`, mac ? 'They walk along the left of the Dock.' : 'They walk along the left of the taskbar and hide when something runs full screen.', sw('pets', `Show Sidekicks ${mac ? 'above the Dock' : 'on the taskbar'}`)) +
      set('Sidekick size', '', seg('pscale', PET_SIZES.map(([n, name]) => [n, name]), 'Sidekick size')), '', 'wide') +
    `<section class="ss wide" data-cat="sidekicks">${sh(mac ? 'Above your Dock' : 'On your taskbar', '<span data-a="pet-size"></span>')}
      <div class="tbar"><canvas class="pets"></canvas><div class="band"><i class="w"></i><i></i><i></i><i></i><i></i><i></i><span class="clk"></span></div></div></section>`,

    `<section class="ss" data-cat="about" id="set-about"><div class="hero"><svg class="logo" viewBox="0 0 32 32" aria-hidden="true"><rect width="32" height="32" rx="9" fill="var(--brand)"/><path d="M10.75 10V22M21.25 10L16.25 16L21.25 22" fill="none" stroke="var(--brand-ink)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/></svg><div><b>Kaido</b><span>Version <span data-a="version">…</span></span></div></div>
      <div class="list">${set('Deck', '', '<span class="val"><i class="dot"></i><span data-a="deck">Not connected</span></span>') +
        set('Data folder', '', '<span class="val"><code data-a="data"></code></span>', '', ' data-a-row="data"') +
        set('Setup checklist', 'The first steps once more.', `<button class="btn" data-act="setup"><i class="ic">&#xE9D5;</i>Open</button>`, '', ' data-a-row="setup"')}</div></section>`,
    `<section class="ss aside" data-cat="about">${sh('Credits')}<div class="stagep"><div class="crew">
      <div><canvas data-crew="claude"></canvas>Clawd</div><div><canvas data-crew="codex"></canvas>The Codex robot</div></div></div>
      <p class="cap2">Built with Tauri. Pixel figures: Clawd and the Codex robot.</p></section>`,
  ].join('') + '<p class="err save-err toast" role="alert" hidden></p>';

  let el, cur = null, last = null, seen = '', dragging = null, seamOn = false, st = null, tick = 0;
  const $ = s => el.querySelector(s), $$ = s => [...el.querySelectorAll(s)];
  const out = k => el.querySelector(`[data-a="${k}"]`);

  // a command answers null, an error text, or rejects (an unknown command does): give back the error or null
  const run = (cmd, args) => K.call(cmd, args).then(r => (typeof r === 'string' ? r : null), e => String((e && e.message) || e || 'Something went wrong.'));
  const flash = (p, text) => { say(p, text, true); clearTimeout(p._t); p._t = setTimeout(() => say(p, ''), 3000); };
  const errOf = node => node.closest('.set, section').querySelector('.err');
  const say = (p, text, ok = false) => { p.textContent = text || ''; p.hidden = !text; p.classList.toggle('ok', ok); p.setAttribute('role', ok ? 'status' : 'alert'); };
  const setSw = (b, on) => { b.classList.toggle('on', !!on); b.setAttribute('aria-checked', String(!!on)); };
  const pick = (b, on) => { b.classList.toggle('on', on); b.setAttribute('aria-pressed', String(on)); };
  const fill = i => i.style.setProperty('--p', ((i.value - i.min) / (i.max - i.min) * 100) + '%');

  function sync() {
    $$('.sw[data-k]').forEach(b => setSw(b, cur[b.dataset.k]));
    setSw($('[data-act=autostart]'), cur.autostart);
    setSw($('[data-act=seam]'), seamOn);
    $$('[data-th]').forEach(b => pick(b, (cur.theme || 'system') === b.dataset.th));
    $$('[data-model]').forEach(b => pick(b, cur.summary_model === b.dataset.model));
    $$('[data-saver]').forEach(b => pick(b, cur.screensaver === b.dataset.saver));
    $('.shuffle-note').hidden = cur.screensaver !== 'shuffle';
    $$('[data-pscale]').forEach(b => pick(b, cur.pets_scale === Number(b.dataset.pscale)));
    $$('[data-seam]').forEach(b => pick(b, cur.strip_seam === Number(b.dataset.seam)));
    $$('input[type=range]').forEach(i => {
      if (i === dragging) return; // keep the thumb under the pointer
      i.value = cur[i.dataset.k]; fill(i);
      $(`.set [data-o=${i.dataset.k}]`).textContent = cur[i.dataset.k] + UNIT[i.dataset.k];
    });
    $$('[data-needs=asks]').forEach(r => { r.classList.toggle('off', !cur.asks_enabled); r.querySelectorAll('input,button').forEach(c => { c.disabled = !cur.asks_enabled; }); });
    const warn = $('[data-k=limit_warning_percent]');
    warn.disabled = !cur.limit_warning; warn.closest('.set').classList.toggle('off', !cur.limit_warning);
    $('[data-o=screensaver_min]').textContent = cur.screensaver_min + ' min';
    $('[data-step="-5"]').disabled = cur.screensaver_min <= 5;
    $('[data-step="5"]').disabled = cur.screensaver_min >= 120;
    const key = $('.keyin'), hint = cur.api_key_hint;
    key.placeholder = hint || (cur.env_key ? 'Using the key from .env' : 'Not set');
    $('[data-act=rmkey]').hidden = !hint;
    out('pet-size').textContent = (PET_SIZES.find(([n]) => n === cur.pets_scale) || PET_SIZES[1])[1];
    out('ask-by').textContent = hint || cur.env_key ? `summary by ${cur.summary_model === 'sonnet' ? 'Sonnet' : 'Haiku'}` : 'built-in summary';
    $('.aside [data-o=ask_wait_s]').textContent = `After ${cur.ask_wait_s} s without an answer on the deck, the question goes back to the terminal.`;
    paintLimits(); paintAsk(true);
  }

  function save(patch, api_key = null, wasTheme = null) {
    Object.assign(cur, patch);
    sync();
    say($('.save-err'), '');
    const { autostart, ...rest } = cur;
    K.call('save_settings', { settings: { ...rest, api_key } }).catch(e => {
      say($('.save-err'), 'Could not save: ' + String((e && e.message) || e));
      cur = { ...last }; if (wasTheme) K.applyTheme(wasTheme); sync();
    });
  }

  // screensaver_min is clamped to 1..120 by Rust; the stepper moves on multiples of 5
  const step = (v, d) => Math.min(120, Math.max(5, d > 0 ? Math.floor(v / 5) * 5 + 5 : Math.ceil(v / 5) * 5 - 5));

  function onClick(e) {
    const b = e.target.closest('button');
    if (!b || !cur || b.disabled) return;
    if (b.dataset.act === 'rmkey') return save({ api_key_hint: null }, '');
    if (b.dataset.k) return save({ [b.dataset.k]: !cur[b.dataset.k] });
    if (b.dataset.th) { const was = cur.theme || 'system'; K.applyTheme(b.dataset.th); return save({ theme: b.dataset.th }, null, was); } // the window changes at once, Rust keeps the choice
    if (b.dataset.model) return save({ summary_model: b.dataset.model });
    if (b.dataset.saver) return save({ screensaver: b.dataset.saver });
    if (b.dataset.seam) return save({ strip_seam: Number(b.dataset.seam) });
    if (b.dataset.pscale) return save({ pets_scale: Number(b.dataset.pscale) });
    if (b.dataset.step) return save({ screensaver_min: step(cur.screensaver_min, Number(b.dataset.step)) });
    const act = b.dataset.act, err = errOf(b);
    if (act === 'saver') {
      say(err, ''); b.disabled = true;
      run('screensaver_now', { kind: cur.screensaver }).then(m => { b.disabled = false; say(err, m); });
    } else if (act === 'test') {
      say(err, ''); b.disabled = true;
      run('test_sound', {}).then(m => { b.disabled = false; say(err, m); });
    } else if (act === 'autostart') {
      const want = !cur.autostart;
      say(err, ''); setSw(b, want); b.disabled = true;
      run('set_autostart', { on: want }).then(m => {
        b.disabled = false;
        if (!m) cur.autostart = want;
        say(err, m); sync(); // refused: the switch jumps back
      });
    } else if (act === 'seam') {
      const want = !seamOn;
      say(err, ''); setSw(b, want); b.disabled = true;
      run('seam_pattern', { on: want }).then(m => { b.disabled = false; if (!m) seamOn = want; say(err, m); sync(); });
    } else if (act === 'setup' && K.views.setup && K.views.setup.open) K.views.setup.open();
  }

  // ---- General: who the shortcut brings to the front (the two that wait longest) ----
  const rows = new Map();
  function paintNext() {
    const list = $('#set-next'), now = st.now_ms;
    const w = st.sessions.filter(s => s.state === 'waiting').sort((a, b) => a.since_ms - b.since_ms).slice(0, 2);
    const key = w.map(s => `${s.pid}:${s.ask ? s.ask.id : ''}`).join();
    if (list.dataset.key !== key) {
      list.dataset.key = key; rows.clear();
      list.replaceChildren(...(w.length ? w.map((s, i) => {
        const r = document.createElement('div'), cv = P.stage(s, 'q');
        r.className = 'nxt' + (i ? '' : ' first');
        r.innerHTML = '<div class="tx"><div class="l1"><span class="nm"></span><time></time></div><div class="l2"><span class="qt"></span> <code></code></div></div>';
        r.prepend(cv);
        r.querySelector('.nm').innerHTML = P.nameHtml(s);
        r.querySelector('.qt').textContent = s.ask ? s.ask.text : 'Waiting for you';
        r.querySelector('code').textContent = s.ask ? s.ask.command || '' : '';
        rows.set(s.pid, r); return r;
      }) : [Object.assign(document.createElement('p'), { className: 'none', textContent: 'Nobody waits right now.' })]));
    }
    w.forEach(s => { const r = rows.get(s.pid); if (r) { r.querySelector('time').textContent = P.ago(now - s.since_ms); r.firstChild.set(s); } });
  }

  // ---- Asks: the question as the terminal shows it, and the keys it becomes (drawn again only when the question changes) ----
  let askSig = '';
  function paintAsk(force) {
    if (!st) return;
    const s = st.sessions.filter(x => x.state === 'waiting' && x.ask).sort((a, b) => a.since_ms - b.since_ms)[0];
    const a = s ? { project: s.name || s.project, tool: s.ask.tool || '', text: s.ask.text, command: s.ask.command || '' } : SAMPLE;
    const sig = JSON.stringify(a);
    if (sig === askSig && !force) return;
    askSig = sig;
    out('ask-project').textContent = s ? a.project : 'example';
    out('ask-tool').textContent = a.tool; out('ask-cmd').textContent = a.command; out('ask-cmd').title = a.command;
    el.querySelector('.cmd').hidden = !a.command;
    const slots = [{ kind: 'asks', state: 'waiting', text: a.text }, { kind: 'control', icon: 'approve', label: 'approve', sub: '', active: true }, { kind: 'control', icon: 'deny', label: 'deny', sub: '', active: true }];
    $$('canvas[data-key]').forEach((c, i) => { const x = c.getContext('2d', { willReadFrequently: true }); x.clearRect(0, 0, 85, 85); R.drawSlot(x, slots[i], 0); });
  }

  // ---- Limits: the three bars in the head (only on this page), two sample bars, the side display ----
  let bars = null, lims = null, hot = 84;
  function paintLimits() {
    if (!st || !bars) return;
    const w = cur.limit_warning ? cur.limit_warning_percent : null;
    for (const k of Object.keys(bars)) bars[k].set(st.limits && st.limits[k], w, st.now_ms);
    const at = cur.limit_warning_percent, lo = Math.max(10, at - 19);
    hot = Math.min(100, at + 4);
    const fake = (n, pct, note) => { const b = P.limBar(n); b.set({ percent: pct, resets_ms: null }, at); b.querySelector('.rs').textContent = note; return b; };
    const ok = out('bar-ok'), bad = out('bar-hot');
    ok.replaceChildren(fake('claude_week', lo, `Under ${at}%: its own colour`));
    bad.replaceChildren(fake('claude_five', hot, `At ${at}% or more: red, and a warning on the side display`));
    out('strip-by').textContent = `Claude 5 hours at ${hot}%`;
  }
  function paintStrip() {
    if (!STRIP || !st || !cur) return;
    const five = (st.limits && st.limits.claude_five) || {}, now = st.now_ms;
    const k = STRIP.kit, w = { who: 'Claude', what: '5 hours', percent: hot, resets_ms: five.resets_ms || now + 130 * 60000 };
    // shortcut: KaidoWarning.draw keeps module state (known/since) shared with the deck, so the first-minute sign is redrawn here; keep in step with ui/deck/warning.js
    $$('canvas[data-strip]').forEach((c, i) => {
      const x = c.getContext('2d'); x.clearRect(0, 0, 85, 85);
      if (i === 0) {
        k.sky(x, k.softSun('waiting', 0, 42.5, 54, 38));
        k.mask(x, ['1111111', '1110111', '1110111', '1110111', '1111111', '1110111', '1111111', '0110000', '0100000'], 28, 14, '#fff4e2', 4);
        k.text(x, 'LIMIT', 42.5, 74, '#ffc85a', 16, 700);
      } else if (i === 1) {
        k.sky(x, null);
        k.text(x, w.who, 6, 15, '#e9e7e2', 13, 700, 'left'); k.text(x, w.what, 79, 15, '#8b9099', 12, 600, 'right');
        const s = String(w.percent), n1 = k.width(x, s, 46), n2 = k.width(x, '%', 21), x0 = Math.round(42.5 - (n1 + 2 + n2) / 2);
        k.text(x, s, x0, 68, '#ffb04a', 46, 700, 'left'); k.text(x, '%', x0 + n1 + 2, 68, '#ffb04a', 21, 700, 'left');
      } else {
        k.sky(x, null);
        k.text(x, 'resets', 42.5, 18, '#8b9099', 12, 600);
        const at = k.resetAt(w.resets_ms, now);
        let px = 28; while (px > 16 && k.width(x, at, px) > 74) px--;
        k.text(x, at, 42.5, 52, '#ffffff', px, 700); k.text(x, k.left(w.resets_ms, now), 42.5, 73, '#ffb04a', 14, 600);
      }
    });
  }

  // ---- canvases that move with the deck tick: drawn at whole device pixels so the blocks stay sharp ----
  const sharp = (cv, w, h) => {
    const dpr = window.devicePixelRatio || 1;
    if (cv._d !== dpr) { cv._d = dpr; cv.width = Math.round(w * dpr); cv.height = Math.round(h * dpr); cv.style.width = w + 'px'; cv.style.height = h + 'px'; }
    return cv.getContext('2d');
  };
  function paintCrew() {
    const t = P.tok, neutral = R.traits('x').color;
    $$('canvas[data-crew]').forEach(c => {
      const dpr = window.devicePixelRatio || 1, k = Math.max(1, Math.round(6 * dpr)), cx = Math.round(75 * dpr), foot = Math.round(132 * dpr), x = sharp(c, 150, 140);
      x.clearRect(0, 0, c.width, c.height);
      PD.glow(x, cx, foot, Math.min(13 * k, cx), t('glow-busy'), +t('glow-busy-a') || 1);
      PD.figure(x, { agent: c.dataset.crew, accessory: undefined, color: neutral }, 'wave', still ? 0 : tick + (c.dataset.crew === 'codex' ? 2 : 0), { cx, foot, s: k, out: t('fig-outline') });
    });
  }
  function paintTaskbar() {
    const bar = $('.tbar'), cv = bar.querySelector('canvas'), W = Math.round(bar.clientWidth), scale = cur.pets_scale || 6;
    if (!W) return;
    const { height: H } = PD.size(scale), dpr = window.devicePixelRatio || 1;
    bar.style.height = H + 48 + 60 + 'px'; cv.style.bottom = '48px';
    cv.style.width = W + 'px'; cv.style.height = H + 'px';
    if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
    const x = cv.getContext('2d'); x.setTransform(cv.width / W, 0, 0, cv.height / H, 0, 0);
    const list = [...st.sessions].sort((a, b) => (a.started_ms || Infinity) - (b.started_ms || Infinity) || a.pid - b.pid);
    const figures = list.map(s => { const t = P.look(s); return { pid: s.pid, agent: s.agent, state: s.state, name: s.name, project: s.project, accessory: t.accessory, color: t.color }; });
    const b = st.bubbles && st.bubbles[0], bs = b && list.find(s => s.pid === b.pid);
    const bubble = b && (bs || b.kind === 'limit') ? { pid: b.pid, kind: b.kind, name: bs ? bs.name : null, text: b.text } : null;
    PD.draw(x, { scale, tick: still ? 0 : tick, now_ms: st.now_ms, width: W, figures, bubble });
    bar.querySelector('.clk').innerHTML = `${P.clock(st.now_ms)}<br>${new Date(st.now_ms).toLocaleDateString('nl-NL')}`;
  }
  const visible = n => n.getClientRects().length > 0;
  function onTick(t) {
    tick = t;
    if (!st || !cur) return;
    if (visible($('#set-about'))) paintCrew();
    if (visible($('canvas[data-strip]'))) paintStrip();
    if (visible($('.tbar'))) paintTaskbar();
  }

  function mount(node) {
    el = node;
    el.innerHTML = MARKUP;
    el.addEventListener('click', onClick);
    el.addEventListener('input', e => {
      const i = e.target;
      if (i.type !== 'range') return;
      dragging = i; fill(i);
      $(`.set [data-o=${i.dataset.k}]`).textContent = i.value + UNIT[i.dataset.k];
    });
    el.addEventListener('change', e => { // pointer released, or a key pressed
      const i = e.target;
      if (i.classList.contains('keyin') && cur) { const v = i.value.trim(); i.value = ''; if (v) { save({ api_key_hint: '…' + v.slice(-4) }, v); flash(errOf(i), 'Saved'); } return; }
      if (i.type !== 'range' || !cur) return;
      dragging = null;
      save({ [i.dataset.k]: Number(i.value) });
    });
    // the limits in the head of Settings belong to this page: put in next to the title, shown only on Limits (the shell does not know them)
    const head = document.querySelector('.shead'), prefs = document.querySelector('.prefs');
    if (head && prefs) {
      lims = document.createElement('div'); lims.className = 'lims'; lims.hidden = true;
      bars = { claude_five: P.limBar('claude_five'), claude_week: P.limBar('claude_week'), codex_week: P.limBar('codex_week') };
      lims.append(...Object.values(bars)); head.append(lims);
      const show = () => { lims.hidden = prefs.dataset.show !== 'limits'; };
      new MutationObserver(show).observe(prefs, { attributes: true, attributeFilter: ['data-show'] }); show();
    }
    K.onTick(onTick);
    about();
  }

  let deckSig = '';
  function update(state, settings) {
    st = state;
    const json = JSON.stringify(settings);
    if (json !== seen) { // update comes every second: only touch the settings when they changed
      seen = json; last = settings; cur = { ...settings };
      sync();
      K.call('hotkey_state').then(h => { // Rust registers before save_settings answers, so this is the new state
        const taken = h === 'taken';
        $('[data-row=hotkey]').classList.toggle('warn', taken);
        $('.hk-note').textContent = taken ? 'Taken by another app: close it or switch this off.' : HK_NOTE;
      }, () => {});
    }
    if (!cur) return;
    paintNext(); paintAsk();
    if (bars) for (const k of Object.keys(bars)) bars[k].set(state.limits && state.limits[k], cur.limit_warning ? cur.limit_warning_percent : null, state.now_ms);
    out('deck').textContent = state.connected ? DECK_MODEL : 'Not connected';
    el.querySelector('#set-about .dot').classList.toggle('off', !state.connected);
    const d = JSON.stringify([state.connected]);
    if (d !== deckSig) { deckSig = d; K.settingsHead('deck', { big: DECK_MODEL, small: state.connected ? 'Connected by USB' : 'Not connected', dot: state.connected ? 'on' : 'off' }); }
  }

  // ---- About: the version and the data folder come from Tauri; the browser demo gets a fallback ----
  async function about() {
    const tauri = window.__TAURI__;
    const v = tauri && tauri.app && tauri.app.getVersion ? await tauri.app.getVersion().catch(() => null) : null;
    out('version').textContent = v || (tauri ? '' : VERSION_FALLBACK + ' (demo)');
    const dir = tauri && tauri.path && tauri.path.appDataDir ? await tauri.path.appDataDir().catch(() => null) : null;
    const shown = dir || (tauri ? '' : 'C:\\Users\\you\\AppData\\Roaming\\Kaido (demo)');
    $('[data-a-row=data]').hidden = !shown; out('data').textContent = shown;
    const sync = () => { $('[data-a-row=setup]').hidden = !(K.views.setup && K.views.setup.open); };
    sync(); setTimeout(sync, 500); // the setup view may register after this script
  }

  K.views.settings = { mount, update };
})();
