/* Data layer of the app webview. No markup, no DOM. In Tauri it listens to the events from Rust;
   in a browser it serves fixed sample data (?demo=waiting|quiet|empty|many|together) that the screens can click through. */
(function () {
  const tauri = window.__TAURI__;
  const q = new URLSearchParams(location.search);
  const K = window.KaidoApp = { views: {}, parts: {}, demo: tauri ? null : (q.get('demo') || 'waiting'), platform: /Mac/.test(navigator.platform) ? 'mac' : 'windows' };

  const subs = { state: [], settings: [], tick: [] };
  const last = {};
  const on = key => cb => { subs[key].push(cb); if (last[key] !== undefined) cb(last[key]); };
  const emit = (key, v) => { last[key] = v; subs[key].forEach(cb => cb(v)); };
  K.onState = on('state'); K.onSettings = on('settings'); K.onTick = on('tick');

  const viewCbs = [];
  let firstView; // browser only: the one event from ?view= and ?select=, kept for late listeners
  K.onView = cb => { viewCbs.push(cb); if (firstView) cb(firstView); };
  const emitView = v => viewCbs.forEach(cb => cb(v));

  if (tauri) {
    const { listen } = tauri.event;
    listen('app:state', e => emit('state', e.payload));
    listen('settings:changed', e => emit('settings', e.payload));
    listen('app:view', e => emitView(e.payload));
    listen('deck:render', e => emit('tick', e.payload.tick));
    tauri.core.invoke('get_settings').then(s => emit('settings', s));
    K.call = (name, args) => tauri.core.invoke(name, args);
    return;
  }

  // ---- browser: sample data ----
  const NOW = Date.UTC(2026, 10, 11, 13, 48), MIN = 60000;
  const ago = m => NOW - m * MIN;
  // ask = [id, text, command, tool]; look = "{pid}-{started_ms}", the key Rust sends; ctx = context percent
  const s = (pid, agent, state, name, project, since, ask, line, ctx) => {
    const started_ms = ago(since + 25 + pid % 40);
    return {
      pid, agent, state, name, project, cwd: 'C:/work/' + project, since_ms: ago(since), started_ms, look: `${pid}-${started_ms}`,
      context_percent: ctx ?? 20 + pid % 60,
      ask: ask ? { id: ask[0], text: ask[1], command: ask[2] || '', tool: ask[3] || (agent === 'codex' ? 'Shell' : 'Bash') } : null, line: line || null,
    };
  };
  // a decided question: ok = approved or denied, m = minutes ago
  const ans = (ok, name, title, tool, command, m) => ({ at_ms: ago(m), name, project: name.split(' · ')[0], title, tool, command, outcome: ok ? 'approved' : 'denied' });
  const daySum = (sessions, busy, waited, finished, first, longest, asked, approved, denied) => ({
    sessions, busy_ms: busy * MIN, waited_ms: waited * MIN, finished, first_ms: first == null ? null : ago(first),
    longest_name: longest ? longest[0] : '', longest_ms: longest ? longest[1] * MIN : 0, asked, approved, denied,
  });
  const lim = (percent, resets) => ({ percent, resets_ms: NOW + resets * MIN });

  const SETS = {
    waiting: {
      connected: true,
      sessions: [
        s(101, 'claude', 'waiting', 'harbor-tool', 'harbor-tool', 6, [7, 'Install electron-builder', 'npm install --save-dev electron-builder@24.13.3 && npx electron-builder install-app-deps --platform=win32 --arch=x64'], 'I need to add a dependency first.', 41),
        s(102, 'codex', 'waiting', 'wine-notes', 'wine-notes', 3, [8, 'Edit the README', 'README.md  +12 \u22123', 'Edit'], 'The tests pass. Should I also update the README?', 58),
        s(103, 'claude', 'busy', 'trail-map', 'trail-map', 2, null, 'Reading the route files.', 12),
        s(104, 'codex', 'busy', 'harbor-tool · api', 'harbor-tool', 9, null, 'Running the migration.', 35),
        s(105, 'claude', 'busy', 'wine-notes · site', 'wine-notes', 14, null, 'Updating the tasting cards.', 84),
        s(106, 'codex', 'done', 'harbor-tool · docs', 'harbor-tool', 21, null, 'Docs are rewritten.', 27),
        s(107, 'claude', 'done', 'trail-map · tiles', 'trail-map', 33, null, 'Tiles are cached now.', 64),
      ],
      limits: { claude_five: lim(42, 130), claude_week: lim(61, 3600), codex_week: lim(33, 4200) },
      today: daySum(9, 252, 18, 2, 197, ['harbor-tool', 140], 19, 17, 0),
      answered: [ans(true, 'trail-map', 'Read the route files', 'Bash', 'cat routes/*.json', 4), ans(false, 'harbor-tool · api', 'Drop the test database', 'Bash', 'npx prisma migrate reset --force', 9),
        ans(true, 'harbor-tool · api', 'Run the migration', 'Bash', 'npx prisma migrate dev', 11)],
      bubbles: [{ pid: 101, kind: 'waiting', text: 'Install electron-builder' }, { pid: 106, kind: 'done', text: 'done' }],
    },
    one: { // a single question: the queue is empty, Answered gets more room
      connected: true,
      sessions: [], // filled below from the waiting set
      limits: { claude_five: lim(42, 130), claude_week: lim(61, 3600), codex_week: lim(33, 4200) },
      today: daySum(9, 252, 18, 2, 197, ['harbor-tool', 140], 20, 18, 1),
      answered: [ans(true, 'wine-notes', 'Edit the README', 'Edit', 'README.md  +12 \u22123', 1), ans(true, 'trail-map', 'Read the route files', 'Bash', 'cat routes/*.json', 4),
        ans(false, 'harbor-tool · api', 'Drop the test database', 'Bash', 'npx prisma migrate reset --force', 9), ans(true, 'harbor-tool · api', 'Run the migration', 'Bash', 'npx prisma migrate dev', 11)],
      bubbles: [{ pid: 101, kind: 'waiting', text: 'Install electron-builder' }],
    },
    quiet: {
      connected: true,
      sessions: [
        s(201, 'claude', 'done', 'harbor-tool', 'harbor-tool', 4, null, 'All done.', 22),
        s(202, 'codex', 'done', 'wine-notes', 'wine-notes', 12, null, 'Fixed the sorting.', 47),
        s(203, 'claude', 'done', 'trail-map', 'trail-map', 27, null, 'Merged the branch.', 31),
      ],
      limits: { claude_five: lim(12, 240), claude_week: lim(28, 5000), codex_week: lim(9, 6000) },
      today: daySum(3, 252, 4, 3, 197, ['trail-map', 110], 14, 13, 1),
      answered: [ans(true, 'harbor-tool', 'Push the branch', 'Bash', 'git push origin export', 9), ans(true, 'wine-notes', 'Run the tests', 'Shell', 'npm test', 15),
        ans(false, 'trail-map', 'Remove the old tiles', 'Bash', 'rm -rf cache/tiles', 31), ans(true, 'trail-map', 'Merge the tile branch', 'Bash', 'git merge tiles', 33)],
      bubbles: [],
    },
    together: { // a Clawd and a robot on one project, both busy: on the taskbar they chat, high-five and pass coffee
      connected: true,
      sessions: [
        s(401, 'claude', 'busy', 'harbor-tool', 'harbor-tool', 8, null, 'Writing the release notes.'),
        s(402, 'codex', 'busy', 'harbor-tool · api', 'harbor-tool', 5, null, 'Running the migration.'),
        s(403, 'claude', 'waiting', 'wine-notes', 'wine-notes', 2, [41, 'Delete the old tasting cards?', 'rm -rf C:/work/wine-notes/cards/tasting-2025'], 'Shall I clean up?'),
      ],
      limits: { claude_five: lim(42, 130), claude_week: lim(61, 3600), codex_week: lim(33, 4200) },
      today: daySum(3, 80, 2, 0, 120, ['harbor-tool', 80], 4, 3, 0),
      answered: [ans(true, 'harbor-tool', 'Run the migration', 'Bash', 'npx prisma migrate dev', 6)],
      bubbles: [{ pid: 403, kind: 'waiting', text: 'Delete the old tasting cards?' }],
    },
    empty: {
      connected: false, sessions: [], limits: { claude_five: null, claude_week: null, codex_week: null },
      today: daySum(0, 0, 0, 0, null, null, 0, 0, 0), answered: [], bubbles: [],
    },
  };
  // the single-question set is the waiting set with the second question answered
  SETS.one.sessions = SETS.waiting.sessions.map(x => x.pid === 102 ? { ...x, state: 'busy', ask: null, since_ms: ago(1), line: 'Updating the README.' } : x);
  const P = ['harbor-tool', 'wine-notes', 'trail-map', 'pixel-forge', 'recipe-box', 'garden-log', 'tide-tables', 'bike-fleet'];
  const ST = ['waiting', 'busy', 'busy', 'done', 'busy', 'done', 'waiting', 'busy'];
  SETS.many = {
    connected: true,
    sessions: Array.from({ length: 16 }, (_, i) => {
      const p = P[i % 8], st = ST[(i * 3) % 8];
      return s(301 + i, i % 3 === 0 ? 'codex' : 'claude', st, p + ' · a really quite long session name number ' + (i + 1), p, 2 + i * 3,
        i === 0 ? [31, 'Run the full test suite', 'npm test -- --coverage', 'Shell'] : null,
        st === 'waiting' ? 'Shall I continue with the next step?' : 'Working through step ' + (i + 1) + '.', 12 + (i * 37) % 71);
    }),
    limits: { claude_five: lim(86, 45), claude_week: lim(71, 2800), codex_week: lim(55, 3900) },
    warn: ['claude_five'],
    today: daySum(21, 410, 35, 6, 120, ['pixel-forge', 200], 41, 37, 2), answered: [],
    bubbles: [{ pid: 302, kind: 'limit', text: 'Claude 5 h limit at 86%' }],
  };

  // the other three that wait in the set of 16, each with its own question
  [[311, 'The new routes are committed. Shall I push them?', 'Push the branch', 'git push -u origin routes-v2', 'Bash'],
    [309, 'The schema for invoices is ready.', 'Run the migration', 'npx prisma migrate dev --name add-invoices', 'Shell'],
    [303, 'The old tile cache takes 1.2 GB.', 'Remove the old tiles', 'rm -rf cache/tiles-2025', 'Bash']].forEach(([pid, line, text, command, tool], i) => {
    const se = SETS.many.sessions.find(x => x.pid === pid);
    if (se) { se.line = line; se.ask = { id: 32 + i, text, command, tool }; }
  });

  const order = { waiting: 0, busy: 1, done: 2, unknown: 2 };
  const state = { warn: [], detail: null, quiet_until_ms: q.has('quiet') ? NOW + 47 * MIN : null, ...(SETS[K.demo] || SETS.waiting), now_ms: NOW };
  const sort = () => state.sessions.sort((a, b) => order[a.state] - order[b.state] || a.since_ms - b.since_ms);
  sort();
  const push = () => emit('state', JSON.parse(JSON.stringify(state)));

  const detailFor = pid => ({
    pid, model: pid % 2 ? 'Opus 5.5' : 'GPT-5.5', effort: pid % 2 ? 'high' : 'medium', effort_blocks: pid % 2 ? 4 : 3,
    context_percent: 20 + pid % 60, context: (20 + pid % 60) * 2 + 'k / 200k', tokens_in: 120000 + pid * 37, tokens_out: 8000 + pid * 11,
    branch: pid % 5 ? 'fase-' + (pid % 4 + 1) : null,
  });

  let settings = {
    summary_model: 'haiku', asks_enabled: true, ask_wait_s: 20, sound: false, limit_warning: true, limit_warning_percent: 80,
    screensaver_min: 10, brightness: 80, autostart: false, pets: true, pets_offset: 12, pets_scale: Number(q.get('scale')) || 6, api_key_hint: null, env_key: false,
    wardrobe: { 'harbor-tool': { accessory: 'cap', color: '#e5534b' }, 'wine-notes': { accessory: 'bow', color: '#9b5ae8' } },
    widgets: ['a1', 'a2', 'a3', 'b1', 'b2', 'c1', 'c2', 'c3', 'c4'], widget_rotate_min: 5, screensaver: 'shuffle', strip_seam: 68,
    project_root: q.get('root'), project_folders: q.get('root') ? { 'archive': 'ignore' } : {}, night: false, night_start_min: 1380, night_end_min: 420, hotkey: true,
  };
  const saved = () => { const v = { ...settings }; emit('settings', v); return v; };

  const PROJ = ['harbor-tool', 'wine-notes', 'trail-map', 'pixel-forge', 'recipe-box', 'garden-log', 'tide-tables', 'bike-fleet',
    'sky-notes', 'broken', 'chess-clock', 'book-shelf', 'moon-phase', 'tea-timer'];
  const projects = PROJ.map(n => ({ name: n, title: n.replace(/-/g, ' '), path: 'clients/demo/' + n }));

  // folder tree for the browser: [name, guessed role, children]
  const FOLDERS = [['archive', 'group', [['old-site', 'project'], ['prototype-2024', 'project']]],
    ['clients', 'group', [['acme', 'group', [['shop', 'project'], ['site', 'project']]], ['globex', 'group', [['notes-app', 'project'], ['site', 'project']]]]],
    ['personal', 'group', [['kaido', 'project'], ['wine-notes', 'project'], ['dashboard', 'project'], ['notes', 'group']]],
    ['public', 'group', [['portfolio', 'project'], ['trail-map', 'project']]], ['sandbox', 'group', [['try-out', 'project'], ['someone-elses-code', 'project']]]];
  const tree = (folders, kids, prefix = '') => kids.map(([name, role, sub = []]) => {
    const path = prefix + name, own = folders[path], r = own || role;
    return { path, name, role: r, guessed: !own, children: r === 'group' ? tree(folders, sub, path + '/') : [] };
  });

  K.call = (name, a = {}) => {
    const r = Promise.resolve.bind(Promise);
    switch (name) {
      case 'decide': {
        const se = state.sessions.find(x => x.ask && x.ask.id === a.ask);
        if (!se) return r(false);
        state.answered.unshift({ at_ms: NOW, name: se.name, project: se.project, title: se.ask.text, tool: se.ask.tool, command: se.ask.command, outcome: a.allow ? 'approved' : 'denied' });
        state.answered.length = Math.min(state.answered.length, 8);
        state.today.asked++; state.today[a.allow ? 'approved' : 'denied']++;
        se.ask = null; se.state = 'busy'; se.since_ms = NOW; sort();
        state.bubbles = state.bubbles.filter(b => b.pid !== se.pid); push();
        return r(true);
      }
      case 'select_session':
        state.detail = a.pid == null ? null : detailFor(a.pid); push(); return r(null);
      case 'get_settings': return r({ ...settings });
      case 'save_settings': {
        const { api_key, ...rest } = a.settings; // like Rust: null keeps, '' removes, else sets; only a hint comes back
        settings = { ...settings, ...rest };
        if (api_key !== null && api_key !== undefined) settings.api_key_hint = api_key.trim() ? '…' + api_key.trim().slice(-4) : null;
        return r(saved());
      }
      case 'set_autostart': return a.on ? Promise.reject('Only in the installed app') : r(saved());
      case 'hotkey_state': return r(q.get('hotkey') || (settings.hotkey ? 'on' : 'off')); // ?hotkey=taken shows the warning
      case 'projects': return r(projects);
      case 'project_tree': return /^[~\/\\]|^[A-Za-z]:/.test(a.root || '') && !/nope|missing/i.test(a.root) ? r(tree(a.folders || {}, FOLDERS)) : Promise.reject('Folder not found: ' + a.root);
      case 'show_main': emitView({ view: a.view || null, select: a.select == null ? null : a.select }); return r(null);
      case 'setup_status': { // ?setup=new: a fresh install, nothing done yet
        const fresh = q.get('setup') === 'new', fix = a => `"PermissionRequest": [
  {
    "hooks": [
      {
        "type": "command",
        "command": "curl -s -m 35 ... \\"http://127.0.0.1:5182/permission?agent=${a}\\"",
        "timeout": 40
      }
    ]
  }
]`;
        return r({ deck: !fresh && state.connected, claude_hook: fresh ? 'off' : 'on', codex_hook: fresh ? null : 'off', projects: fresh ? 0 : projects.length,
          api_key: !!settings.api_key_hint, claude_fix: fix('claude'), codex_fix: fix('codex') });
      }
      case 'set_quiet': state.quiet_until_ms = a.on ? NOW + 60 * MIN : null; push(); return r(null);
      case 'new_session': return r(a.project === 'broken' ? 'Could not open Windows Terminal for "broken"' : null);
      case 'focus_session': case 'hide_flyout': case 'pets_ready': case 'pets_solid': case 'pets_hold': case 'pets_drag': case 'pets_drop': case 'test_sound': case 'seam_pattern': case 'tray_icon': case 'flyout_height': case 'screensaver_now': return r(null);
      case 'write_boot_logo': return Promise.reject('The boot image command for this deck is not known yet.');
      default: return Promise.reject('Unknown command: ' + name);
    }
  };

  // the one view event from the address
  const view = q.get('view'), sel = q.get('select');
  if (view || sel) {
    firstView = { view: view || null, select: sel ? Number(sel) : null };
    if (sel) state.detail = detailFor(Number(sel));
  }

  if (q.has('tick')) emit('tick', Number(q.get('tick')));
  else { let t = 0; emit('tick', 0); setInterval(() => emit('tick', ++t), 333); }
  push();
  emit('settings', { ...settings });
})();
