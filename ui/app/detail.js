/* The detail of one session as a panel over the middle of the main window.
   KaidoApp.views.detail = { mount, update } (mounted in #detail, which sits in the same grid cell as #mid) and
   KaidoApp.detail = { open(pid), close(), isOpen(), pid() }. open() asks Rust for the facts (select_session); they come back in state.detail.
   update() comes every second: the panel keeps its elements and only changes text, so a focused button stays put.
   Keys while it is open (Sessions visible, no dialog, no text field): A approve, D deny, O open window, N new session, Esc back. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const P = () => K.parts;
  const set = (el, t) => { if (el.textContent !== t) el.textContent = t; };
  const html = (el, h) => { if (el.html !== h) el.innerHTML = el.html = h; };
  const esc = s => P().esc(s);
  const ic = g => `<i class="ic">${g}</i>`;
  const kb = k => `<kbd aria-hidden="true">${k}</kbd>`;
  const agentName = s => s.agent === 'codex' ? 'Codex' : 'Claude Code';
  const tokens = v => typeof v !== 'number' ? esc(v ?? '…') : v >= 1e6 ? (v / 1e6).toFixed(1) + 'M' : v >= 1e3 ? Math.round(v / 1e3) + 'k' : String(v);

  let el, state = null, settings = null, selPid = null, built = null; // built: { pid, root, ... } the panel of the open session
  const dT = K.ask.tracker();
  const find = pid => (state && state.sessions || []).find(s => s.pid === pid);

  /* ---------- answering ---------- */
  // Approve and Deny stay off while the call runs, and after an answer until the question goes away
  function decide(b, ask, allow) {
    const both = [...b.dm.querySelectorAll('.approve, .deny')], back = b.dm.contains(document.activeElement);
    both.forEach(x => { x.disabled = true; });
    b.note.classList.remove('err');
    let sent = false;
    K.call('decide', { ask: ask.id, allow }).then(
      ok => { if (ok) sent = true; else say(b, 'This question was already answered.'); },
      e => say(b, String(e), true))
      .finally(() => {
        if (!sent) both.forEach(x => { x.disabled = false; });
        const open = b.dm.querySelector('.open');
        if (back && open && b.dm.isConnected && !b.dm.contains(document.activeElement)) open.focus();
      });
  }
  const say = (b, t, err) => { b.note.classList.toggle('err', !!err); set(b.note, t); b.note.hidden = !t; };
  const openWindow = s => { if (K.seen) K.seen.mark(s); K.call('focus_session', { pid: s.pid }); };

  /* ---------- the panel ---------- */
  function build(s) {
    const root = document.createElement('div');
    root.className = 'dp';
    root.setAttribute('role', 'group'); root.setAttribute('aria-label', 'Session details');
    root.innerHTML = `<div class="dp-fg"><span class="dp-pill"></span></div>
      <div class="dp-head"><div class="dp-name"></div><span class="dp-sub"></span><button type="button" class="btn ghost back" title="Back to the overview (Esc)">${ic('&#xE72B;')}Back${kb('Esc')}</button></div>
      <div class="dp-mid"><div class="dp-body"></div><p class="dp-note" role="status" hidden></p></div>
      <div class="dp-right"><dl class="fx"></dl><div class="quick">
        <button type="button" class="btn" data-how="folder">${ic('&#xE8B7;')}Open folder</button>
        <button type="button" class="btn copy">${ic('&#xE8C8;')}<span>Copy path</span></button>
        <button type="button" class="btn" data-how="vscode">${ic('&#xE943;')}Open in VS Code</button></div></div>`;
    const b = { pid: s.pid, root, key: null, cmd: null };
    b.cv = P().stage(s, 'big'); root.querySelector('.dp-fg').prepend(b.cv);
    b.pill = root.querySelector('.dp-pill'); b.name = root.querySelector('.dp-name'); b.sub = root.querySelector('.dp-sub');
    b.dm = root.querySelector('.dp-body'); b.note = root.querySelector('.dp-note'); b.fx = root.querySelector('.fx');
    root.querySelector('.back').addEventListener('click', close);
    root.querySelectorAll('[data-how]').forEach(x => x.addEventListener('click', () => {
      say(b, '');
      K.call('open_path', { pid: b.pid, how: x.dataset.how })
        .catch(e => say(b, /^Unknown command/.test(String(e)) ? 'Only in the installed app.' : String(e), true)); // the browser demo has no such command
    }));
    const copy = root.querySelector('.copy');
    copy.addEventListener('click', () => {
      const cur = find(b.pid);
      if (!cur) return;
      say(b, '');
      Promise.resolve().then(() => navigator.clipboard.writeText(cur.cwd)).then(() => {
        copy.classList.add('done'); set(copy.lastChild, 'Copied');
        clearTimeout(copy.timer);
        copy.timer = setTimeout(() => { copy.classList.remove('done'); set(copy.lastChild, 'Copy path'); }, 1600);
      }, e => say(b, 'Could not copy the path: ' + (e && e.message || e), true));
    });
    return b;
  }

  // the command in words that do not break inside a flag or a package name; very long words may break
  const cmdHtml = c => esc(c).split(/(\s+)/).map(t => (/^\s*$/.test(t) || t.length > 48 ? t : `<span class="tk">${t}</span>`)).join('');

  // the middle: a question with its command, or the last line. The structure follows the mode; texts are updated in place.
  function fillBody(b, s) {
    const ask = s.ask, mode = ask ? 'ask' : 'line', key = mode + (ask ? ask.id : '');
    if (b.key !== key) {
      const had = b.dm.contains(document.activeElement);
      if (b.key !== null && ask) say(b, ''); // a new question: the old note no longer applies
      b.key = key; b.cmd = null;
      b.dm.innerHTML = mode === 'ask'
        ? `<div class="dp-q"><span class="qt"></span></div><div class="dp-why"></div><div class="dp-cmd" hidden><code></code></div>
           <div class="dp-acts"><button type="button" class="btn ok approve">Approve${kb('A')}</button><button type="button" class="btn no deny">Deny${kb('D')}</button><button type="button" class="btn ghost open">${ic('&#xE8A7;')}Open window${kb('O')}</button></div>`
        : `<div class="dp-q"><span class="qt"></span><i class="cur"></i></div><div class="dp-why"></div>
           <div class="dp-acts"><button type="button" class="btn open">${ic('&#xE8A7;')}Open window${kb('O')}</button></div>`;
      if (ask) b.dm.querySelectorAll('.approve, .deny').forEach((x, i) => x.addEventListener('click', () => decide(b, ask, i === 0)));
      b.dm.querySelector('.open').addEventListener('click', () => { const cur = find(b.pid); if (cur) openWindow(cur); });
      if (had) b.dm.querySelector('.open').focus(); // Approve or Deny went away under the keyboard
    }
    const q = b.dm.querySelector('.qt'), why = b.dm.querySelector('.dp-why');
    if (ask) {
      set(q, ask.text || s.line || '');
      set(why, s.line ? `“${s.line}”` : ''); why.hidden = !s.line;
      const cmd = b.dm.querySelector('.dp-cmd'), c = ask.command || '';
      if (b.cmd !== c) { b.cmd = c; cmd.querySelector('code').innerHTML = cmdHtml(c); }
      cmd.hidden = !c;
    } else {
      set(q, s.line || (s.state === 'busy' ? '…' : ''));
      b.dm.querySelector('.cur').hidden = s.state !== 'busy';
      set(why, `The last line from ${agentName(s)}. Its window has the rest.`);
    }
  }

  // the facts on the right: Model, Effort, Context, Usage, Time, Folder, Branch. `d` is state.detail of this session or null ("…")
  function facts(d, s, st) {
    const U = '…', F = (k, v) => `<div><dt>${k}</dt><dd>${v}</dd></div>`, V = x => (d ? (x == null || x === '' ? '—' : esc(x)) : U);
    const blocks = d ? `<span class="blocks">${[0, 1, 2, 3].map(i => `<i${i < (d.effort_blocks || 0) ? ' class="on"' : ''}></i>`).join('')}</span>` : '';
    const cp = d && d.context_percent != null ? d.context_percent : s.context_percent, warnAt = settings.limit_warning_percent ?? 80;
    const ctx = cp == null ? V(null) : `${Math.round(cp)}%${d && d.context ? ` <small>${esc(d.context)}</small>` : ''}<span class="cbar${cp >= warnAt ? ' hot' : ''}"><i style="width:${Math.max(0, Math.min(100, cp))}%"></i></span>`;
    const cw = st.limits && st.limits.codex_week;
    const usage = s.agent === 'codex' ? (cw ? `${Math.round(cw.percent)}% <small>week, resets ${P().date(cw.resets_ms)}</small>` : U)
      : d ? `${tokens(d.tokens_in)} in <small>${tokens(d.tokens_out)} out</small>` : U;
    return F('Model', V(d && d.model)) + F('Effort', V(d && d.effort && d.effort[0].toUpperCase() + d.effort.slice(1)) + blocks) + F('Context', ctx) + F('Usage', usage)
      + F('Time', s.started_ms ? P().duration(st.now_ms - s.started_ms) : '—') + F('Folder', `<code title="${esc(s.cwd)}">${esc(s.cwd || '—')}</code>`)
      + F('Branch', `<code>${V(d && d.branch)}</code>`);
  }

  function render() {
    if (selPid == null || !state || !settings) return;
    const s = find(selPid);
    dT.see(s && s.ask ? s.ask.id : null, Date.now());
    if (!s) { close(); return; } // the session is gone: the panel closes
    if (!built || built.pid !== s.pid) {
      if (built) built.root.remove();
      built = build(s); el.append(built.root);
    }
    const b = built, p = P(), now = state.now_ms;
    if (K.seen) K.seen.mark(s); // looking at it is seeing it
    b.root.className = `dp st-${s.state}`;
    b.cv.session = s;
    html(b.name, p.nameHtml(s));
    set(b.sub, `${agentName(s)}${s.started_ms ? ` · started ${p.clock(s.started_ms)}` : ''}`);
    const ago = p.ago(Math.max(0, now - s.since_ms));
    set(b.pill, s.state === 'waiting' ? `Waiting · ${ago}` : s.state === 'busy' ? `Busy · ${ago}` : s.state === 'done' ? `Done · ${ago} ago` : 'Idle');
    fillBody(b, s);
    const d = state.detail && state.detail.pid === s.pid ? state.detail : null;
    html(b.fx, facts(d, s, state));
  }

  /* ---------- open and close ---------- */
  function open(pid) {
    if (pid == null || pid === selPid) return;
    selPid = pid;
    K.call('select_session', { pid });
    el.hidden = false;
    render();
    if (K.views.sessions) K.views.sessions.refresh();
    if (built && built.pid === pid) el.scrollTop = 0;
  }
  function close() {
    if (selPid == null) return;
    const pid = selPid, back = !el.hidden && (el.contains(document.activeElement) || document.activeElement === document.body);
    selPid = null;
    K.call('select_session', { pid: null });
    el.hidden = true;
    if (built) { built.root.remove(); built = null; }
    if (K.views.sessions) { K.views.sessions.refresh(); if (back) K.views.sessions.focusRow(pid); }
  }
  K.detail = { open, close, isOpen: () => selPid != null, pid: () => selPid };

  /* ---------- keys ---------- */
  const typing = t => t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));
  document.addEventListener('keydown', e => {
    if (selPid == null || !el || e.ctrlKey || e.altKey || e.metaKey || e.defaultPrevented || typing(e.target) || document.querySelector('dialog[open]') || !el.getClientRects().length) return;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    let done = true;
    if (k === 'Escape') close();
    else if (k === 'n') document.getElementById('new').click();
    else if (k === 'a' || k === 'd' || k === 'o') {
      const s = find(selPid), b = built;
      if (!s || !b) return;
      const act = K.ask.press(k, e.repeat, s.ask ? dT.at : null, Date.now());
      if (act === 'ignore' && !e.repeat) K.ask.flash([...b.dm.querySelectorAll('.approve, .deny')]);
      const btn = act && act !== 'ignore' ? b.dm.querySelector(act === 'a' ? '.approve' : act === 'd' ? '.deny' : '.open') : null;
      if (btn && !btn.disabled) btn.click();
      done = act === 'ignore' || !!btn;
    } else done = false;
    if (done) e.preventDefault();
  });

  K.views.detail = {
    mount(node) { el = node; el.hidden = true; },
    update(st, se) { state = st; settings = se; render(); },
  };
})();
