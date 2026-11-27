/* The groups at the bottom of the main window: Needs attention, Busy and Done side by side, a row per
   session with its figure and glow, name, last line, time and a context bar. KaidoApp.views.sessions = { mount, update, refresh, focusRow };
   mounted in #groups. update() comes every second: rows stay, only text and classes change, so focus and scroll do not jump.
   Click on a row opens its detail (detail.js). Keys, while Sessions is on screen and no dialog or text field has focus:
   Up / Down (J / K) go through the rows in screen order and open each one's detail. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const P = () => K.parts;
  const set = (el, t) => { if (el.textContent !== t) el.textContent = t; };
  const GROUPS = [
    ['waiting', 'Needs attention', 'Nobody needs you.<br>Questions land here.'],
    ['busy', 'Busy', 'Nobody is working.<br>New sessions show up here.'],
    ['done', 'Done', 'Nothing finished yet today.'],
  ];
  const COMPACT_FROM = 10; // more than 9 sessions: lower rows, smaller figures (frame-many.png)

  let root, groups, state = null, settings = null;
  const cols = {}, rows = new Map(); // state -> { sec, list, empty, count }; pid -> row button
  let order = []; // pids in screen order

  const unseen = s => !!(K.seen && K.seen.unseen(s));
  const selected = () => (K.detail && K.detail.pid ? K.detail.pid() : null);

  function makeRow(s, kind) {
    const b = document.createElement('button');
    b.type = 'button';
    b.innerHTML = '<span class="tx"><span class="l1"></span><span class="l2"></span></span><span class="meta"><time></time><span class="cbar"><i></i></span></span>';
    b.addEventListener('click', () => { const pid = b.pid; if (K.detail) K.detail.open(pid); b.focus(); });
    b.kind = kind;
    b.cv = P().stage(s, kind);
    b.prepend(b.cv);
    return b;
  }

  function fillRow(b, s, now, o) {
    const kind = o.compact ? 'avc' : 'av';
    if (b.kind !== kind) { b.kind = kind; const cv = P().stage(s, kind); b.cv.replaceWith(cv); b.cv = cv; }
    b.pid = s.pid; b.cv.session = s; // the figure follows on the next tick
    const cls = `sr st-${s.state}${s.pid === o.now ? ' now' : ''}${s.pid === o.sel ? ' sel' : ''}${unseen(s) ? ' unseen' : ''}`;
    if (b.className !== cls) b.className = cls;
    const l1 = b.querySelector('.l1'), name = P().nameHtml(s);
    if (l1.html !== name) l1.innerHTML = l1.html = name;
    const line = s.line || (s.ask && s.ask.text) || '';
    set(b.querySelector('.l2'), line);
    set(b.querySelector('time'), P().ago(Math.max(0, now - s.since_ms)));
    const cbar = b.querySelector('.cbar'), pc = s.context_percent;
    cbar.hidden = pc == null;
    if (pc != null) {
      cbar.classList.toggle('hot', pc >= o.warnAt); cbar.title = `Context ${Math.round(pc)}%`;
      const w = Math.max(0, Math.min(100, pc)) + '%';
      if (cbar.firstChild.style.width !== w) cbar.firstChild.style.width = w;
    }
    b.setAttribute('aria-label', `${s.name}, ${P().stateText(s, now)}${unseen(s) ? ', not opened yet' : ''}`);
    if (s.pid === o.sel) b.setAttribute('aria-current', 'true'); else b.removeAttribute('aria-current');
  }

  function render() {
    if (!state || !settings) return;
    const list = state.sessions || [], now = state.now_ms, compact = list.length >= COMPACT_FROM;
    const by = { waiting: [], busy: [], done: [] };
    list.forEach(s => (by[s.state] || by.done).push(s));
    by.waiting.sort((a, b) => a.since_ms - b.since_ms); // longest waiting first
    by.busy.sort((a, b) => b.since_ms - a.since_ms); by.done.sort((a, b) => b.since_ms - a.since_ms); // newest on top
    const sel = selected();
    // the row of the question in the card; while a detail covers the card nobody is marked
    const front = K.queue && K.queue.front ? K.queue.front() : by.waiting[0] && by.waiting[0].pid;
    const o = { compact, sel, now: sel != null ? null : front, warnAt: settings.limit_warning_percent ?? 80 };
    root.classList.toggle('compact', compact);
    const anyRows = GROUPS.some(([st]) => by[st].length); // an empty group goes narrow only next to a group with rows; all empty: equal thirds
    groups.style.gridTemplateColumns = GROUPS.map(([st]) => (by[st].length || !anyRows ? 'minmax(0, 1fr)' : '272px')).join(' ');
    const alive = new Set(list.map(s => s.pid)), active = document.activeElement;
    for (const [pid, b] of rows) if (!alive.has(pid)) { b.remove(); rows.delete(pid); }
    order = [];
    GROUPS.forEach(([st]) => {
      const c = cols[st], want = by[st].map(s => {
        let b = rows.get(s.pid);
        if (!b) { b = makeRow(s, compact ? 'avc' : 'av'); rows.set(s.pid, b); }
        fillRow(b, s, now, o);
        order.push(s.pid);
        return b;
      });
      set(c.count, String(want.length));
      c.empty.hidden = want.length > 0; c.list.hidden = !want.length;
      if (want.length !== c.list.children.length || want.some((b, i) => c.list.children[i] !== b)) c.list.replaceChildren(...want);
    });
    if (active && active !== document.activeElement && active.isConnected && active !== document.body) active.focus(); // moving a row drops focus
  }

  const typing = el => el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
  document.addEventListener('keydown', e => {
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || e.defaultPrevented || typing(e.target) || document.querySelector('dialog[open]') || !root || !root.getClientRects().length) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (k !== 'ArrowDown' && k !== 'ArrowUp' && k !== 'j' && k !== 'k') return;
    if (!order.length || !K.detail) return;
    const step = k === 'ArrowDown' || k === 'j' ? 1 : -1, i = order.indexOf(selected());
    K.detail.open(order[i < 0 ? (step > 0 ? 0 : order.length - 1) : (i + step + order.length) % order.length]);
    const b = rows.get(selected());
    if (b) b.scrollIntoView({ block: 'nearest' });
    e.preventDefault();
  });

  K.views.sessions = {
    mount(el) {
      root = el;
      el.innerHTML = '<div class="groups"></div>';
      groups = el.firstChild;
      groups.innerHTML = GROUPS.map(([st, title, empty]) => `<section class="grp g-${st}"><header><i></i>${title}<b>0</b></header><div class="rows"></div><div class="empty">${empty}</div></section>`).join('');
      GROUPS.forEach(([st], i) => {
        const sec = groups.children[i];
        cols[st] = { sec, count: sec.querySelector('b'), list: sec.querySelector('.rows'), empty: sec.querySelector('.empty') };
      });
      if (K.seen) K.seen.onChange(render);
    },
    update(st, se) { state = st; settings = se; render(); },
    refresh: render, // the detail opened or closed: the marked row changes
    focusRow(pid) { const b = rows.get(pid); if (b) b.focus(); },
  };
})();
