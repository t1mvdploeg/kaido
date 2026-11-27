/* macOS has no Segoe Fluent Icons: there every glyph of that font becomes inline SVG (otherwise empty squares).
   Windows keeps the icon font. a new glyph in the app needs a path here too. */
(() => {
  if (!/Mac/.test(navigator.platform)) return;
  const P = {
    0xE708: '<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>',
    0xE711: '<path d="M6 6l12 12M18 6L6 18"/>',
    0xE713: '<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="7"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9L7 7M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1"/>',
    0xE718: '<path d="M9 3h6l-1 6 4 4H6l4-4zM12 13v8"/>',
    0xE71B: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
    0xE721: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>',
    0xE72B: '<path d="M20 12H4M10 6l-6 6 6 6"/>',
    0xE73E: '<path d="M4 12.5l5 5L20 6.5"/>',
    0xE765: '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
    0xE767: '<path d="M4 9v6h4l5 4V5L8 9zM16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12"/>',
    0xE772: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M7 8.5h2M11 8.5h2M15 8.5h2M7 12.5h2M11 12.5h2M15 12.5h2M9 20.5h6"/>',
    0xE77A: '<path d="M9 3h6l-1 6 4 4H6l4-4zM12 13v8M3 3l18 18"/>',
    0xE77B: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
    0xE790: '<path d="M12 3a9 9 0 1 0 0 18c1.1 0 1.5-.8 1.5-1.5 0-1.2-1-1.5-1-2.5s.7-1.5 1.8-1.5H17a4 4 0 0 0 4-4C21 6.8 17 3 12 3z"/><circle cx="7.5" cy="11" r=".8"/><circle cx="10" cy="7" r=".8"/><circle cx="14.5" cy="7" r=".8"/>',
    0xE7BA: '<path d="M12 3L2 20h20zM12 9v5M12 17h.01"/>',
    0xE823: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    0xE8A7: '<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>',
    0xE8B1: '<path d="M3 6h4l10 12h4M3 18h4l3-3.6M14 9.6L17 6h4M18 3l3 3-3 3M18 15l3 3-3 3"/>',
    0xE8B7: '<path d="M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"/>',
    0xE8BD: '<path d="M4 5h16v11H9l-5 4z"/>',
    0xE8C8: '<rect x="8" y="8" width="12" height="12" rx="1.5"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>',
    0xE8D7: '<rect x="5" y="11" width="14" height="10" rx="1.5"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    0xE8D8: '<circle cx="12" cy="12" r="9"/><path d="M5.6 5.6l12.8 12.8"/>',
    0xE8FD: '<path d="M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01"/>',
    0xE943: '<path d="M9 4H8a2 2 0 0 0-2 2v4l-2 2 2 2v4a2 2 0 0 0 2 2h1M15 4h1a2 2 0 0 1 2 2v4l2 2-2 2v4a2 2 0 0 1-2 2h-1"/>',
    0xE946: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5h.01"/>',
    0xE9D5: '<path d="M3 6l1.5 1.5L7 5M3 12l1.5 1.5L7 11M3 18l1.5 1.5L7 17M10 6h11M10 12h11M10 18h11"/>',
    0xE9D9: '<path d="M3 12h4l2-5 4 10 2-5h6"/>',
  };
  const RE = /[-]/;
  const svg = c => `<svg viewBox="0 0 24 24" width="1.2em" height="1.2em" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" style="display:inline-block;vertical-align:-.22em" aria-hidden="true">${P[c] || '<rect x="5" y="5" width="14" height="14"/>'}</svg>`;
  function swap(root) {
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, { acceptNode: n => RE.test(n.data) ? 1 : 3 });
    const hits = []; while (w.nextNode()) hits.push(w.currentNode);
    for (const n of hits) {
      const span = document.createElement('span');
      span.innerHTML = [...n.data].map(ch => RE.test(ch) ? svg(ch.codePointAt(0)) : ch.replace(/&/g, '&amp;').replace(/</g, '&lt;')).join('');
      n.replaceWith(...span.childNodes);
    }
  }
  const go = () => {
    // the Quiet button draws its glyph with ::before (and the app rewrites its text), so that one becomes a CSS mask
    const moon = encodeURIComponent(svg(0xE708).replace(/ style="[^"]*"/, '').replace('<svg ', '<svg xmlns="http://www.w3.org/2000/svg" '));
    document.head.insertAdjacentHTML('beforeend', `<style>#quiet::before{content:"";width:16px;height:16px;background:currentColor;-webkit-mask:url("data:image/svg+xml,${moon}") center/contain no-repeat}</style>`);
    swap(document.body); new MutationObserver(ms => ms.forEach(m => m.addedNodes.forEach(n => n.nodeType === 1 ? swap(n) : n.nodeType === 3 && n.parentNode && swap(n.parentNode)))).observe(document.body, { childList: true, subtree: true }); };
  document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', go) : go();
})();
