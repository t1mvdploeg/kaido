/* The Sidekicks window (pets.html): builds the scene from the last state and settings, draws it on every tick,
   tells Rust where a click must land, and handles click, drag, the right-click menu and the hover card.
   The drawing itself lives in pets/draw.js. */
(() => {
  const K = window.KaidoApp, D = window.KaidoPetsDraw;
  if (!K || !D) return;
  const P = K.parts;
  document.documentElement.dataset.theme = 'dark'; // the cards float over the desktop and are always dark
  const cv = document.getElementById('pets'), ctx = cv.getContext('2d');
  const card = document.getElementById('card'), menu = document.getElementById('menu');
  if (K.demo) document.body.classList.add('demo');

  let state = null, tick = 0, hover = null, rects = [], solid = '', hold = null, menuPid = null, scale = null, size = D, want = null;
  const session = pid => state && state.sessions.find(s => s.pid === pid);
  const age = s => s.started_ms || Number.MAX_SAFE_INTEGER;

  function scene() {
    const list = state ? [...state.sessions].sort((a, b) => age(a) - age(b) || a.pid - b.pid) : [];
    const figures = list.map(s => {
      const t = P.look(s); // parts.js keeps KaidoRender.setWardrobe in step with the settings
      return { pid: s.pid, agent: s.agent, state: s.state, name: s.name, project: s.project, accessory: t.accessory, color: t.color };
    });
    const b = state && state.bubbles && state.bubbles[0], bs = b && session(b.pid);
    const bubble = b && (bs || b.kind === 'limit') ? { pid: b.pid, kind: b.kind, name: bs ? bs.name : null, text: b.text } : null;
    return { tick, now_ms: state ? state.now_ms : 0, scale, width: size.width, figures, bubble, hover };
  }

  function frame() {
    const dpr = window.devicePixelRatio || 1, w = Math.round(size.width * dpr), h = Math.round(size.height * dpr);
    if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
    ctx.setTransform(w / size.width, 0, 0, h / size.height, 0, 0);
    rects = D.draw(ctx, scene());
    if (!card.hidden) place(card, hover);
    if (!menu.hidden) place(menu, menuPid);
    sendSolid();
  }

  // the drawn areas plus the open menu, in screen pixels; only sent when they changed
  function sendSolid() {
    const dpr = window.devicePixelRatio || 1, list = rects.map(r => [r.x, r.y, r.w, r.h]);
    if (!menu.hidden) { const m = menu.getBoundingClientRect(); list.push([m.left, m.top, m.width, m.height]); }
    const px = list.slice(0, 64).map(r => r.map(v => Math.round(v * dpr))), key = JSON.stringify(px);
    if (key !== solid) { solid = key; K.call('pets_solid', { rects: px }); }
  }

  const hitAt = (x, y) => {
    for (let i = rects.length - 1; i >= 0; i--) { // the bubble comes last and lies on top
      const r = rects[i];
      if (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h) return r;
    }
    return null;
  };
  const hit = e => hitAt(e.clientX, e.clientY);

  // above the figure, kept inside the window
  function place(node, pid) {
    const r = rects.find(x => x.pid === pid);
    if (!r) return;
    const w = node.offsetWidth, h = node.offsetHeight;
    node.style.left = Math.max(4, Math.min(size.width - w - 4, Math.round(r.x + r.w / 2 - w / 2))) + 'px';
    node.style.top = Math.max(4, r.y - h - 4) + 'px';
  }

  const el = (tag, text) => { const n = document.createElement(tag); n.textContent = text; return n; };
  function showCard() {
    const s = hover != null && session(hover);
    if (!s || (hold && hold.drag) || !menu.hidden) { card.hidden = true; return; }
    card.replaceChildren(el('b', s.name), el('span', P.stateText(s, state.now_ms)), el('p', s.ask ? s.ask.text : s.line || ''));
    card.className = 'pcard st-' + s.state;
    card.hidden = false;
    place(card, s.pid);
  }
  function setHover(pid) {
    if (pid === hover) return;
    hover = pid; showCard(); frame();
  }

  // ---- the menu ----
  function renderMenu() {
    const s = session(menuPid);
    if (!s) return closeMenu();
    const key = s.ask ? String(s.ask.id) : '';
    if (menu.dataset.ask === key) return; // unchanged: keep the focus where it is
    const had = menu.contains(document.activeElement);
    menu.dataset.ask = key;
    menu.innerHTML = (s.ask ? '<button class="btn approve" data-allow="1">Approve</button><button class="btn deny" data-allow="0">Deny</button>' : '')
      + '<button class="btn" data-open>Open window</button>';
    if (had) menu.querySelector('button').focus();
  }
  function openMenu(pid) {
    menuPid = pid; delete menu.dataset.ask;
    card.hidden = true; menu.hidden = false;
    renderMenu();
    place(menu, pid);
    menu.querySelector('button').focus();
    sendSolid();
  }
  function closeMenu() {
    if (menu.hidden) return;
    menu.hidden = true; menuPid = null;
    sendSolid(); showCard();
  }
  menu.addEventListener('click', e => {
    const b = e.target.closest('button'), s = session(menuPid);
    if (!b) return;
    if (s && 'open' in b.dataset) K.call('focus_session', { pid: s.pid });
    else if (s && s.ask) K.call('decide', { ask: s.ask.id, allow: b.dataset.allow === '1' });
    closeMenu();
  });
  document.addEventListener('keydown', e => { if (e.key === 'Escape') closeMenu(); });
  document.addEventListener('pointerdown', e => { if (!menu.contains(e.target)) closeMenu(); }, true);
  window.addEventListener('blur', closeMenu);
  document.addEventListener('contextmenu', e => {
    e.preventDefault();
    const r = e.target === cv && hit(e);
    if (r && session(r.pid)) openMenu(r.pid);
  });

  // ---- click and drag ----
  cv.addEventListener('pointerdown', e => {
    const r = hit(e);
    if (!r) return;
    cv.setPointerCapture(e.pointerId);
    hold = { pid: r.pid, more: r.more, button: e.button, x: e.screenX, y: e.screenY, grab: e.clientX, drag: false };
    K.call('pets_hold', { on: true });
  });
  cv.addEventListener('pointermove', e => {
    if (!hold) return setHover((hit(e) || {}).pid ?? null);
    if (!hold.drag && hold.button === 0 && Math.hypot(e.screenX - hold.x, e.screenY - hold.y) > 4) { hold.drag = true; showCard(); }
    if (hold.drag) K.call('pets_drag', { x: e.screenX - hold.grab });
  });
  const release = e => {
    if (!hold) return;
    const h = hold; hold = null;
    K.call('pets_hold', { on: false });
    if (h.drag) K.call('pets_drop', {});
    else if (e.type === 'pointerup' && h.button === 0 && h.more) K.call('show_main', { view: null });
    else if (e.type === 'pointerup' && h.button === 0 && session(h.pid)) K.call('focus_session', { pid: h.pid });
    showCard();
  };
  cv.addEventListener('pointerup', release);
  cv.addEventListener('pointercancel', release);
  cv.addEventListener('pointerleave', () => { if (!hold) setHover(null); });
  if (window.__TAURI__) window.__TAURI__.event.listen('pets:over', e => { if (!e.payload) setHover(null); });
  // Mac: Rust sends the cursor while it is over a figure (no mouse moves reach an inactive app's window)
  if (window.__TAURI__) window.__TAURI__.event.listen('pets:cursor', e => { if (!hold) setHover((hitAt(e.payload[0], e.payload[1]) || {}).pid ?? null); });

  K.onState(s => { state = s; if (!menu.hidden) renderMenu(); showCard(); frame(); });
  K.onTick(t => { tick = t; frame(); });
  // the window follows the size setting; Rust shows it only after the first pets_ready, so that waits for the settings
  K.onSettings(st => {
    if (!st || st.pets_scale === want) return;
    want = st.pets_scale;
    const next = D.size(want); next.width = Math.min(next.width, screen.availWidth); // never wider than the screen
    closeMenu();
    // the canvas follows only once Rust has resized the window, so no frame is drawn too big for it
    Promise.resolve(K.call('pets_ready', { width: next.width, height: next.height })).then(() => {
      scale = want; size = next;
      cv.style.width = size.width + 'px'; cv.style.height = size.height + 'px';
      document.body.style.setProperty('--pets-h', size.height + 'px');
      frame();
    });
  });
})();
