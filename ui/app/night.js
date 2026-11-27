/* Night mode settings: the quiet window. The deck, chime and screensaver follow it in Rust. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  let root, els, state, settings, busy = false, tick = 0;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const hhmm = m => String(Math.floor(m / 60) % 24).padStart(2, '0') + ':' + String(m % 60).padStart(2, '0');
  const minutes = v => { const t = /^([01]?\d|2[0-3]):([0-5]\d)$/.exec(String(v).trim()); return t ? +t[1] * 60 + +t[2] : null; }; // 24-hour HH:MM, whatever the locale
  // Same rule as night.rs, for the status line only.
  const inside = (now, s, e) => s === e ? false : s < e ? now >= s && now < e : now >= s || now < e;

  // The sky of the deck at night (settings-nieuw/stage.js): it is the physical screen, so its colours are the same in both themes.
  const W = 360, H = 300, FOOT = 252, CX = [70, 180, 290];
  const STARS = Array.from({ length: 40 }, (_, i) => { const h = Math.imul(i + 7, 2654435761) >>> 0; return [h % 356, (h >>> 9) % 170, (h >>> 18) % 3]; });
  const MOON = ['...ooo..', '.ooo....', 'ooo.....', 'ooo.....', 'ooo.....', 'ooo.....', '.ooo....', '...ooo..'];
  const FILL = [['claude', 'harbor-tool'], ['codex', 'wine-notes'], ['claude', 'trail-map']];
  // the sleepers: the first three sessions, completed with sample ones so there are always three
  const sleepers = () => {
    const real = ((state && state.sessions) || []).slice(0, 3).map(s => ({ agent: s.agent, project: s.project || s.name, look: s.look }));
    return CX.map((_, i) => real[i] || { agent: FILL[i][0], project: FILL[i][1], look: 'night-' + i });
  };
  function paint() {
    const D = window.KaidoPetsDraw;
    if (!D || !root || !root.getClientRects().length) return;
    const ctx = els.canvas.getContext('2d'), tok = K.parts.tok;
    const g = ctx.createLinearGradient(0, 0, 0, H); g.addColorStop(0, '#0b1124'); g.addColorStop(1, '#05060b');
    ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
    for (const [x, y, b] of STARS) { ctx.fillStyle = ['#3a4466', '#6b7699', '#c9d2f0'][(b + Math.floor(tick / 6) + x) % 3 === 0 && !still ? 2 : b]; ctx.fillRect(x, y, 2, 2); }
    D.sprite(ctx, MOON, 276, 30, 5, { o: '#e9e3c9' });
    ctx.fillStyle = tok('deck-bg'); ctx.fillRect(0, FOOT, W, H - FOOT); ctx.fillStyle = 'rgba(255,255,255,.06)'; ctx.fillRect(0, FOOT, W, 1);
    sleepers().forEach((s, i) => {
      D.glow(ctx, CX[i], FOOT, 54, tok('glow-done'), .35);
      D.figure(ctx, K.parts.look(s), 'done', still ? i : Math.floor(tick / 3) + i, { cx: CX[i], foot: FOOT, s: 3, out: tok('fig-outline'), zzc: [tok('zz-1'), tok('zz-2')] });
    });
  }

  function sync() {
    if (!settings) return;
    const on = !!settings.night;
    els.sw.setAttribute('aria-checked', String(on));
    els.sw.classList.toggle('on', on);
    if (document.activeElement !== els.from) els.from.value = hhmm(settings.night_start_min);
    if (document.activeElement !== els.until) els.until.value = hhmm(settings.night_end_min);
    [els.sw, els.from, els.until].forEach(c => { c.disabled = busy; });
    els.times.forEach(r => r.classList.toggle('off', !on));
    const d = new Date(), now = d.getHours() * 60 + d.getMinutes();
    const live = on && inside(now, settings.night_start_min, settings.night_end_min);
    els.range.textContent = hhmm(settings.night_start_min) + ' to ' + hhmm(settings.night_end_min);
    // the shell defines settingsHead after the first (synchronous) demo update: try again right after
    if (!K.settingsHead) return void setTimeout(sync, 0);
    K.settingsHead('night', on ? { big: live ? 'Active now' : 'Starts at ' + hhmm(settings.night_start_min), small: 'until ' + hhmm(settings.night_end_min), dot: live ? 'on' : 'off' }
      : { big: 'Off', small: '', dot: 'off' });
    paint();
  }

  async function save(patch) {
    busy = true; els.error.hidden = true; sync();
    const { autostart, ...rest } = { ...settings, ...patch };
    try {
      const saved = await K.call('save_settings', { settings: { ...rest, api_key: null } });
      settings = saved && typeof saved === 'object' ? saved : { ...settings, ...patch };
    } catch (e) {
      els.error.textContent = 'Could not save night mode: ' + String((e && e.message) || e);
      els.error.hidden = false;
    } finally { busy = false; sync(); }
  }

  function mount(el) {
    root = el;
    const clock = '<i class="ic">&#xE823;</i>';
    el.innerHTML = `<div class="night"><div class="col"><section class="blk" aria-labelledby="h-night"><div class="sh" id="h-night">Night</div><div class="list">
      <div class="set"><div class="lb"><b>Night mode</b></div><div class="ctl"><button class="sw" type="button" role="switch" aria-checked="false" aria-label="Night mode" disabled></button></div></div>
      <div class="set times"><div class="lb"><b>From</b><small>Dims over the first 5 minutes.</small></div><div class="ctl"><label class="in">${clock}<input type="text" class="from" aria-label="From" inputmode="numeric" maxlength="5" placeholder="HH:MM" disabled></label></div></div>
      <div class="set times"><div class="lb"><b>Until</b><small>Brightness comes back over 5 minutes.</small></div><div class="ctl"><label class="in">${clock}<input type="text" class="until" aria-label="Until" inputmode="numeric" maxlength="5" placeholder="HH:MM" disabled></label></div></div></div>
      <p class="gnote">Dims the deck to 10%, mutes the chime and keeps the screensaver off.</p></section></div>
      <figure class="col night-stage" role="img" aria-label="The deck at night: three sleeping figures under the moon"><div class="sh">At night<span class="r range"></span></div>
        <div class="nights dev"><canvas width="${W}" height="${H}" aria-hidden="true"></canvas></div><figcaption class="cap2">The deck at 10%, no chime, no screensaver.</figcaption></figure>
      <p class="night-err gnote" role="alert" hidden></p></div>`;
    els = { sw: el.querySelector('.sw'), from: el.querySelector('.from'), until: el.querySelector('.until'), times: [...el.querySelectorAll('.times')],
      canvas: el.querySelector('canvas'), range: el.querySelector('.range'), error: el.querySelector('.night-err') };
    els.sw.addEventListener('click', () => { if (settings && !busy) save({ night: !settings.night }); });
    for (const [c, k] of [[els.from, 'night_start_min'], [els.until, 'night_end_min']]) {
      c.addEventListener('change', () => { const m = minutes(c.value); if (m == null) sync(); else if (settings && !busy) save({ [k]: m }); });
    }
    setInterval(sync, 30000);
    K.onTick(t => { tick = t; paint(); });
  }

  function update(s, latest) { state = s; settings = latest; sync(); }

  K.views.night = { mount, update };
})();
