/* "Unseen" done sessions (night run, task 9b): a done session stays unseen until you open its detail or its window.
   Shared by the main window and the Flyout through localStorage (same origin); a session is `${pid}-${started_ms}`,
   and a newer done (since_ms) makes it unseen again. KaidoApp.seen = { unseen(s), mark(s), onChange(fn) }. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const KEY = 'kaido.seen', id = s => `${s.pid}-${s.started_ms}`;
  let map = {};
  const load = () => { try { map = JSON.parse(localStorage.getItem(KEY)) || {}; } catch { map = {}; } };
  load();
  const fns = [];
  window.addEventListener('storage', e => { if (e.key === KEY) { load(); fns.forEach(f => f()); } }); // the other window marked one
  K.seen = {
    unseen: s => s.state === 'done' && !((map[id(s)] || 0) >= s.since_ms),
    mark(s) {
      if (!K.seen.unseen(s)) return;
      map[id(s)] = s.since_ms;
      const keep = Object.entries(map).sort((a, b) => b[1] - a[1]).slice(0, 200); // bounded: old sessions fall off
      map = Object.fromEntries(keep);
      try { localStorage.setItem(KEY, JSON.stringify(map)); } catch { /* storage off: the dot lasts this window only */ }
      fns.forEach(f => f());
    },
    onChange: fn => fns.push(fn),
  };
})();
