/* Setup checklist (G3): what a new install still misses. In the empty horizon (fill) and in a dialog (open, from About and the deck label).
   Reads only: a missing hook gets a block to copy, never a write to the user's files. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const HIDE = 'kaido.setup.hidden';
  let status = null, asked = 0, busy = false, again = false, deck = null, dlg = null, copied = null, copyTimer = 0, uid = 0;
  const shown = new Set(); // blocks shown as text because the clipboard refused
  const places = new Set(); // containers fill() drew into

  const store = (k, v) => { try { return v === undefined ? localStorage.getItem(k) : (v === null ? localStorage.removeItem(k) : localStorage.setItem(k, v)); } catch { return null; } };
  const el = (tag, attrs = {}, ...kids) => {
    const n = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) if (v != null && v !== false) n.setAttribute(k, v === true ? '' : v);
    n.append(...kids.filter(k => k != null && k !== false));
    return n;
  };

  function rows(s) {
    const hook = (id, h, file) => {
      const fix = id === 'claude' ? s.claude_fix : s.codex_fix;
      if (h === 'on') return { done: true, act: { text: 'On' } };
      return {
        note: h === 'unreadable' ? `${file} is not valid JSON. Fix it first, then paste.` : `Paste it into "hooks" in ${file}.`,
        act: { copy: fix, label: 'Copy hook' }, block: shown.has(id) ? fix : null,
      };
    };
    const codex = s.codex_hook == null
      ? { optional: true, note: 'Codex is not installed here.', act: { text: 'Not needed' } }
      : hook('codex', s.codex_hook, '~/.codex/hooks.json');
    return [
      { id: 'deck', title: 'Deck', line: 'Every session as a key, and questions answered with one press.',
        ...(s.deck ? { done: true, act: { text: 'Connected' } } : { note: 'Plug in the Mirabox HSV293S by USB and close other deck software.', act: { text: 'Not connected' } }) },
      { id: 'claude', title: 'Claude Code hook', line: 'Approve or deny Claude\'s permission questions on the deck.', ...hook('claude', s.claude_hook, '~/.claude/settings.json') },
      { id: 'codex', title: 'Codex hook', line: 'The same for Codex sessions.', ...codex },
      { id: 'projects', title: 'Projects', line: 'The folders you start new sessions in, here and on the deck.',
        ...(s.projects > 0 ? { done: true, act: { text: `${s.projects} project${s.projects === 1 ? '' : 's'}` } } : { act: { go: '#view-projects', label: 'Choose folder' } }) },
      { id: 'key', title: 'Question summaries', optional: true, line: 'An Anthropic API key turns a long question into one short line.',
        ...(s.api_key ? { done: true, act: { text: 'Key set' } } : { act: { go: '#set-questions', label: 'Add key' } }) },
    ];
  }
  const required = list => list.filter(r => !r.optional);
  const ready = list => required(list).every(r => r.done);
  const doneKey = list => list.map(r => (r.done ? 1 : 0)).join('');

  const GLYPH = { deck: '&#xE765;', link: '&#xE71B;', folder: '&#xE8B7;', key: '&#xE8D7;', check: '&#xE73E;', copy: '&#xE8C8;' };
  const ic = k => `<i class="ic" aria-hidden="true">${GLYPH[k]}</i>`;
  const ICON = { deck: 'deck', claude: 'link', codex: 'link', projects: 'folder', key: 'key' };
  const pairs = new WeakMap(); // the two sitting figures per place, made once (they redraw on the deck tick)
  function pair(box) {
    if (!pairs.has(box)) {
      const mk = a => { const cv = K.views.new.sitter({ w: 150, h: 124, s: 6, cx: 72, foot: 116 }); cv.set({ project: 'kaido', agent: a }, 'sit'); return cv; };
      const wrap = el('div', { class: 'pair' }, mk('claude'), mk('codex'));
      pairs.set(box, wrap);
    }
    return pairs.get(box);
  }
  function card(list, inDialog, box) {
    const n = ++uid, req = required(list), left = req.filter(r => !r.done).length;
    const prog = el('div', { class: 'prog' }, el('span', { class: 'steps', 'aria-hidden': 'true' }), left ? `${req.length - left} of ${req.length} done` : 'Ready');
    prog.firstChild.innerHTML = req.map(r => `<i${r.done ? ' class="on"' : ''}></i>`).join('');
    const head = el('header', {}, el('div', {}, el('h2', { id: `setup-h${n}` }, 'Set up Kaido'),
      el('p', {}, left ? 'A few things so your sessions and their questions reach the deck.' : 'Everything Kaido needs is in place.')), prog);
    const items = list.map(r => {
      const sr = r.done ? 'Done' : r.optional ? 'Optional' : 'To do';
      const a = r.act, first = !r.done && !r.optional && a.go;
      const id = `setup-${r.id}-t${n}`;
      const act = a.copy ? el('button', { type: 'button', class: 'btn', 'data-copy': r.id, 'aria-describedby': id }, copied === r.id && !shown.has(r.id) ? 'Copied' : a.label)
        : a.go ? el('a', { href: a.go, class: `btn${first ? ' prim' : ''}`, 'data-go': a.go, 'aria-describedby': id }, a.label)
        : el('span', { class: r.done ? 'done' : 'state' }, a.text);
      if (a.copy) act.insertAdjacentHTML('afterbegin', ic('copy'));
      if (r.done) act.insertAdjacentHTML('afterbegin', ic('check'));
      const tile = el('span', { class: 'tile', 'aria-hidden': 'true' });
      tile.innerHTML = ic(ICON[r.id]) + (r.done ? `<b>${ic('check')}</b>` : '');
      return el('li', { class: r.done ? 'ok' : r.optional ? 'opt' : 'todo' }, tile,
        el('div', { class: 'tx' },
          el('b', { id }, r.title, el('span', { class: 'setup-sr' }, `, ${sr}`), r.optional && !r.done ? el('small', { 'aria-hidden': 'true' }, 'Optional') : null),
          el('span', {}, r.line), r.note && !r.done ? el('span', { class: 'note' }, r.note) : null,
          r.block ? el('pre', { tabindex: '0', 'aria-label': `${r.title} block to paste` }, r.block) : null),
        el('div', { class: 'act' }, act));
    });
    const foot = inDialog
      ? el('footer', {}, el('span'), el('button', { type: 'button', class: 'btn prim', 'data-close': '' }, 'Close'))
      : left ? el('footer', {}, el('span', {}, 'You can open this list again from About.'), el('button', { type: 'button', class: 'btn ghost', 'data-hide': '' }, 'Skip for now')) : null;
    const chk = el('section', { class: 'chk', 'aria-labelledby': `setup-h${n}` }, head, el('ol', {}, ...items), foot);
    const grid = el('div', { class: `setup-grid${inDialog ? ' solo' : ''}` }, chk);
    if (!inDialog) {
      const wait = el('aside', { class: 'chk-wait' }, pair(box), el('b', {}, 'Nobody at work yet'),
        el('p', {}, 'Start one here, or run ', el('code', {}, 'claude'), ' or ', el('code', {}, 'codex'), ' in any terminal: Kaido finds it on its own.'),
        el('button', { type: 'button', class: 'btn prim', 'data-new': '' }, 'New session', el('kbd', {}, 'N')));
      grid.append(wait);
    }
    return grid;
  }

  // Redraw only when something changed, and keep the focus on the same control.
  function draw(box, inDialog) {
    const list = status ? rows(status) : null;
    const key = JSON.stringify([list, copied, inDialog]);
    if (!inDialog) box.hidden = !list || ready(list) || store(HIDE) === doneKey(list);
    // One live region per place that outlives the redraws, so the copy result is read out.
    let live = box.querySelector(':scope > .setup-live');
    if (!live) { live = el('p', { class: 'setup-sr setup-live', role: 'status' }); box.append(live); }
    if (!list) { if (inDialog && !box.querySelector('.setup-grid')) live.textContent = 'Checking…'; return; }
    if (box.dataset.setupKey === key) return;
    box.dataset.setupKey = key;
    const f = box.contains(document.activeElement) ? document.activeElement : null;
    const which = f && ['data-copy', 'data-go', 'data-close', 'data-hide', 'data-new'].map(a => f.hasAttribute(a) && `[${a}="${f.getAttribute(a)}"]`).find(Boolean);
    const next = card(list, inDialog, box), old = box.querySelector(':scope > .setup-grid');
    if (old) old.replaceWith(next); else box.prepend(next);
    live.textContent = copied ? (shown.has(copied) ? 'Could not copy. Select the block below and copy it.' : 'Hook copied to the clipboard.') : '';
    if (which) box.querySelector(which)?.focus({ preventScroll: true });
  }
  const redraw = () => { places.forEach(p => draw(p, false)); if (dlg?.open) draw(dlg, true); };

  function refresh(force) {
    if (busy) { again = again || force; return; }
    if (!force && (Date.now() - asked < 5000 || document.visibilityState !== 'visible')) return; // a hidden window does not scan every 5 s
    busy = true; asked = Date.now();
    K.call('setup_status').then(s => { status = s; redraw(); }).catch(() => {})
      .finally(() => { busy = false; if (again) { again = false; refresh(true); } });
  }

  // Settings › <section>: the shell's tab, then its side link (which scrolls and marks itself).
  function go(hash) {
    if (dlg?.open) dlg.close();
    K.reveal?.(hash);
  }

  async function copy(id) {
    const text = id === 'claude' ? status.claude_fix : status.codex_fix;
    try { await navigator.clipboard.writeText(text); shown.delete(id); } catch { shown.add(id); }
    copied = id; clearTimeout(copyTimer);
    copyTimer = setTimeout(() => { copied = null; redraw(); }, 2500);
    redraw();
  }

  function onClick(e) {
    const t = e.target.closest('[data-copy], [data-go], [data-close], [data-hide], [data-new]');
    if (!t) return;
    if (t.hasAttribute('data-new')) document.getElementById('new')?.click();
    else if (t.dataset.copy) copy(t.dataset.copy);
    else if (t.dataset.go) { e.preventDefault(); go(t.dataset.go); }
    else if (t.hasAttribute('data-close')) dlg.close();
    else { store(HIDE, doneKey(rows(status))); redraw(); }
  }

  function open() {
    if (!dlg) {
      dlg = el('dialog', { id: 'view-setup', 'aria-label': 'Setup checklist' });
      dlg.addEventListener('click', onClick);
      dlg.addEventListener('close', () => delete dlg.dataset.setupKey);
      document.body.append(dlg);
    }
    if (!dlg.open) { draw(dlg, true); dlg.showModal(); dlg.querySelector('[data-copy], [data-go], [data-close]')?.focus(); }
    refresh(true);
  }

  K.views.setup = {
    fill(slot) {
      if (!places.has(slot)) { places.add(slot); slot.addEventListener('click', onClick); }
      refresh();
      draw(slot, false);
    },
    open,
  };

  K.onState(s => { if (s.connected !== deck) { const first = deck === null; deck = s.connected; if (!first || status) refresh(true); } });
  K.onSettings(() => { if (status) refresh(true); }); // a projects folder or key just saved
  window.addEventListener('focus', () => { if (status) refresh(true); }); // back from pasting the hook in an editor
  K.onView(({ view }) => {
    // After the shell has mounted the settings screens (the first event may come before).
    if (view === 'about') setTimeout(() => go('#set-about'));
    if (view === 'setup') setTimeout(open);
  });

  // The deck label in the top bar opens the checklist; it stays a status for screen readers, with a key to open.
  const label = document.getElementById('deck-state');
  if (label) {
    label.tabIndex = 0;
    label.title = 'Setup checklist';
    label.setAttribute('aria-haspopup', 'dialog');
    label.addEventListener('click', open);
    label.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); open(); } });
  }
})();
