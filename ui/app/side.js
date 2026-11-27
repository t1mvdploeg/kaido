/* Side display settings. Each widget owns all three squares; selected widgets take turns. */
(() => {
  const K = window.KaidoApp, strip = window.KaidoStrip;
  if (!K || !strip) return;
  const WIDGETS = strip.WIDGETS;
  const MINUTES = [1, 2, 5, 10, 15, 30, 60];
  let root, els, state, settings, draft = null, hovered = null, focused = null, lastEnabled = null, tick = 0;
  const current = () => ({ ...settings, ...draft });
  const picked = s => WIDGETS.filter(w => s.widgets.includes(w.id)).map(w => w.id);
  const adjacent = (value, direction) => direction > 0
    ? MINUTES.find(m => m > value) : [...MINUTES].reverse().find(m => m < value);

  function preview() {
    if (!root || !settings || !state || !root.getClientRects().length) return;
    const rect = root.getBoundingClientRect();
    if (rect.bottom <= 0 || rect.top >= window.innerHeight) return;
    const s = current(), ids = picked(s);
    const id = hovered || focused || (ids.includes(lastEnabled) ? lastEnabled : ids[0]);
    const widget = WIDGETS.find(w => w.id === id);
    els.name.textContent = widget ? 'now: ' + widget.name : 'Nothing picked';
    els.preview.setAttribute('aria-label', widget ? widget.name + ' preview' : 'Side display is black');
    els.strip.style.gap = s.strip_seam + 'px';
    strip.setSeam(s.strip_seam); // the seam is shared with the deck: back to the saved one before the deck draws again
    const data = strip.data(state, s);
    els.canvases.forEach((c, part) => strip.draw(c.getContext('2d'), id, part, data, tick));
    strip.setSeam(settings.strip_seam);
  }

  function sync() {
    if (!settings) return;
    const s = current(), ids = picked(s), rotating = ids.length > 1;
    root.setAttribute('aria-busy', String(!!draft));
    root.querySelectorAll('[data-widget]').forEach(b => {
      b.setAttribute('aria-checked', String(ids.includes(b.dataset.widget)));
      b.classList.toggle('on', ids.includes(b.dataset.widget));
      b.disabled = !!draft;
    });
    els.minutes.textContent = s.widget_rotate_min + ' min';
    root.querySelectorAll('[data-rotate]').forEach(b => {
      b.disabled = !!draft || !rotating || adjacent(s.widget_rotate_min, Number(b.dataset.rotate)) == null;
    });
    els.rotation.classList.toggle('off', !rotating);
    els.hint.hidden = rotating;
    const name = id => WIDGETS.find(w => w.id === id).name, b = t => '<b>' + K.parts.esc(t) + '</b>';
    els.cap.innerHTML = !ids.length ? 'Nothing picked: the side display stays black.'
      : !rotating ? b(name(ids[0])) + ' is the only one picked, so it stays.'
      : b(name(ids[0])) + ' takes turns with ' + ids.slice(1).map(name).join(' and ') + '.';
    preview();
  }

  async function save(patch) {
    const previousEnabled = lastEnabled;
    if (patch.widgets) lastEnabled = patch.widgets.find(id => !current().widgets.includes(id)) || lastEnabled;
    draft = patch;
    els.error.hidden = true;
    sync();
    // Send the latest whole SettingsIn, preserving fields owned by other settings screens.
    const { autostart, ...rest } = current();
    try {
      const saved = await K.call('save_settings', { settings: { ...rest, api_key: null } });
      if (saved && typeof saved === 'object') settings = saved;
      else settings = { ...settings, ...patch };
    } catch (e) {
      lastEnabled = previousEnabled;
      els.error.textContent = 'Could not save the side display: ' + String((e && e.message) || e);
      els.error.hidden = false;
    } finally {
      draft = null;
      sync();
    }
  }

  function mount(el) {
    root = el;
    const esc = K.parts.esc;
    const groups = [...new Set(WIDGETS.map(w => w.group))];
    const rows = g => WIDGETS.filter(w => w.group === g).map(w => `<div class="set widget-row" data-preview="${esc(w.id)}"><div class="lb"><b>${esc(w.name)}</b><small id="side-description-${esc(w.id)}">${esc(w.text)}</small></div>
      <div class="ctl"><button class="sw" type="button" role="switch" aria-label="${esc(w.name)}" aria-describedby="side-description-${esc(w.id)}" aria-checked="false" data-widget="${esc(w.id)}" disabled></button></div></div>`).join('');
    const block = g => `<section class="blk" aria-labelledby="side-g-${esc(g)}"><div class="sh" id="side-g-${esc(g)}">${esc(g)}</div><div class="list">${rows(g)}</div></section>`;
    el.innerHTML = `<div class="side">
      <div class="col">${block(groups[0])}${block(groups[1])}</div>
      <div class="col">${block(groups[2])}<section class="blk"><div class="sh">Rotation</div><div class="list"><div class="set rotation"><div class="lb"><b>Change every</b><small id="side-rotate-hint">Pick two or more to take turns.</small></div>
        <div class="ctl" role="group" aria-label="Change every" aria-describedby="side-rotate-hint"><button class="btn icon" type="button" data-rotate="-1" aria-label="Change widgets sooner" disabled>&minus;</button><output class="mins" aria-live="polite"></output><button class="btn icon" type="button" data-rotate="1" aria-label="Change widgets later" disabled>+</button></div></div></div></section></div>
      <figure class="col side-preview" role="img" aria-label="Side display preview"><div class="sh">Preview<span class="r"></span></div>
        <div class="dev"><div class="prev">${[0, 1, 2].map(() => '<canvas width="85" height="85" aria-hidden="true"></canvas>').join('')}</div></div><figcaption class="cap2"></figcaption></figure>
      <p class="side-err gnote" role="alert" hidden></p></div>`;
    els = { preview: el.querySelector('.side-preview'), strip: el.querySelector('.prev'), name: el.querySelector('.sh .r'), cap: el.querySelector('figcaption'),
      canvases: [...el.querySelectorAll('canvas')], rotation: el.querySelector('.rotation'), minutes: el.querySelector('output'),
      hint: el.querySelector('#side-rotate-hint'), error: el.querySelector('.side-err') };
    el.addEventListener('click', e => {
      const b = e.target.closest('button');
      if (!b || !root.contains(b) || !settings || draft || b.disabled) return;
      const s = current();
      if (b.dataset.widget) {
        const id = b.dataset.widget, ids = picked(s);
        const widgets = WIDGETS.filter(w => w.id === id ? !ids.includes(id) : ids.includes(w.id)).map(w => w.id);
        save({ widgets });
      } else if (b.dataset.rotate) {
        const value = adjacent(s.widget_rotate_min, Number(b.dataset.rotate));
        if (picked(s).length > 1 && value != null) save({ widget_rotate_min: value });
      }
    });
    el.addEventListener('mouseover', e => {
      const row = e.target.closest('[data-preview]');
      hovered = row ? row.dataset.preview : null;
      preview();
    });
    el.addEventListener('mouseleave', () => { hovered = null; preview(); });
    el.addEventListener('focusin', e => { focused = e.target.dataset.widget || null; preview(); });
    el.addEventListener('focusout', e => { focused = e.relatedTarget && root.contains(e.relatedTarget) ? e.relatedTarget.dataset.widget || null : null; preview(); });
    K.onTick(t => { tick = t; preview(); });
  }

  function update(s, latest) {
    state = s;
    settings = latest;
    sync();
  }

  K.views.side = { mount, update };
})();
