/* New session: project selection and terminal agent in the shell's native dialog. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const P = K.parts;
  const R = window.KaidoRender;
  let root, search, list, heading, cards, hint, error, start;
  let projects = [], state = null, selected = null, agent = 'claude';
  let loading = false, starting = false, loadError = '', revision = 0;
  let listKey = '', cardKey = '', choiceKey = '';
  const agents = [
    ['claude', 'Claude', 'Claude Code in the terminal'],
    ['codex', 'Codex', 'Codex CLI in the terminal'],
  ];

  // The look of a project here: the newest running session's look, else neutral (no session, nothing pinned).
  const figOf = (name, agentId, st) => ({ project: name || '', name: name || '', agent: agentId, state: st, look: R.newestLook(name, state?.sessions) });
  // A figure that sits or works on its own canvas (the agent cards). Created once, redrawn on the deck tick (see KaidoApp.onTick).
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const SIT = { w: 170, h: 124, s: 6, cx: 82, foot: 116 };
  function sitter(z = SIT) {
    const D = window.KaidoPetsDraw, cv = document.createElement('canvas');
    let dpr = 0, d = 1, tick = 0;
    cv.setAttribute('aria-hidden', 'true');
    cv.session = { project: '', agent: 'claude' }; cv.pose = 'sit';
    cv.draw = () => {
      const now = window.devicePixelRatio || 1, ctx = cv.getContext('2d');
      if (now !== dpr) { // whole device pixels per block keep the figure sharp
        dpr = now; d = Math.max(1, Math.round(z.s * dpr)) / z.s;
        cv.width = Math.round(z.w * d); cv.height = Math.round(z.h * d);
        cv.style.width = cv.width / dpr + 'px'; cv.style.height = cv.height / dpr + 'px';
      }
      const sc = z.s * d, busy = cv.pose === 'busy', frame = still ? 0 : tick, f = P.look(cv.session);
      const cx = Math.round(z.cx * d) - (busy ? 2 * sc : 0), foot = Math.round(z.foot * d), out = P.tok('fig-outline');
      ctx.clearRect(0, 0, cv.width, cv.height);
      if (busy) D.glow(ctx, cx, foot, Math.min(13 * sc, cx), P.tok('glow-busy'), +P.tok('glow-busy-a') || 1);
      const r = D.figure(ctx, f, busy ? 'busy' : 'sit', busy ? frame : 2, { cx, foot, s: sc, nz: true, out });
      if (busy) { const lit = still ? 3 : frame % 4; for (let i = 0; i < 3; i++) { ctx.fillStyle = P.tok(i < lit ? 'busy-dot-on' : 'busy-dot-off'); ctx.fillRect(r.right + sc + i * 2 * sc, r.top + sc, sc, sc); } }
    };
    K.onTick(t => { tick = t; if (cv.isConnected && cv.getClientRects().length) cv.draw(); });
    cv.set = (s, pose) => { cv.session = s; cv.pose = pose; cv.draw(); };
    return cv;
  }
  const query = () => search.value.trim().toLocaleLowerCase();
  const shown = p => `${p.name} ${p.path}`.toLocaleLowerCase().includes(query());
  // the project the session will start in: the selected one, but never one the filter hides
  const chosen = () => projects.find(p => p.name === selected && shown(p));
  // the list as drawn: Recent first, then All projects
  const ordered = () => { const r = recents(), m = projects.filter(shown); return [...m.filter(p => r.has(p.name)), ...m.filter(p => !r.has(p.name))]; };
  const message = e => e instanceof Error ? e.message : String(e || 'Please try again.');
  const setError = text => { error.textContent = text; error.hidden = !text; };

  function recents() {
    const result = new Map(), rank = { waiting: 0, busy: 1, done: 2, unknown: 3 };
    for (const s of state?.sessions || []) {
      const previous = result.get(s.project);
      if (!previous || (rank[s.state] ?? 3) < (rank[previous] ?? 3)) result.set(s.project, s.state);
    }
    return result;
  }

  function renderList() {
    const recent = recents(), q = query();
    const key = JSON.stringify([projects, Array.from(recent), q, selected, loading, starting, loadError, (state?.sessions || []).map(x => x.look)]);
    if (key === listKey) return;
    listKey = key;
    const scroll = list.scrollTop;
    const focus = list.contains(document.activeElement) ? document.activeElement.dataset.project : null;
    if (loading) list.innerHTML = '<p class="new-empty" role="status">Loading projects…</p>';
    else if (loadError) {
      list.innerHTML = '<button type="button" class="btn new-retry">Try again</button>';
      list.querySelector('button').addEventListener('click', loadProjects);
    } else if (!projects.length) list.innerHTML = '<p class="new-empty">No projects yet. Choose your projects folder in Settings › Projects.</p>';
    else {
      const matches = projects.filter(shown);
      const row = p => {
        const status = recent.get(p.name), cls = status === 'waiting' ? 'waiting' : status === 'busy' ? 'busy' : status === 'done' ? 'done' : 'unknown';
        return `<button type="button" class="pk" data-project="${P.esc(p.name)}" aria-pressed="${p.name === selected}"${starting ? ' disabled' : ''}>
          <span class="new-av"></span><span class="tx"><b title="${P.esc(p.name)}">${P.esc(p.name)}</b><code title="${P.esc(p.path)}">${P.esc(p.path)}</code></span>
          ${status ? `<span class="st ${cls}"><i></i>${status[0].toUpperCase() + status.slice(1)}</span>` : ''}</button>`;
      };
      const group = (label, rows) => rows.length ? `<div role="group" aria-label="${label}"><div class="gl">${label}</div>${rows.map(row).join('')}</div>` : '';
      list.innerHTML = matches.length
        ? group('Recent', matches.filter(p => recent.has(p.name))) + group('All projects', matches.filter(p => !recent.has(p.name)))
        : '<p class="new-empty">No matching projects</p>';
      list.querySelectorAll('[data-project]').forEach(b => {
        const n = b.dataset.project;
        b.querySelector('.new-av').replaceWith(P.stage(figOf(n, 'claude', recent.has(n) ? recent.get(n) : 'none'), 'avc'));
      });
    }
    list.scrollTop = scroll;
    if (focus != null) Array.from(list.querySelectorAll('[data-project]')).find(b => b.dataset.project === focus)?.focus({ preventScroll: true });
  }

  function renderChoice() {
    const p = chosen(), name = p?.name;
    const look = p ? R.newestLook(name, state?.sessions) : null;
    const nextChoice = JSON.stringify([p, agent, look, loading, starting]);
    if (choiceKey === nextChoice) return;
    choiceKey = nextChoice;
    heading.textContent = 'Who works on ';
    const hb = document.createElement('b'); hb.textContent = name || 'this project'; heading.append(hb);
    heading.title = heading.textContent;
    hint.textContent = '';
    if (p) {
      hint.append(K.platform === 'mac' ? 'Opens Terminal in ' : 'Opens Windows Terminal in ');
      const path = document.createElement('code');
      path.textContent = p.path; path.title = p.path;
      hint.append(path);
    }
    const label = starting ? 'Starting…' : name ? `Start ${agent === 'claude' ? 'Claude' : 'Codex'} in ${name}` : 'Start session';
    start.firstElementChild.textContent = label;
    start.title = label;
    start.disabled = loading || starting || !p;
    search.disabled = starting;
    const key = JSON.stringify([name, agent, look]);
    if (key !== cardKey) {
      cardKey = key;
      cards.querySelectorAll('[data-agent]').forEach(button => {
        const on = button.dataset.agent === agent;
        button.setAttribute('aria-pressed', String(on));
        button.querySelector('canvas').set(figOf(name, button.dataset.agent), on && p ? 'busy' : 'sit');
      });
    }
    cards.querySelectorAll('[data-agent]').forEach(b => { b.disabled = loading || starting || !p; });
    root.setAttribute('aria-busy', String(loading || starting));
  }

  async function loadProjects() {
    const request = ++revision;
    loading = true; loadError = ''; setError(''); renderList(); renderChoice();
    try {
      const result = await K.call('projects');
      if (request !== revision) return;
      projects = Array.isArray(result) ? result : [];
      const recent = recents();
      if (!chosen()) selected = projects.find(p => recent.has(p.name))?.name || projects[0]?.name || null;
    } catch (e) {
      if (request !== revision) return;
      projects = []; selected = null; loadError = `Could not load projects. ${message(e)}`;
      setError(loadError);
    } finally {
      if (request === revision) { loading = false; renderList(); renderChoice(); }
    }
  }

  async function launch(event) {
    event.preventDefault();
    const p = chosen();
    if (!p || loading || starting) return;
    const request = revision;
    starting = true; setError(''); renderList(); renderChoice();
    try {
      const result = await K.call('new_session', { project: p.name, agent });
      if (request !== revision) return;
      if (typeof result === 'string' && result) setError(result);
      else root.close();
    } catch (e) {
      if (request === revision) setError(`Could not start the session. ${message(e)}`);
    } finally {
      starting = false; renderList(); renderChoice();
    }
  }

  K.views.new = {
    sitter, // shared with the setup list (setup.js)
    mount(el) {
      root = el;
      root.innerHTML = `<form class="new">
        <header><h2 id="new-title">New session</h2><p>Pick a project, then who works on it.</p></header>
        <div class="nb"><div class="new-projects"><label class="search"><i class="ic" aria-hidden="true">&#xE721;</i><input type="search" placeholder="Search projects" aria-label="Search projects" autocomplete="off" autofocus></label>
          <div class="plist" aria-label="Projects"></div></div>
          <div class="agents"><h4></h4>${agents.map(([id, name, sub]) => `<button type="button" class="ag-c" data-agent="${id}" aria-pressed="${id === agent}"><span class="new-scene" aria-hidden="true"></span><span class="tx"><b>${P.esc(name)}</b><span>${P.esc(sub)}</span></span><span class="radio" aria-hidden="true"></span></button>`).join('')}</div></div>
        <p class="new-error" role="alert" hidden></p>
        <footer><span class="hint"></span><button type="button" class="btn ghost new-cancel">Cancel<kbd>Esc</kbd></button><button type="submit" class="btn prim new-start" disabled><span>Start session</span><kbd>&crarr;</kbd></button></footer>
      </form>`;
      cards = root.querySelector('.agents');
      cards.querySelectorAll('.new-scene').forEach(n => n.replaceWith(sitter()));
      root.setAttribute('aria-labelledby', 'new-title');
      search = root.querySelector('input'); list = root.querySelector('.plist');
      heading = cards.querySelector('h4');
      hint = root.querySelector('.hint'); error = root.querySelector('.new-error'); start = root.querySelector('.new-start');
      root.addEventListener('open', () => { search.value = ''; loadProjects(); });
      root.addEventListener('close', () => { ++revision; loading = false; });
      root.querySelector('.new-cancel').addEventListener('click', () => root.close());
      root.querySelector('form').addEventListener('submit', launch);
      search.addEventListener('input', () => { // keep the selection on a project the list still shows
        const m = ordered();
        if (m.length && !m.some(p => p.name === selected)) selected = m[0].name;
        renderList(); renderChoice();
      });
      search.addEventListener('keydown', event => { // ArrowUp/Down move the selection from the search field
        const d = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0, m = ordered();
        if (!d || !m.length || starting) return;
        event.preventDefault();
        const i = m.findIndex(p => p.name === selected);
        selected = m[Math.max(0, Math.min(m.length - 1, i + d))].name;
        renderList(); renderChoice();
        list.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'nearest' });
      });
      list.addEventListener('click', event => {
        const button = event.target.closest('[data-project]');
        if (!button || starting) return;
        selected = button.dataset.project; setError(''); renderList(); renderChoice();
      });
      cards.addEventListener('click', event => {
        const button = event.target.closest('[data-agent]');
        if (!button || starting) return;
        agent = button.dataset.agent; setError(''); renderChoice();
      });
      renderChoice();
    },
    update(next) {
      state = next;
      if (root?.open) { renderList(); renderChoice(); }
    },
  };
})();
