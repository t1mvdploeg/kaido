/* Projects: pick a root folder, say per folder whether it is a
   project, a group of projects or ignored. The folders are one flat tree with guide lines; Kaido's own guess ("auto")
   shows a dashed outline until you pick a role.
   Registers KaidoApp.views.projects = { mount(el), update(state, settings) }, mounted in #view-projects. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const ROLES = [['project', 'Project'], ['group', 'Group'], ['ignore', 'Ignore']];
  const ROLE_IC = { project: '&#xE943;', group: '&#xE8B7;', ignore: '&#xE8D8;' };
  const ROLE_TEXT = ['You start sessions in it.', 'A folder of projects.', 'Left out.'];
  const DEFAULT_ROOT = '~/work';
  let root, els, settings, tree = null, loadedKey = null, seq = 0, busy = false, picks = [], total = 0;

  const say = (text, ok) => { els.error.textContent = text; els.error.hidden = !text; els.error.classList.toggle('ok', !!ok); };
  let headNow; // the shell defines settingsHead after the first demo update; the latest summary wins
  const head = (c, h) => { headNow = h; if (K.settingsHead) K.settingsHead(c, h); else setTimeout(() => K.settingsHead(c, headNow), 0); };
  const msg = e => String((e && e.message) || e);
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const walk = nodes => nodes.flatMap(n => [n, ...walk(n.children)]);

  // One row per folder, flat. open[l] = the guide line of level l goes on below this row.
  function rows(nodes, d, open) {
    return nodes.flatMap((node, i) => {
      const last = i === nodes.length - 1, x = l => `${l * 24 + 8}px`, kids = node.children.length;
      const guides = open.map((on, l) => on ? `<i class="v" style="left:${x(l)}"></i>` : '').join('')
        + (last ? '' : `<i class="v" style="left:${x(d - 1)}"></i>`) + `<i class="e" style="left:${x(d - 1)}"></i>`;
      const n = walk(node.children).filter(c => c.role === 'project').length;
      const meta = node.role === 'group' ? `<span class="meta">${n} project${n === 1 ? '' : 's'}</span>` : node.role === 'ignore' ? '<span class="meta">left out</span>' : '';
      const seg = ROLES.map(([r, label]) => `<button type="button" class="${r === node.role ? 'on' + (node.guessed ? ' auto' : '') : ''}" data-path="${esc(node.path)}" data-role="${r}" aria-pressed="${r === node.role}">${label}</button>`).join('');
      const li = `<li class="tr ${node.role}" style="--d:${d}">${guides}${kids ? `<i class="dn" style="left:${x(d)}"></i>` : ''}`
        + `<span class="nm"><i class="ic">${ROLE_IC[node.role] || ''}</i>${esc(node.name)}${node.role === 'group' ? '/' : ''}${node.guessed ? '<span class="tag grey">auto</span>' : ''}${meta}</span>`
        + `<span class="seg" role="group" aria-label="What ${esc(node.name)} is">${seg}</span></li>`;
      return [li, ...rows(node.children, d + 1, [...open, !last])];
    });
  }

  function render() {
    const rooted = settings && settings.project_root != null, all = tree ? walk(tree) : [];
    els.folders.hidden = !rooted || !tree;
    els.empty.hidden = true;
    els.list.replaceChildren();
    const n = rooted ? all.filter(x => x.role === 'project').length : total;
    head('projects', { big: `${n} project${n === 1 ? '' : 's'}`, small: rooted ? `from ${settings.project_root}` : 'pick a folder' });
    els.sub.textContent = rooted ? 'Pick another folder to change your projects.' : 'No projects yet. Pick the folder that holds your projects.';
    if (!rooted || !tree) return;
    const count = r => all.filter(x => x.role === r).length;
    els.counts.innerHTML = ROLES.map(([r, l]) => `<span><i class="ic">${ROLE_IC[r]}</i><b>${count(r)}</b> ${l.toLowerCase()}</span>`).join('') + `<span><b>${all.filter(x => x.guessed).length}</b> auto</span>`;
    if (!tree.length) { els.empty.hidden = false; return; }
    els.list.insertAdjacentHTML('beforeend', `<li class="tr root" style="--d:0"><i class="dn" style="left:8px"></i><span class="nm"><i class="ic">&#xE8B7;</i>${esc(settings.project_root)}</span><span class="rl">root folder</span></li>`
      + rows(tree, 1, []).join(''));
  }

  async function load() {
    const key = settings ? JSON.stringify([settings.project_root, settings.project_folders]) : null;
    if (key === loadedKey) return;
    loadedKey = key;
    const mine = ++seq;
    if (!settings || settings.project_root == null) { tree = null; render(); return; }
    try {
      const t = await K.call('project_tree', { root: settings.project_root, folders: settings.project_folders });
      if (mine !== seq) return;
      tree = t; say('');
    } catch (e) {
      if (mine !== seq) return;
      tree = null; say(msg(e));
    }
    const focus = document.activeElement && root.contains(document.activeElement) ? { ...document.activeElement.dataset } : null;
    render();
    if (focus && focus.path) root.querySelector(`button[data-path="${CSS.escape(focus.path)}"][data-role="${focus.role}"]`)?.focus();
  }

  async function save(patch) {
    busy = true; say('');
    const { autostart, ...rest } = settings; // SettingsIn has no autostart; api_key null keeps the stored key
    try {
      const saved = await K.call('save_settings', { settings: { ...rest, ...patch, api_key: null } });
      settings = saved && typeof saved === 'object' ? saved : { ...settings, ...patch };
    } catch (e) {
      say('Could not save: ' + msg(e));
    } finally { busy = false; }
    els.input.value = settings.project_root || '';
    await load();
  }

  async function useFolder() {
    const folder = els.input.value.trim() || DEFAULT_ROOT;
    try { await K.call('project_tree', { root: folder, folders: settings.project_folders }); } catch (e) { say(msg(e)); return; }
    await save({ project_root: folder });
  }

  function mount(el) {
    root = el;
    el.innerHTML = `<section class="projects" aria-label="Projects"><div class="pgrid"><div class="col">
      <div class="blk"><div class="sh"><span>Where your projects are</span></div><div class="list"><div class="set stack">
        <div class="lb"><b>Root folder</b><small class="psub"></small></div>
        <div class="ctl"><input id="projects-root" type="text" class="in grow" spellcheck="false" autocomplete="off" placeholder="${DEFAULT_ROOT}" aria-label="Root folder">
          <button class="btn prim" type="button" data-act="use">Use folder</button></div></div></div></div>
      <p class="perr toast" role="alert" hidden></p>
      <div class="blk folders" hidden><div class="sh"><span>Folders</span><span class="r counts"></span></div><ul class="tree" aria-label="Folders"></ul><p class="pempty gnote" hidden>No folders in here.</p></div>
    </div><div class="col">
      <div class="blk"><div class="sh"><span>Roles</span></div><div class="list">
        ${ROLES.map(([r, l], i) => `<div class="role"><i class="ic">${ROLE_IC[r]}</i><b>${l}</b><span>${ROLE_TEXT[i]}</span></div>`).join('')}
        <div class="role"><i class="ic"></i><span class="seg"><button type="button" class="on auto" tabindex="-1">auto</button></span><span>Kaido's guess. Pick a role and it stays.</span></div></div></div>
      <div class="blk"><div class="sh"><span>New session on the deck</span></div><div class="keys"></div>
        <p class="gnote">Each session gets a look of its own; a project without one shows a plain figure. Pin a look in Wardrobe to keep one.</p></div>
    </div></div></section>`;
    els = { input: el.querySelector('input'), sub: el.querySelector('.psub'), folders: el.querySelector('.folders'),
      counts: el.querySelector('.counts'), error: el.querySelector('.perr'), list: el.querySelector('.tree'), empty: el.querySelector('.pempty'), keys: el.querySelector('.keys') };
    el.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target === els.input && settings && !busy) useFolder(); });
    el.addEventListener('click', e => {
      const b = e.target.closest('button');
      if (!b || !settings || busy) return;
      if (b.dataset.act === 'use') useFolder();
      // a click on the role Kaido guessed makes it the choice (it loses "auto"); a click on the chosen role does nothing
      else if (b.dataset.role && (b.getAttribute('aria-pressed') !== 'true' || b.classList.contains('auto'))) save({ project_folders: { ...settings.project_folders, [b.dataset.path]: b.dataset.role } });
    });
    // the first three projects, as the deck offers them for a new session
    K.call('projects').then(p => {
      picks = Array.isArray(p) ? p.slice(0, 3) : []; total = Array.isArray(p) ? p.length : 0;
      for (const pr of picks) els.keys.append(K.parts.key(() => ({ kind: 'project', name: pr.name })));
      if (settings) render();
    }, () => {});
  }

  function update(_state, latest) {
    const first = !settings;
    settings = latest;
    if (first || document.activeElement !== els.input) els.input.value = latest.project_root || '';
    load();
  }

  K.views.projects = { mount, update };
})();
