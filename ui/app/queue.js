/* The middle of the main window: the question in front in a wide card, beside it the queue
   (Next) and the last answers (Answered) with the day's counts; when nobody waits the sleepers and the numbers of the day; with no
   sessions at all the setup checklist. KaidoApp.views.queue = { mount, update }; mounted in #mid.
   update() comes every second: lists are rebuilt only when their markup changed, a card only when the question in front changed,
   everything else gets new text, so focus and the buttons stay put. Keys (while Sessions is on screen, no dialog, no text field,
   no detail): A approve, D deny, O open window, Tab / Shift+Tab / right / left through the questions, N new session. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const P = K.parts, esc = P.esc;
  const set = (el, t) => { if (el.textContent !== t) el.textContent = t; };
  const html = (el, h) => { if (el._h !== h) { el._h = h; el.innerHTML = h; } };
  const agentName = s => s.agent === 'codex' ? 'Codex' : 'Claude Code';
  const home = cwd => String(cwd || '').replace(/^(?:[A-Za-z]:)?[\\/](?:Users|home)[\\/][^\\/]+/i, '~').replace(/\\/g, '/');
  const typing = el => el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
  const detailOpen = () => !!(K.detail && K.detail.isOpen && K.detail.isOpen());
  const short = matchMedia('(max-height: 700px)');
  short.addEventListener('change', () => render());
  const IC = { ok: '&#xE73E;', no: '&#xE711;' };

  let mid, grid, card, day, side, nextBox, ansBox, todayEl, setupEl, mode = null, cardKey = null;
  let state = null, settings = null, list = [], front = null, frontPid = null, compact = false, fitN = 0;
  const tracker = K.ask.tracker();
  const byPid = pid => state && state.sessions.find(s => s.pid === pid);

  /* ---------- lists: markup compared as a string, figures put in the places the markup leaves ---------- */
  function paint(box, markup, now) {
    if (box._h !== markup) {
      box._h = markup; box.innerHTML = markup; box._cv = [];
      box.querySelectorAll('.q-st').forEach(ph => {
        const s = byPid(+ph.dataset.pid);
        if (!s) return ph.remove();
        const cv = P.stage(s, ph.dataset.kind);
        box._cv.push([cv, +ph.dataset.pid]); ph.replaceWith(cv);
      });
    } else box._cv.forEach(([cv, pid]) => { const s = byPid(pid); if (s) cv.set(s); });
    box.querySelectorAll('[data-line]').forEach(el => set(el, (byPid(+el.dataset.line) || {}).line || (el.classList.contains('q-qt') ? 'Waiting for you' : ''))); // the line is left out of the markup, so a new line does not rebuild the list
    box.querySelectorAll('time[data-s]').forEach(t => set(t, P.ago(now - t.dataset.s)));
  }
  const stage = (s, kind) => `<span class="q-st" data-pid="${s.pid}" data-kind="${kind}"></span>`;

  /* ---------- the question in front ---------- */
  function decide(allow) {
    const s = front, a = s && s.ask;
    if (!a || !card || card.querySelector('.approve:disabled')) return; // an answer is under way or sent: A and D do nothing
    const both = [...card.querySelectorAll('.approve, .deny')], note = card.querySelector('.q-note'), back = card.contains(document.activeElement), c = card;
    both.forEach(b => { b.disabled = true; });
    note.classList.remove('err'); set(note, '');
    let sent = false; // after an answer the buttons stay off until the question goes away
    K.call('decide', { ask: a.id, allow }).then(
      ok => { if (ok) sent = true; else set(note, 'This question was already answered.'); },
      e => { note.classList.add('err'); set(note, String(e)); })
      .finally(() => {
        if (!sent) both.forEach(b => { b.disabled = false; });
        const open = c.querySelector('.open');
        if (back && open && c.isConnected && !c.contains(document.activeElement)) open.focus();
      });
  }
  const openWindow = () => { if (front) { if (K.seen) K.seen.mark(front); K.call('focus_session', { pid: front.pid }); } };

  function buildCard(s) {
    const had = card.contains(document.activeElement);
    card.innerHTML = `<div class="q-fg">${stage(s, compact ? 'bigc' : 'big')}<div class="q-ag"><span class="q-agent"></span><span class="q-ctx"></span></div></div>
      <div class="q-in"><div class="q-who"><span class="q-nmx"></span><span class="q-age"></span><span class="q-nx"><span class="q-of"></span><kbd>Tab</kbd></span></div>
      <div class="q-q"></div><div class="q-why"></div><div class="q-cmd"><span class="q-tool"></span><code></code></div><div class="q-cwd"></div>
      <div class="q-acts">${s.ask ? '<button type="button" class="btn ok approve">Approve<kbd>A</kbd></button><button type="button" class="btn no deny">Deny<kbd>D</kbd></button>' : ''}<button type="button" class="btn ghost open">Open window<kbd>O</kbd></button></div>
      <p class="q-note" role="status"></p></div>`;
    card._cv = [];
    const ph = card.querySelector('.q-st'), cv = P.stage(s, ph.dataset.kind || 'big');
    card._cv.push([cv, s.pid]); ph.replaceWith(cv);
    card.querySelectorAll('.approve, .deny').forEach(b => b.addEventListener('click', () => decide(b.classList.contains('approve'))));
    card.querySelector('.open').addEventListener('click', openWindow);
    if (had) card.querySelector('.open').focus();
  }
  function paintCard(now) {
    const s = front, a = s.ask, q = sel => card.querySelector(sel);
    const key = `${s.pid}:${a ? a.id : ''}:${compact}`;
    if (key !== cardKey) { cardKey = key; buildCard(s); }
    else card._cv.forEach(([cv]) => cv.set(s));
    const cmd = a && a.command, cwd = home(s.cwd), i = list.indexOf(s);
    html(q('.q-nmx'), P.nameHtml(s));
    set(q('.q-age'), `asked ${P.ago(now - s.since_ms)} ago`);
    set(q('.q-agent'), agentName(s)); set(q('.q-ctx'), s.context_percent == null ? '' : `context ${Math.round(s.context_percent)}%`);
    const nx = q('.q-nx'); nx.hidden = list.length < 2; set(q('.q-of'), `${i + 1} of ${list.length}`);
    set(q('.q-q'), a ? a.text : s.line || 'Waiting for you');
    const why = q('.q-why'); why.hidden = !a || !s.line; set(why, a && s.line ? s.line : '');
    const box = q('.q-cmd'); box.hidden = !cmd; set(q('.q-tool'), a && a.tool || ''); set(q('.q-cmd code'), cmd || '');
    const cw = q('.q-cwd'); cw.hidden = !cwd; set(cw, cwd ? `in ${cwd}` : '');
    tracker.see(a ? a.id : null, Date.now()); // the brake of A and D starts when this question became the target
  }

  /* ---------- Next, Answered, today ---------- */
  function paintSide(now) {
    // Next: the other questions, the one Tab brings up first
    const i = list.indexOf(front), queue = front ? list.slice(i + 1).concat(list.slice(0, i)) : [];
    nextBox.hidden = !queue.length; grid.style.setProperty('--nx', Math.min(3, queue.length));
    if (queue.length) {
      const row = (s, k) => {
        const a = s.ask;
        return `<div class="q-nxt${k === 0 ? ' first' : ''}" data-pid="${s.pid}">${stage(s, compact ? 'qc' : 'q')}<div class="q-tx"><div class="q-l1"><span class="q-nm">${P.nameHtml(s)}</span><time data-s="${s.since_ms}"></time></div>`
          + `<div class="q-l2">${a ? `<span class="q-qt">${esc(a.text)}</span>${a.command ? `<code>${esc(a.command)}</code>` : ''}` : `<span class="q-qt" data-line="${s.pid}"></span>`}</div></div></div>`;
      };
      paint(nextBox, `<div class="q-sh wn"><span>Next <b>${queue.length}</b></span><span class="q-r"><kbd>Tab</kbd> brings up the next</span></div><div class="q-list">${queue.slice(0, 3).map(row).join('')}</div>`, now);
    }
    // Answered: as many of the latest as fit under Next
    const ans = (state.answered || []).slice(0, fitN);
    ansBox.hidden = !ans.length;
    if (ans.length) {
      const row = d => `<div class="q-ans ${d.outcome === 'approved' ? 'ok' : 'no'}"><i class="ic">${d.outcome === 'approved' ? IC.ok : IC.no}</i><div class="q-tx"><div class="q-l1"><span class="q-nm">${P.nameHtml(d)}<span class="q-v">${esc(d.outcome)}</span></span><time data-s="${d.at_ms}"></time></div>`
        + `<div class="q-l2">${d.command ? `<code>${esc(d.command)}</code>` : esc(d.title || '')}</div></div></div>`;
      paint(ansBox, `<div class="q-sh"><span>Answered</span><span class="q-r">last ${ans.length}</span></div><div class="q-list">${ans.map(row).join('')}</div>`, now);
    }
    const t = state.today;
    todayEl.hidden = !t;
    if (t) html(todayEl, `<span>Today</span><span><b>${t.asked ?? 0}</b> asked</span><span><b>${t.approved ?? 0}</b> approved</span><span><b>${t.denied ?? 0}</b> denied</span>`);
  }
  // how many answers fit: the side column keeps the height of the card, Next goes first, the answers get what is left
  function fit() {
    if (!state || mode === 'setup' || !side.clientHeight) return;
    const total = (state.answered || []).length;
    const free = side.clientHeight - (nextBox.hidden ? 0 : nextBox.scrollHeight + 12) - (todayEl.hidden ? 0 : todayEl.offsetHeight) - 28 - 12;
    const n = Math.max(0, Math.min(total, Math.floor(free / 48)));
    if (n !== fitN) { fitN = n; paintSide(state.now_ms); }
  }

  /* ---------- calm: the sleepers on one floor, the numbers of the day ---------- */
  function paintDay(now) {
    const by = { busy: [], done: [] };
    state.sessions.forEach(s => { if (by[s.state]) by[s.state].push(s); });
    const naps = by.busy.sort((a, b) => b.since_ms - a.since_ms).concat(by.done.sort((a, b) => b.since_ms - a.since_ms)).slice(0, 3);
    const t = state.today || {}, nums = [];
    if (t.finished != null) nums.push([t.finished, t.finished === 1 ? 'session finished' : 'sessions finished']);
    if (t.busy_ms) nums.push([P.duration(t.busy_ms), 'of work']);
    if (t.first_ms) nums.push([P.clock(t.first_ms), 'first start']);
    if (t.longest_name) nums.push([esc(t.longest_name), `longest, ${P.duration(t.longest_ms)}`]);
    paint(day, `<div class="q-naps" style="--n:${naps.length}">${naps.map(s => `<div class="q-nap">${stage(s, 'nap')}<div class="q-nm">${P.nameHtml(s)}</div><div class="q-ln" data-line="${s.pid}"></div>`
        + `<time data-s="${s.since_ms}" data-pre="${s.state === 'done' ? 'Done ' : 'Busy '}"></time></div>`).join('')}</div>`
      + `<div class="q-nums">${nums.map(([n, w]) => `<div><b>${n}</b><span>${w}</span></div>`).join('')}</div>`, now);
    day.querySelectorAll('time[data-pre]').forEach(el => set(el, el.dataset.pre + P.ago(now - el.dataset.s) + (el.dataset.pre === 'Done ' ? ' ago' : '')));
  }

  /* ---------- everything ---------- */
  function render() {
    if (!state || !settings) return;
    const now = state.now_ms;
    list = state.sessions.filter(s => s.state === 'waiting').sort((a, b) => a.since_ms - b.since_ms);
    frontPid = K.ask.rotate(list.map(s => s.pid), frontPid, 0); // a question that went away: back to the longest waiting
    front = list.find(s => s.pid === frontPid) || null;
    const many = state.sessions.length > 9;
    compact = many || short.matches; // a low window gets the compact middle too
    mid.classList.toggle('compact', compact);
    const section = mid.closest('.sessions'); if (section) section.classList.toggle('compact', many); // the groups below follow the session count only
    const next = !state.sessions.length ? 'setup' : front ? 'ask' : 'calm';
    if (next !== mode) { mode = next; cardKey = null; grid.className = 'q-grid ' + mode; }
    grid.hidden = mode === 'setup'; setupEl.hidden = mode !== 'setup';
    card.hidden = mode !== 'ask'; day.hidden = mode !== 'calm';
    if (mode === 'setup') { if (K.views.setup) K.views.setup.fill(setupEl, state, settings); return; }
    if (mode === 'ask') paintCard(now); else { tracker.see(null, Date.now()); paintDay(now); }
    paintSide(now);
    fit();
  }
  const go = step => { frontPid = K.ask.rotate(list.map(s => s.pid), frontPid, step); render(); };

  document.addEventListener('keydown', e => {
    if (e.ctrlKey || e.altKey || e.metaKey || e.defaultPrevented || typing(e.target) || document.querySelector('dialog[open]') || detailOpen()) return;
    if (document.body.dataset.view !== 'sessions' || !mid || !mid.getClientRects().length) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (k === 'n') { document.getElementById('new').click(); e.preventDefault(); return; }
    if (k === 'Tab' || k === 'ArrowRight' || k === 'ArrowLeft') {
      if (list.length < 2) return; // nobody else to bring up: Tab stays an ordinary Tab
      go(k === 'ArrowLeft' || (k === 'Tab' && e.shiftKey) ? -1 : 1); e.preventDefault(); return;
    }
    if ((k === 'a' || k === 'd' || k === 'o') && front && mode === 'ask') {
      const act = K.ask.press(k, e.repeat, front.ask ? tracker.at : null, Date.now());
      if (act === 'ignore') { if (!e.repeat) K.ask.flash([...card.querySelectorAll('.approve, .deny')]); e.preventDefault(); return; }
      if (act === 'o') openWindow(); else if (front.ask) decide(act === 'a');
      e.preventDefault();
    }
  });

  K.queue = { front: () => (front ? front.pid : null) }; // the session in the card, for the groups below
  K.views.queue = {
    mount(el) {
      mid = el;
      el.innerHTML = `<div class="q-grid"><div class="q-card" hidden></div><div class="q-day" hidden></div><aside class="q-side"><div class="q-nextbox" hidden></div><div class="q-ansbox" hidden></div><div class="q-today" hidden></div></aside></div><div class="q-setup" hidden></div>`;
      grid = el.querySelector('.q-grid'); card = grid.querySelector('.q-card'); day = grid.querySelector('.q-day'); side = grid.querySelector('.q-side');
      nextBox = side.querySelector('.q-nextbox'); ansBox = side.querySelector('.q-ansbox'); todayEl = side.querySelector('.q-today'); setupEl = el.querySelector('.q-setup');
      nextBox.addEventListener('click', e => { const r = e.target.closest('.q-nxt'); if (r) { frontPid = +r.dataset.pid; render(); } }); // a click brings that question up
      if (window.ResizeObserver) new ResizeObserver(fit).observe(side);
    },
    update(st, s) { state = st; settings = s; render(); },
  };
})();
