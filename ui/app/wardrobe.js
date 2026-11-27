/* Wardrobe: every session wears a random look; Pin a look fixes
   one per project. Left the projects, right the look, a preview of three sessions, the accessories and the colours.
   Every choice saves at once with the whole settings; the deck follows through settings:changed.
   Registers KaidoApp.views.wardrobe = { mount(el), update(state, settings) }, mounted in #view-wardrobe. */
(() => {
  const K = window.KaidoApp, KR = window.KaidoRender;
  if (!K || !KR) return;
  const P = () => K.parts;
  const ACC_NAME = { none: 'None', chefhat: 'Chef hat', cap: 'Cap', headphones: 'Headphones', crown: 'Crown', vikinghelmet: 'Viking helmet', bow: 'Bow', glasses: 'Glasses', sunglasses: 'Sunglasses', scarf: 'Scarf', flower: 'Flower', antenna: 'Antenna', partyhat: 'Party hat', beanie: 'Beanie', coffee: 'Coffee' };
  const COLOR_NAME = { '#e5534b': 'Red', '#4f7fe8': 'Blue', '#3fbf6f': 'Green', '#f2c230': 'Yellow', '#9b5ae8': 'Purple', '#2ec4b6': 'Teal', '#f08a3a': 'Orange', '#ef6fb0': 'Pink' };
  const STATES = ['busy', 'waiting', 'done'];
  const IC = { pin: '&#xE718;', unpin: '&#xE77A;', random: '&#xE8B1;' };
  let headNow; // the shell defines settingsHead after the first demo update; the latest summary wins
  const head = (c, h) => { headNow = h; if (K.settingsHead) K.settingsHead(c, h); else setTimeout(() => K.settingsHead(c, headNow), 0); };
  const cap = s => s[0].toUpperCase() + s.slice(1);

  let root, els, settings = null, sessions = [], projects = [], sel = null;
  let sigList = '', sigLook = '', sigKast = '';

  // sessions' projects first, then the ones with their own look, then the rest of your projects
  function list() {
    const out = new Map();
    for (const s of sessions) { const p = s.project || s.name; if (p && !out.has(p)) out.set(p, s); }
    for (const p of Object.keys((settings && settings.wardrobe) || {})) if (!out.has(p)) out.set(p, null);
    for (const p of projects) if (!out.has(p.name)) out.set(p.name, null);
    return [...out].map(([name, s]) => ({ name, agent: s && s.agent === 'codex' ? 'codex' : 'claude' }));
  }
  // three look keys of one project that differ in accessory, for "three sessions, three looks"
  function threeLooks(project) {
    const keys = [], used = new Set();
    for (let j = 0; j < 80 && keys.length < 3; j++) {
      const key = `${project}-preview-${j}`, a = KR.traits(project, key).accessory;
      if (!used.has(a)) { used.add(a); keys.push(key); }
    }
    return keys;
  }

  function mount(el) {
    root = el;
    el.innerHTML = `<section class="wardrobe" aria-label="Wardrobe"><div class="ward">
      <div class="col"><div class="sh"><span>Projects</span><span class="r pcount"></span></div><div class="list projs" role="group" aria-label="Projects"></div></div>
      <div class="col">
        <div class="blk"><div class="sh"><span>Look</span><span class="r"><code class="lproj"></code></span></div><div class="list lookrow"></div></div>
        <div class="blk"><div class="sh"><span>Preview</span><span class="r pcap"></span></div><div class="podium"></div></div>
        <div class="kast"></div>
      </div></div>
      <p class="werr toast" role="alert" hidden></p></section>`;
    const q = s => el.querySelector(s);
    els = { ward: q('.ward'), projs: q('.projs'), pcount: q('.pcount'), lproj: q('.lproj'), look: q('.lookrow'), pcap: q('.pcap'), podium: q('.podium'), kast: q('.kast'), err: q('.werr') };
    el.addEventListener('click', onClick);
    K.call('projects').then(p => { projects = Array.isArray(p) ? p : []; render(); }, () => {}); // without a projects folder: sessions and own looks only
  }

  function update(state, s) {
    sessions = state.sessions || [];
    settings = s;
    render();
  }

  function render() {
    if (!settings) return;
    const items = list(), ward = settings.wardrobe || {};
    if (!items.some(i => i.name === sel)) sel = items.length ? items[0].name : null;
    const pinnedN = items.filter(i => ward[i.name]).length;
    head('wardrobe', { big: `${items.length} project${items.length === 1 ? '' : 's'}`, small: `${pinnedN} with a pinned look` });
    els.pcount.textContent = items.length;
    const focus = document.activeElement && root.contains(document.activeElement) ? document.activeElement.dataset : null;
    const esc = P().esc;

    const sl = JSON.stringify([items.map(i => [i.name, i.agent]), sel, JSON.stringify(ward)]);
    if (sl !== sigList) {
      sigList = sl;
      els.projs.replaceChildren();
      if (!items.length) els.projs.innerHTML = '<p class="none">No projects yet. Start a session and its project shows up here.</p>';
      for (const i of items) {
        const t = ward[i.name] ? KR.traits(i.name) : null, b = document.createElement('button');
        b.type = 'button'; b.className = 'prj' + (i.name === sel ? ' on' : ''); b.dataset.proj = i.name; b.title = i.name;
        b.setAttribute('aria-pressed', String(i.name === sel));
        if (t) b.append(P().figure(i.agent, t.accessory, t.color));
        else b.insertAdjacentHTML('beforeend', `<span class="rnd"><i class="ic">${IC.random}</i></span>`);
        b.insertAdjacentHTML('beforeend', `<div class="tx"><b>${esc(i.name)}</b><small>${t ? `Pinned · ${ACC_NAME[t.accessory] || esc(t.accessory)} · ${COLOR_NAME[t.color] || t.color}` : 'Random'}</small></div>${t ? `<i class="ic">${IC.pin}</i>` : ''}`);
        els.projs.append(b);
      }
    }
    els.ward.classList.toggle('empty', !items.length);

    const cur = items.find(i => i.name === sel), pinned = !!(cur && ward[cur.name]), t = cur ? KR.traits(cur.name) : null;
    const sk = JSON.stringify([sel, cur && cur.agent, pinned, t]);
    if (sk !== sigLook) {
      sigLook = sk;
      els.look.replaceChildren(); els.podium.replaceChildren();
      els.lproj.textContent = cur ? cur.name : '';
      els.pcap.textContent = pinned ? '' : 'three sessions, three looks';
      if (cur) {
        const n = esc(cur.name);
        els.look.innerHTML = pinned
          ? `<div class="set look"><div class="lb"><b><i class="ic">${IC.pin}</i>Pinned look</b><small>Every session in ${n} wears this look, Claude and Codex alike.</small></div><div class="ctl"><button type="button" class="btn" data-act="unpin"><i class="ic">${IC.unpin}</i>Unpin</button></div></div>`
          : `<div class="set look"><div class="lb"><b><i class="ic">${IC.random}</i>Random look</b><small>Every new session in ${n} gets a look of its own.</small></div><div class="ctl"><button type="button" class="btn prim" data-act="pin"><i class="ic">${IC.pin}</i>Pin a look</button></div></div>`;
        const keys = threeLooks(cur.name), sess = i => ({ agent: cur.agent, state: STATES[i], project: cur.name, name: cur.name, pid: i + 1, look: keys[i] || keys[0] });
        STATES.forEach((st, i) => {
          const f = document.createElement('div'); f.className = 'pf';
          f.append(P().stage(sess(i), 'bigc'), cap(st));
          els.podium.append(f);
        });
        const ok = document.createElement('div'); ok.className = 'onkey';
        ok.append(P().key(() => ({ kind: 'session', agent: cur.agent, state: 'busy', name: cur.name, project: cur.name, look: keys[0] })), 'On the deck');
        const who = document.createElement('div'); who.className = 'who';
        who.innerHTML = `<b>${n}</b><span>${pinned ? `${ACC_NAME[t.accessory] || esc(t.accessory)} · ${COLOR_NAME[t.color] || t.color}` : 'A new look per session'}</span>`;
        els.podium.append(ok, who);
      }
    }

    const sc = JSON.stringify([sel, cur && cur.agent, pinned, t]);
    if (sc !== sigKast) {
      sigKast = sc;
      els.kast.replaceChildren();
      if (cur) {
        const off = pinned ? '' : ' off', dis = pinned ? '' : ' disabled';
        els.kast.innerHTML = `<div class="blk${off}"><div class="sh"><span>Accessory${pinned ? ` <b>${ACC_NAME[t.accessory] || esc(t.accessory)}</b>` : ''}</span></div><div class="accs" role="group" aria-label="Accessory"></div></div>
          <div class="blk${off}"><div class="sh"><span>Colour${pinned ? ` <b>${COLOR_NAME[t.color] || t.color}</b>` : ''}</span></div><div class="cols-row" role="group" aria-label="Colour">${KR.COLORS.map(c => `<button type="button" class="swc${pinned && c === t.color ? ' on' : ''}" data-color="${c}" style="background:${c}" aria-label="${COLOR_NAME[c] || c}" title="${COLOR_NAME[c] || c}" aria-pressed="${pinned && c === t.color}"${dis}></button>`).join('')}</div></div>
          <p class="gnote">${pinned ? 'The deck and the Sidekicks follow right away.' : 'Pin a look to choose its accessory and colour; it starts from the look of the newest session.'}</p>`;
        const accs = els.kast.querySelector('.accs');
        for (const a of ['none', ...KR.ACCESSORIES]) {
          const b = document.createElement('button'), on = pinned && a === t.accessory;
          b.type = 'button'; b.className = 'acc' + (on ? ' on' : ''); b.dataset.acc = a; b.disabled = !pinned;
          b.setAttribute('aria-pressed', String(on));
          b.append(P().figure('claude', a, pinned ? t.color : undefined), ACC_NAME[a] || a); accs.append(b);
        }
      }
    }
    if (focus) { // a rebuilt button keeps the keyboard focus
      const k = Object.keys(focus)[0], b = k && root.querySelector(`[data-${k.replace(/[A-Z]/g, m => '-' + m.toLowerCase())}="${CSS.escape(focus[k])}"]:not(:disabled)`);
      if (b && b !== document.activeElement) b.focus();
    }
  }

  function save(wardrobe) {
    const { autostart, ...rest } = settings; // SettingsIn: no autostart
    const before = settings;
    settings = { ...settings, wardrobe };
    KR.setWardrobe(wardrobe); // show it at once; settings:changed confirms
    els.err.hidden = true;
    render();
    K.call('save_settings', { settings: { ...rest, wardrobe } }).catch(e => {
      settings = before; KR.setWardrobe(before.wardrobe);
      els.err.textContent = `Could not save the wardrobe: ${e}`; els.err.hidden = false;
      render();
    });
  }

  function onClick(e) {
    const b = e.target.closest('button'); if (!b || !root.contains(b) || !settings || b.disabled) return;
    const d = b.dataset, ward = { ...(settings.wardrobe || {}) };
    if (d.proj != null) { sel = d.proj; render(); }
    else if (d.act === 'pin' && sel) {
      // start from the look of the newest session; a project without one has a neutral figure, so take the first accessory
      const t = KR.traits(sel, KR.newestLook(sel, sessions));
      ward[sel] = { accessory: t.accessory === 'none' ? KR.ACCESSORIES[0] : t.accessory, color: t.color }; save(ward);
    }
    else if (d.act === 'unpin' && sel) { delete ward[sel]; save(ward); }
    else if (d.acc && sel) { ward[sel] = { accessory: d.acc, color: KR.traits(sel).color }; save(ward); }
    else if (d.color && sel) { ward[sel] = { accessory: KR.traits(sel).accessory, color: d.color }; save(ward); }
  }

  K.views.wardrobe = { mount, update };
})();
