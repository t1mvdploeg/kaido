/* The head of the main window: one sentence with the counts, who asked first and the date,
   and the three limit bars. KaidoApp.views.head = { mount, update }; mounted in #head. update() comes every second:
   the elements stay, only text and classes change. */
(() => {
  const K = window.KaidoApp;
  if (!K) return;
  const P = K.parts;
  const set = (el, t) => { if (el.textContent !== t) el.textContent = t; };
  const LIMITS = ['claude_five', 'claude_week', 'codex_week'];
  let sum, title, sub, bars;

  // "Thursday 12 November, 14:48", built by hand: the order of toLocaleDateString differs per engine
  const stamp = ms => {
    const p = Object.fromEntries(new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'long' }).formatToParts(new Date(ms)).map(x => [x.type, x.value]));
    return `${p.weekday} ${p.day} ${p.month}, ${P.clock(ms)}`;
  };

  K.views.head = {
    mount(el) {
      el.innerHTML = `<div class="h-sum"><b class="h-title"><span class="h-w"></span><i>·</i><span class="h-b"></span><i>·</i><span class="h-d"></span></b><span class="h-sub"></span></div><div class="h-lims"></div>`;
      sum = el.querySelector('.h-sum'); title = [...sum.querySelectorAll('.h-title span')]; sub = sum.querySelector('.h-sub');
      bars = LIMITS.map(k => { const b = P.limBar(k); el.querySelector('.h-lims').append(b); return b; });
    },
    update(st, settings) {
      const now = st.now_ms, by = { waiting: [], busy: [], done: [] };
      st.sessions.forEach(s => { if (by[s.state]) by[s.state].push(s); });
      const w = by.waiting.length, none = !st.sessions.length;
      title[0].parentNode.classList.toggle('none', none);
      [[title[0], none ? 'No sessions running' : w ? `${w} need${w > 1 ? '' : 's'} you` : 'Nothing needs you', w], [title[1], `${by.busy.length} busy`, by.busy.length], [title[2], `${by.done.length} done`, by.done.length]]
        .forEach(([el, t, n]) => { set(el, t); el.classList.toggle('on', n > 0); });
      const first = by.waiting.reduce((a, s) => (!a || s.since_ms < a.since_ms ? s : a), null);
      const last = by.done.reduce((a, s) => (!a || s.since_ms > a.since_ms ? s : a), null);
      const lead = first ? `${first.project} asked first, ${P.ago(now - first.since_ms)} ago` : last ? `The last one finished ${P.ago(now - last.since_ms)} ago` : '';
      set(sub, (lead ? lead + ' · ' : '') + stamp(now));
      const warnAt = settings.limit_warning === false ? null : settings.limit_warning_percent ?? 80;
      bars.forEach((b, i) => b.set(st.limits && st.limits[LIMITS[i]], warnAt, now));
    },
  };
})();
