/* Flyout, the small window next to the clock.
   Registers KaidoApp.views.flyout = { mount(el), update(state, settings) }, mounted in #view-flyout of flyout.html.
   Whoever waits longest speaks from a bubble with the figure under it; the other sessions are rows that step back while a
   question is open; then the three limit bars and the foot. Without a waiting session the middle shows up to three figures.
   update comes every second: elements are kept and only text and classes change, so focus never jumps. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const P = () => K.parts;

  const h = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
  const setText = (e, t) => { if (e.textContent !== t) e.textContent = t; };
  const setHtml = (e, t) => { if (e._h !== t) { e._h = t; e.innerHTML = t; } };
  const btn = (cls, label, act) => { const b = h('button', cls, label); b.type = 'button'; b.dataset.act = act; return b; };
  const show = (view, select = null) => K.call('show_main', { view, select });
  const MARK = { waiting: 'w', busy: 'b', done: 'd' };
  const MARKS = { w: '', b: '<b></b><b></b><b></b>', d: '&#xE73E;' };
  const CALM_FIGS = 3, ASK_ROWS = 4; // figures in the quiet middle; rows shown under a question (the rest is "N more in Kaido")
  const LOGO = '<svg viewBox="0 0 32 32" width="28" height="28" aria-hidden="true"><rect width="32" height="32" rx="9" style="fill:var(--brand)"/><path d="M10.75 10V22M21.25 10L16.25 16L21.25 22" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/></svg>';

  let el, scene, list, rowsBox, more, lims, note, noteTimer, fitTimer, sent = 0, limBars;
  const heroT = K.ask.tracker();
  let hero = null; // { key, kind: 'ask' | 'calm' | 'none', ... }
  const rows = new Map(); // pid -> { root, mk, name, time, mkState }
  let last = null, sess = [], waiters = [], front = null, cur = null, kbOn = false; // last state and settings; sessions in screen order; the waiting ones; the one in the bubble; the keyboard's row (pid) and whether it shows

  function mount(root) {
    el = root;
    const fly = h('div', 'fly');
    const top = h('div', 'top'), logo = h('span', 'logo');
    logo.innerHTML = LOGO;
    const gear = btn('btn icon ghost', null, 'settings'); gear.title = 'Settings'; gear.setAttribute('aria-label', 'Settings'); gear.innerHTML = '<i class="ic">&#xE713;</i>';
    top.append(logo, h('b', null, 'Kaido'), h('span', 'sp'), gear);
    scene = h('div', 'scene');
    list = h('div', 'slist');
    list.setAttribute('aria-label', 'Sessions');
    rowsBox = h('div', 'rows');
    more = btn('more', null, 'open-main');
    list.append(rowsBox, more);
    note = h('p', 'note'); note.setAttribute('role', 'alert'); note.hidden = true;
    lims = h('div', 'bars');
    limBars = ['claude_five', 'claude_week', 'codex_week'].map(k => { const b = P().limBar(k); lims.append(b); return b; });
    const foot = h('div', 'foot');
    const nw = btn('btn', 'New session', 'new'), om = btn('btn', 'Open Kaido', 'open-main');
    nw.append(h('kbd', null, 'N'));
    foot.append(nw, om);
    fly.append(top, scene, list, note, lims, foot);
    el.append(fly);
    new ResizeObserver(fit).observe(fly);

    el.addEventListener('click', e => {
      const b = e.target.closest('[data-act]');
      if (!b || !el.contains(b)) return;
      const act = b.dataset.act;
      if (act === 'settings') show('settings');
      else if (act === 'new') show('new');
      else if (act === 'open-main') show(null);
      else if (act === 'row') open(find(Number(b.dataset.pid)), true);
      else if (act === 'open') open(find(hero.pid), false);
      else if (act === 'approve' || act === 'deny') decide(find(hero.pid), act === 'approve');
    });
    el.addEventListener('pointerdown', () => { if (kbOn) { kbOn = false; paint(); } });
    el.addEventListener('focusin', e => { const r = e.target.closest && e.target.closest('.rows button'); if (r) cur = Number(r.dataset.pid); });
    document.addEventListener('keydown', keydown);
    K.seen.onChange(() => last && update(last.state, last.settings));
  }

  /* ---- the window's height follows the content: what shows plus what the list scrolls; shell.rs keeps the bottom edge ---- */
  function fit() {
    clearTimeout(fitTimer);
    fitTimer = setTimeout(() => {
      const fly = el.firstChild;
      fly.classList.toggle('low', screen.availHeight < 624); // the window cannot get 600 px tall on this screen
      const want = fly.offsetHeight + list.scrollHeight - list.clientHeight;
      if (want !== sent) { sent = want; Promise.resolve(K.call('flyout_height', { height: want })).catch(() => {}); }
    }, 100);
  }

  const find = pid => sess.find(s => s.pid === pid);
  const say = text => { // a failed answer is said, not swallowed
    setText(note, text); note.hidden = !text;
    clearTimeout(noteTimer); if (text) noteTimer = setTimeout(() => { note.hidden = true; }, 5000);
  };
  function open(s, inMain) {
    if (!s) return;
    K.seen.mark(s);
    if (inMain) show('sessions', s.pid); else K.call('focus_session', { pid: s.pid });
  }
  function decide(s, allow) {
    if (!s || !s.ask) return;
    const mine = hero && hero.pid === s.pid && hero.buttons;
    if (mine) hero.buttons.forEach(x => { x.disabled = true; }); // the next state replaces the bubble; false means the question was already gone
    const undo = () => { if (mine && hero) hero.buttons.forEach(x => { x.disabled = false; }); };
    say('');
    Promise.resolve(K.call('decide', { ask: s.ask.id, allow })).then(ok => { if (ok === false) { undo(); say('This question was already answered.'); } })
      .catch(e => { undo(); say(`Could not send the answer. ${e instanceof Error ? e.message : e || 'Please try again.'}`); });
  }

  /* ---- keyboard triage: only while no text field is focused; buttons keep their own Enter/Space ---- */
  function keydown(e) {
    if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
    const t = e.target;
    if (t && t.closest && t.closest('input, textarea, select, [contenteditable]')) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (k === 'Escape') return void K.call('hide_flyout', {});
    if (k === 'n' && !e.repeat) { e.preventDefault(); return void show('new'); }
    if (!sess.length) return;
    // Tab and Shift+Tab bring the next or previous question into the bubble
    if (k === 'Tab' && waiters.length > 1) {
      e.preventDefault();
      front = K.ask.rotate(waiters.map(s => s.pid), front, e.shiftKey ? -1 : 1);
      return void (last && update(last.state, last.settings));
    }
    // A and D answer the bubble, the only place with [A]/[D] on it; O opens the highlighted row. No key repeat, no press right after a new question.
    // not while the marker is on another row (the hints are gone then too) or the buttons are already off
    const live = hero && hero.buttons && hero.buttons.length && !hero.buttons[0].disabled && !(kbOn && cur !== hero.pid);
    if ((k === 'a' || k === 'd') && !live) return void e.preventDefault();
    const act = K.ask.press(k, e.repeat, heroT.at, Date.now());
    if (act === 'ignore') { if (!e.repeat && hero && hero.buttons) K.ask.flash(hero.buttons); return void e.preventDefault(); }
    if (act === 'a' || act === 'd') return void decide(find(hero.pid), act === 'a');
    // without a visible highlight the keys act on the bubble, never on a row a mouse once focused (review: A approved the wrong question)
    const i = kbOn ? Math.max(0, sess.findIndex(s => s.pid === cur)) : 0;
    const go = d => { // the first press only shows where the keyboard is
      cur = kbOn ? sess[Math.max(0, Math.min(sess.length - 1, i + d))].pid : sess[i].pid;
      kbOn = true; paint(); e.preventDefault();
    };
    if (k === 'ArrowDown' || k === 'j') go(1);
    else if (k === 'ArrowUp' || k === 'k') go(-1);
    else if (act === 'o' || (k === 'Enter' && !(t.closest && t.closest('button')))) { e.preventDefault(); open(sess[i], !(hero && hero.pid === sess[i].pid)); }
  }
  function paint() { // the highlight: the row or the bubble the keyboard is on
    if (!sess.some(s => s.pid === cur) && sess[0]) cur = sess[0].pid;
    if (hero && hero.bubble) { hero.bubble.classList.toggle('kb', kbOn && hero.pid === cur); hero.bubble.classList.toggle('nokeys', kbOn && hero.pid !== cur); }
    for (const [pid, r] of rows) r.root.classList.toggle('kb', kbOn && pid === cur);
    const r = rows.get(cur); if (kbOn && r) r.root.scrollIntoView({ block: 'nearest' });
  }

  /* ---- the stepped tail of the bubble, drawn in the rim and fill colours of the theme (r device px per step) ---- */
  function drawTail(cv) {
    const r = Math.max(2, Math.round(2 * (window.devicePixelRatio || 1))), rim = P().tok('wait'), fill = P().tok('card-on'), sig = [r, rim, fill].join();
    if (cv._sig === sig) return;
    cv._sig = sig;
    const T = 5; cv.width = (T + 2) * r; cv.height = (T + 1) * r;
    cv.style.width = '14px'; cv.style.height = '12px';
    const ctx = cv.getContext('2d'); ctx.scale(r, r);
    ctx.fillStyle = rim; for (let i = 0; i <= T; i++) ctx.fillRect(0, i, T - i + 2, 1);
    ctx.fillStyle = fill; for (let i = 0; i < T; i++) ctx.fillRect(1, i, T - i, 1);
  }

  /* ---- the bubble: whoever waits longest, with the asker under it on a floor ---- */
  function buildAsk(s) {
    const bubble = h('div', 'bubble st-waiting'), rim = h('div', 'rim'), inner = h('div', 'inner');
    const who = h('div', 'who'), nm = h('span'), age = h('span', 'age'), nx = h('span', 'nx');
    nm.append(h('span', 'wn'), ' ', age);
    who.append(nm, nx);
    const q = h('div', 'q'), cmd = h('div', 'cmd'), tool = h('span', 'tool'), code = h('code');
    cmd.append(tool, code);
    const acts = h('div', 'acts'), buttons = [];
    const ob = btn('btn ghost', 'Open', 'open'); ob.title = 'Open window'; ob.setAttribute('aria-label', 'Open window'); ob.append(h('kbd', null, 'O'));
    if (s.ask) {
      const ap = btn('btn ok', 'Approve', 'approve'), dn = btn('btn no', 'Deny', 'deny');
      ap.append(h('kbd', null, 'A')); dn.append(h('kbd', null, 'D'));
      ap.lastChild.setAttribute('aria-hidden', 'true'); dn.lastChild.setAttribute('aria-hidden', 'true');
      buttons.push(ap, dn); acts.append(ap, dn, ob);
    } else acts.append(ob);
    inner.append(who, q, cmd, acts);
    rim.append(inner);
    const tail = h('canvas', 'tail'); tail.setAttribute('aria-hidden', 'true');
    bubble.append(rim, tail);
    const floor = h('div', 'floor ask'), cv = P().stage(s, 'big', { calm: true }), ln = h('i', 'ln'), name = h('div', 'nm');
    floor.append(cv, ln, name);
    return { kind: 'ask', bubble, floor, nm: nm.firstChild, age, nx, q, cmd, tool, code, tail, cv, name, buttons, nodes: [bubble, floor] };
  }
  function updateAsk(s, now) {
    hero.pid = s.pid;
    setHtml(hero.nm, P().nameHtml(s));
    setText(hero.age, P().ago(now - s.since_ms));
    const i = waiters.indexOf(s);
    hero.nx.replaceChildren(); // "1 of 3 Tab": only when more than one waits
    if (waiters.length > 1) hero.nx.append(`${i + 1} of ${waiters.length}`, h('kbd', null, 'Tab'));
    setText(hero.q, (s.ask ? s.ask.text : s.line) || '');
    const c = (s.ask && s.ask.command) || '';
    setText(hero.code, c); hero.code.title = c; setText(hero.tool, (s.ask && s.ask.tool) || ''); hero.cmd.hidden = !c;
    hero.cv.set(s);
    setHtml(hero.name, P().nameHtml(s));
    drawTail(hero.tail);
  }

  /* ---- the quiet middle: up to three figures on a short floor, the working ones first ---- */
  function buildCalm(figs) {
    const floor = h('div', 'floor calm'), items = new Map();
    figs.forEach(s => {
      const f = h('div', 'fig'), cv = P().stage(s, 'fq'), name = h('div', 'nm');
      f.append(cv, name); floor.append(f); items.set(s.pid, { cv, name });
    });
    floor.append(h('i', 'ln'));
    return { kind: 'calm', floor, items, nodes: [floor] };
  }
  function buildNone() {
    const box = h('div', 'empty');
    box.append(h('b', null, 'No sessions running'), h('p', null, 'Start one with New session, or run claude or codex in any terminal.'));
    return { kind: 'none', nodes: [box] };
  }
  function setHero(key, make) {
    if (hero && hero.key === key) return false;
    hero = make(); hero.key = key;
    scene.replaceChildren(...hero.nodes);
    return true;
  }

  /* ---- the rest as rows ---- */
  function buildRow(s) {
    const root = btn('row', null, 'row');
    root.dataset.pid = s.pid;
    const mk = h('i', 'mk'), name = h('span', 'nm'), time = h('time');
    root.append(mk, name, time);
    return { root, mk, name, time, mkState: '' };
  }
  function updateList(rest, now) {
    const keep = new Set(rest.map(s => s.pid));
    for (const [pid, r] of rows) if (!keep.has(pid)) { r.root.remove(); rows.delete(pid); }
    rest.forEach(s => {
      let r = rows.get(s.pid);
      if (!r) { r = buildRow(s); rows.set(s.pid, r); }
      const unseen = K.seen.unseen(s), cls = `row st-${s.state}${unseen ? ' unseen' : ''}${kbOn && s.pid === cur ? ' kb' : ''}`;
      if (r.root.className !== cls) r.root.className = cls;
      const m = MARK[s.state] || 'b';
      if (r.mkState !== m) { r.mkState = m; r.mk.className = 'mk ' + m; r.mk.innerHTML = MARKS[m]; if (m === 'd') r.mk.classList.add('ic'); }
      setHtml(r.name, P().nameHtml(s));
      setText(r.time, P().ago(now - s.since_ms));
      r.root.title = s.name;
      r.root.setAttribute('aria-label', `${s.name}, ${P().stateText(s, now)}${unseen ? ', not opened yet' : ''}`);
    });
    // move rows only when the order changed: moving a focused button would drop its focus
    const now_order = [...rowsBox.children], want = rest.map(s => rows.get(s.pid).root);
    if (now_order.length !== want.length || want.some((r, i) => now_order[i] !== r)) rowsBox.replaceChildren(...want);
  }

  function update(state, settings) {
    last = { state, settings };
    const now = state.now_ms, ss = state.sessions || [];
    waiters = ss.filter(s => s.state === 'waiting'); // Rust sorts the longest waiting first
    front = K.ask.rotate(waiters.map(s => s.pid), front, 0);
    const first = waiters.find(s => s.pid === front) || null;
    sess = first ? [first, ...ss.filter(s => s !== first)] : ss;
    heroT.see(first && first.ask ? first.ask.id : null, Date.now());

    if (first) {
      setHero(`ask:${first.pid}:${first.ask ? first.ask.id : ''}`, () => buildAsk(first));
      updateAsk(first, now);
    } else if (!ss.length) setHero('none', buildNone);
    else {
      const busy = ss.filter(s => s.state === 'busy'), rest = ss.filter(s => s.state !== 'busy').sort((a, b) => b.since_ms - a.since_ms); // newest done first
      const figs = [...busy, ...rest].slice(0, CALM_FIGS);
      setHero('calm:' + figs.map(s => s.pid).join(), () => buildCalm(figs));
      figs.forEach(s => { const f = hero.items.get(s.pid); f.cv.set(s); setHtml(f.name, P().nameHtml(s)); f.name.classList.toggle('bk', s.state !== 'busy'); });
    }
    if (!first) hero.pid = null;

    const rest = ss.filter(s => s !== first), shown = first ? rest.slice(0, ASK_ROWS) : rest;
    updateList(shown, now);
    const hidden = rest.length - shown.length;
    setText(more, `${hidden} more in Kaido`); more.hidden = hidden <= 0;
    list.classList.toggle('dim', !!first); // the other sessions step back while a question waits
    list.hidden = !shown.length;
    const warnAt = settings.limit_warning ? settings.limit_warning_percent : null, lm = state.limits || {};
    limBars[0].set(lm.claude_five, warnAt, now); limBars[1].set(lm.claude_week, warnAt, now); limBars[2].set(lm.codex_week, warnAt, now);
    paint();
    fit(); // the list can grow while the window is at its cap, which the observer does not see
  }

  K.views.flyout = { mount, update };
})();
