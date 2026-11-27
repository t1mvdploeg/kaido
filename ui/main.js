/* Main window: draws the 18 keys of every DeckView, sends them to the deck as JPEGs and forwards clicks.
   With the app's data layer it also applies the wardrobe and draws the icon next to the clock. */
(() => {
  const { drawSlot, toDeckJpeg, setWardrobe, drawTray, DEMO_VIEW, DEMO_PAGE, DEMO_CODEX_PAGE, DEMO_TRANSITIONS, DEMO_PICKER, DEMO_AGENT, DEMO_PATTERN } = window.KaidoRender;
  const tauri = window.__TAURI__;
  const grid = document.getElementById('deck'), footer = document.getElementById('footer');

  const canvases = Array.from({ length: 18 }, (_, slot) => {
    const c = document.createElement('canvas'); c.width = c.height = 85;
    if (tauri) { c.addEventListener('click', () => tauri.core.invoke('press', { slot })); c.title = 'Press this key'; c.style.cursor = 'pointer'; }
    grid.appendChild(c);
    return c;
  });

  let shown = null, live = null; // live: in a browser with the data layer, its sample state, so the footer agrees with the app
  let state = null, settings = null; // the last app:state and settings, for the side display
  let again = () => render(shown); // draws the last frame again; the browser rebuilds it from the demo
  const q = new URLSearchParams(location.search);
  const quietBtn = document.getElementById('quiet');
  function setQuiet(st) { // "Quiet · 47 min" while on; the chime and Kaido's answers are off
    const left = st.quiet_until_ms && st.quiet_until_ms > st.now_ms ? Math.ceil((st.quiet_until_ms - st.now_ms) / 60000) : 0;
    quietBtn.setAttribute('aria-pressed', left ? 'true' : 'false');
    quietBtn.textContent = left ? `Quiet · ${left} min` : 'Quiet';
  }
  function setFooter() {
    const c = live ? live.connected : shown.connected, n = live ? live.sessions.length : shown.sessions;
    footer.textContent = `${c ? 'Deck connected' : 'Deck not connected'} · ${n} session${n === 1 ? '' : 's'}`;
  }
  // who draws a key, in the contract's order: the limit warning (side display), the screensaver, the widget, else drawSlot
  function drawKey(ctx, slot, i, view) {
    const W = window.KaidoWarning, V = window.KaidoSaver, St = window.KaidoStrip;
    if (W && St && V && state) {
      if (i % 6 === 5 && slot.kind !== 'pattern' && W.draw(ctx, (i - 5) / 6, state, view.tick, !view.saver)) return;
      if (view.saver) return V.draw(ctx, i, view.saver);
      if (slot.kind === 'widget') return St.draw(ctx, slot.id, slot.part, St.data(state, settings), view.tick);
    }
    drawSlot(ctx, slot, view.tick, view.flash && view.flash.slot === i ? view.flash.age : null);
  }
  function render(view) {
    shown = view;
    canvases.forEach((c, i) => drawKey(c.getContext('2d', { willReadFrequently: true }), view.slots[i] || { kind: 'blank' }, i, view));
    setFooter();
    // the case covers about 7 px on the left of the side display (keys 5, 11, 17) and none on the right (Tim, 11 nov):
    // 3 px to the right puts the middle of the picture in the middle of what you see; x 4..81 stays visible (KaidoStrip.kit.VIS)
    if (tauri) tauri.core.invoke('deck_frame', { keys: canvases.map((c, i) => toDeckJpeg(c, i % 6 === 5 ? 3 : 0)) });
  }

  // icon next to the clock: only redrawn and sent when the picture or the tooltip changed
  const tray = document.createElement('canvas'); tray.width = tray.height = 32;
  let lastTray = '';
  function updateTray(app, state) {
    const n = { waiting: 0, busy: 0 };
    for (const s of state.sessions) if (s.state in n) n[s.state]++;
    const done = state.sessions.length - n.waiting - n.busy;
    drawTray(tray, { ...n, done });
    const parts = ['Kaido', ...['waiting', 'busy'].filter(k => n[k]).map(k => `${n[k]} ${k}`)];
    const over = (state.warn || []).map(k => state.limits[k] && state.limits[k].percent).filter(p => p != null);
    if (over.length) parts.push(`limit ${Math.round(Math.max(...over))}%`);
    const tooltip = parts.join(' · ');
    const rgba = btoa(String.fromCharCode(...tray.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, 32, 32).data));
    if (rgba + tooltip === lastTray) return;
    lastTray = rgba + tooltip;
    app.call('tray_icon', { rgba, size: 32, tooltip });
  }

  // without the data layer (window.KaidoApp) the deck is drawn as before, without wardrobe or icon
  function hookApp() {
    const app = window.KaidoApp;
    if (!app) return;
    app.onSettings(s => {
      settings = s; setWardrobe(s && s.wardrobe);
      if (window.KaidoStrip) window.KaidoStrip.setSeam(!tauri && q.has('seam') ? q.get('seam') : s && s.strip_seam);
      if (shown) again();
    });
    quietBtn.addEventListener('click', () => app.call('set_quiet', { on: quietBtn.getAttribute('aria-pressed') !== 'true' }));
    app.onState(setQuiet);
    if (tauri) app.onState(s => { state = s; updateTray(app, s); });
    else app.onState(s => { state = live = s; if (shown) again(); }); // the first state comes after the first frame
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', hookApp); else hookApp();

  if (tauri) {
    tauri.event.listen('deck:render', e => render(e.payload));
  } else { // opened in a plain browser: animate the demo at the deck's 3 frames per second
    if (window.KaidoStrip && q.has('seam')) window.KaidoStrip.setSeam(q.get('seam'));
    const part = (s, i) => i % 6 === 5 ? { kind: 'widget', id: q.get('w') || 'a3', part: (i - 5) / 6 } : s;
    const cast = () => (state ? state.sessions : []).slice(0, 5).map(s => ({ agent: s.agent, project: s.project, name: s.name, look: s.look }));
    const pages = {
      strip: tick => ({ ...DEMO_VIEW, tick, slots: DEMO_VIEW.slots.map(part) }), // ?page=strip&w=<id>
      saver: tick => ({ ...DEMO_VIEW, tick, saver: { kind: q.get('s') || 'dance', frame: tick, cast: cast() } }), // ?page=saver&s=<kind>
    };
    const demo = pages[q.get('page')] || { detail: DEMO_PAGE, codex: DEMO_CODEX_PAGE, transitions: DEMO_TRANSITIONS, picker: DEMO_PICKER, agent: DEMO_AGENT, pattern: DEMO_PATTERN }[q.get('page')] || DEMO_VIEW;
    const at = tick => typeof demo === 'function' ? demo(tick) : { ...demo, tick, slots: demo === DEMO_VIEW && q.has('quiet') ? demo.slots.map((k, i) => i === 16 ? { ...k, sub: '47 min', active: true } : k) : demo.slots };
    again = () => render(at(shown.tick));
    if (q.has('tick')) render(at(Number(q.get('tick')))); // one fixed frame, for screenshots
    else { let tick = 0; render(at(0)); setInterval(() => render(at(++tick)), 333); }
  }
})();
