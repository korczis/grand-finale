// The connector explorer: text search, facet filters and a side-by-side comparison over the
// items the generator wrote into #atlas-data. Every card is already in the HTML, so without
// JavaScript the page is complete; this only hides and compares. State lives in the URL
// (?q=, ?<facet>=a,b, ?cmp=id,id), so a filtered view can be shared and survives a reload.
(function () {
  'use strict';
  const FACETS = [
    'group', 'role', 'status', 'sensitivity', 'visibility', 'reversibility', 'use_case',
  ];
  const MAX_COMPARE = 4;

  // A connector's value for a facet: one value, or a list (use cases).
  const values = (it, facet) => (facet === 'use_case' ? it.use_cases : [it[facet]]);

  function matches(it, q, sel) {
    for (const f of FACETS) {
      const want = sel[f];
      if (want && want.length && !values(it, f).some((v) => want.includes(v))) return false;
    }
    if (!q) return true;
    const hay = [it.title, it.description, it.what, it.role_label, it.group_label]
      .concat(it.use_case_titles || [])
      .join(' ')
      .toLowerCase();
    return q
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean)
      .every((w) => hay.includes(w));
  }

  function readUrl(search) {
    const p = new URLSearchParams(search);
    const sel = {};
    for (const f of FACETS) {
      const v = p.get(f);
      if (v) sel[f] = v.split(',').filter(Boolean);
    }
    const cmp = (p.get('cmp') || '').split(',').filter(Boolean).slice(0, MAX_COMPARE);
    return { q: p.get('q') || '', sel, cmp };
  }

  function writeUrl(q, sel, cmp) {
    const p = new URLSearchParams();
    if (q) p.set('q', q);
    for (const f of FACETS) if (sel[f] && sel[f].length) p.set(f, sel[f].join(','));
    if (cmp.length) p.set('cmp', cmp.join(','));
    const s = p.toString();
    return s ? `?${s}` : '';
  }

  function atlas() {
    const el = document.getElementById('atlas-data');
    const items = el ? JSON.parse(el.textContent) : [];
    const byId = Object.fromEntries(items.map((it) => [it.id, it]));
    const start = readUrl(location.search);
    return {
      items,
      base: document.body.dataset.base || '/',
      q: start.q,
      sel: start.sel,
      cmp: start.cmp.filter((id) => byId[id]),
      get hits() {
        const hit = this.items.filter((it) => matches(it, this.q, this.sel));
        return new Set(hit.map((it) => it.id));
      },
      // The facets start folded on a phone so the cards come first; a wide screen, or a view
      // that already filters, opens them.
      get facetsOpen() {
        return matchMedia('(min-width: 768px)').matches || Object.keys(this.sel).length > 0;
      },
      get shown() {
        return this.hits.size;
      },
      get rows() {
        return this.cmp.map((id) => byId[id]);
      },
      visible(id) {
        return this.hits.has(id);
      },
      groupShown(group) {
        return this.items.some((it) => it.group === group && this.hits.has(it.id));
      },
      has(facet, value) {
        return (this.sel[facet] || []).includes(value);
      },
      toggle(facet, value) {
        const cur = this.sel[facet] || [];
        const next = cur.includes(value) ? cur.filter((v) => v !== value) : cur.concat(value);
        this.sel = { ...this.sel, [facet]: next };
        this.sync();
      },
      compare(id) {
        if (this.cmp.includes(id)) this.cmp = this.cmp.filter((x) => x !== id);
        else this.cmp = this.cmp.concat(id).slice(-MAX_COMPARE);
        this.sync();
      },
      reset() {
        this.q = '';
        this.sel = {};
        this.sync();
      },
      sync() {
        const query = writeUrl(this.q, this.sel, this.cmp);
        history.replaceState(null, '', location.pathname + query + location.hash);
      },
    };
  }

  document.addEventListener('alpine:init', () => window.Alpine.data('gfAtlas', atlas));
})();
