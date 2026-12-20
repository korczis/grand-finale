// The connector explorer: a tree to browse by task, text search, facet filters, sorting and a
// side-by-side comparison over the items the generator wrote into #atlas-data. Every card and
// every tree entry is already in the HTML, so without JavaScript the page is complete; this only
// folds, hides, orders and compares. State lives in the URL (?q=, ?<facet>=a,b, ?sort=, ?cmp=id,id),
// so a view can be shared, survives a reload and answers to Back and Forward.
(function () {
  'use strict';
  const FACETS = [
    'group', 'role', 'status', 'sensitivity', 'visibility', 'reversibility', 'use_case',
  ];
  const SORTS = ['group', 'name', 'status'];
  const MAX_COMPARE = 4;
  document.documentElement.classList.add('gf-js');

  // Lower case, no diacritics, a hyphenated word as one: "E-mailová" and "email" meet.
  const fold = (t) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
    .replace(/(?<=\p{L})-(?=\p{L})/gu, '');

  // A connector's value for a facet: one value, or a list (use cases).
  const values = (it, facet) => (facet === 'use_case' ? it.use_cases : [it[facet]]);

  function matches(it, q, sel) {
    for (const f of FACETS) {
      const want = sel[f];
      if (want && want.length && !values(it, f).some((v) => want.includes(v))) return false;
    }
    if (!q) return true;
    const hay = fold([it.title, it.description, it.what, it.role_label, it.group_label, it.words]
      .concat(it.use_case_titles || [])
      .join(' '));
    return fold(q)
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
    const sort = SORTS.includes(p.get('sort')) ? p.get('sort') : 'group';
    return { q: p.get('q') || '', sel, cmp, sort };
  }

  function writeUrl(q, sel, cmp, sort) {
    const p = new URLSearchParams();
    if (q) p.set('q', q);
    for (const f of FACETS) if (sel[f] && sel[f].length) p.set(f, sel[f].join(','));
    if (sort !== 'group') p.set('sort', sort);
    if (cmp.length) p.set('cmp', cmp.join(','));
    const s = p.toString();
    return s ? `?${s}` : '';
  }

  // Turns the nested list into an ARIA tree (the APG navigation treeview): a folder folds, a leaf
  // is its link; one tab stop; arrows, Home, End and a letter move. Entries a filter hides are
  // skipped. Focus (where the keys are), open and the page a link leads to stay separate.
  function growTree(nav) {
    const root = nav.querySelector('[data-tree-root]');
    const nodes = [...root.querySelectorAll('[data-tree-node]')];
    const entries = [...root.querySelectorAll('[data-tree-item]')];
    const nodeOf = (e) => e.closest('[data-tree-node]');
    const isFolder = (e) => e.parentElement === nodeOf(e);
    const folder = (node) => node.querySelector('[data-tree-item]');
    const seen = () => entries.filter((e) => e.offsetParent !== null);
    const open = (node, yes) => {
      node.toggleAttribute('data-open', yes);
      folder(node).setAttribute('aria-expanded', String(yes));
      const inside = node.contains(document.activeElement) && document.activeElement !== folder(node);
      if (!yes && inside) go(folder(node));
    };
    const stop = (e) => entries.forEach((x) => { x.tabIndex = x === e ? 0 : -1; });
    const go = (e) => { if (e) { stop(e); e.focus(); } };

    root.setAttribute('role', 'tree');
    root.setAttribute('aria-labelledby', 'tree-h');
    root.setAttribute('aria-describedby', 'tree-hint');
    for (const li of root.querySelectorAll('li')) li.setAttribute('role', 'none');
    for (const e of entries) e.setAttribute('role', 'treeitem');
    for (const node of nodes) {
      const list = node.querySelector('[data-tree-leaves]');
      list.setAttribute('role', 'group');
      folder(node).setAttribute('aria-owns', list.id);
      open(node, false);
    }
    stop(entries[0]);

    // An address with a task's anchor opens that task.
    const reveal = () => {
      const node = nodes.find((n) => `#${n.id}` === decodeURIComponent(location.hash));
      if (!node) return;
      open(node, true);
      stop(folder(node));
      node.scrollIntoView({ block: 'start' });
    };
    reveal();
    addEventListener('hashchange', reveal);
    // A task link of the menu works on the catalogue as it stands: the filters stay, the folder
    // opens every time and the keys go there.
    document.addEventListener('click', (ev) => {
      const a = ev.target.closest('#sidebar a[href*="#"]');
      if (!a || a.pathname !== location.pathname || ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
      const node = nodes.find((n) => `#${n.id}` === decodeURIComponent(a.hash));
      if (!node) return;
      ev.preventDefault();
      if (a.hash !== location.hash) history.pushState(null, '', location.pathname + location.search + a.hash);
      // On a phone the drawer gives the page back first.
      setTimeout(() => { reveal(); folder(node).focus({ preventScroll: true }); });
    });

    root.addEventListener('click', (ev) => {
      const e = ev.target.closest('[data-tree-item]');
      if (!e) return;
      stop(e);
      if (isFolder(e)) open(nodeOf(e), !nodeOf(e).hasAttribute('data-open'));
    });
    root.addEventListener('keydown', (ev) => {
      if (ev.altKey || ev.ctrlKey || ev.metaKey) return;
      const e = ev.target;
      const node = nodeOf(e);
      const all = seen();
      const at = all.indexOf(e);
      const top = isFolder(e);
      const isOpen = node.hasAttribute('data-open');
      const keys = {
        ArrowDown: () => go(all[at + 1]),
        ArrowUp: () => go(all[at - 1]),
        Home: () => go(all[0]),
        End: () => go(all.at(-1)),
        ArrowRight: () => { if (top && isOpen) go(all[at + 1]); else if (top) open(node, true); },
        ArrowLeft: () => { if (!top) go(folder(node)); else if (isOpen) open(node, false); },
        ' ': () => { if (top) open(node, !isOpen); else e.click(); },
      };
      if (top) keys.Enter = keys[' '];
      const letter = ev.key.length === 1 && ev.key !== ' ' && fold(ev.key);
      if (letter) {
        go([...all.slice(at + 1), ...all.slice(0, at)]
          .find((x) => fold(x.textContent.trim()).startsWith(letter)));
      } else if (keys[ev.key]) keys[ev.key]();
      else return;
      ev.preventDefault();
    });
  }

  function atlas() {
    const el = document.getElementById('atlas-data');
    const items = el ? JSON.parse(el.textContent) : [];
    const byId = Object.fromEntries(items.map((it) => [it.id, it]));
    const labels = JSON.parse(document.getElementById('atlas-facets').textContent);
    const start = readUrl(location.search);
    return {
      items,
      base: new URL(document.body.dataset.base || './', document.baseURI).href,
      q: start.q,
      sel: start.sel,
      cmp: start.cmp.filter((id) => byId[id]),
      sort: start.sort,
      init() {
        this.order();
        this.$watch('sort', () => this.order());
        if (this.cmp.length > 1) this.$nextTick(() => this.showCompare());
        // Flowbite opens and closes the filter menus; their buttons say which one is open. Its own
        // load listener makes the menus, so this waits until every listener has run.
        addEventListener('load', () => setTimeout(() => {
          for (const f of Object.keys(labels)) {
            const button = document.getElementById(`dd-${f}-b`);
            const menu = window.FlowbiteInstances.getInstance('Dropdown', `dd-${f}`);
            menu.updateOnShow(() => button.setAttribute('aria-expanded', 'true'));
            menu.updateOnHide(() => button.setAttribute('aria-expanded', 'false'));
          }
        }));
      },
      tree: growTree,
      get hits() {
        const hit = this.items.filter((it) => matches(it, this.q, this.sel));
        return new Set(hit.map((it) => it.id));
      },
      get shown() {
        return this.hits.size;
      },
      get rows() {
        return this.cmp.map((id) => byId[id]);
      },
      get full() {
        return this.cmp.length === MAX_COMPARE;
      },
      visible(id) {
        return this.hits.has(id);
      },
      groupShown(group) {
        return this.items.some((it) => it.group === group && this.hits.has(it.id));
      },
      // A task keeps its place in the tree whatever the filters hide, and says how much is left.
      taskCount(ids) {
        const left = ids.filter((id) => this.hits.has(id)).length;
        return left === ids.length ? String(left) : `${left} / ${ids.length}`;
      },
      picked(facet) {
        return (this.sel[facet] || []).length;
      },
      // Every filter in use, as the reader would say it.
      get chips() {
        const out = FACETS.flatMap((f) => (this.sel[f] || []).map((value) => ({
          facet: f, value, text: `${labels[f].label}: ${labels[f].values[value] || value}`,
        })));
        return this.q.trim() ? [{ facet: 'q', value: this.q, text: `„${this.q.trim()}“` }, ...out] : out;
      },
      drop(chip) {
        if (chip.facet !== 'q') return this.toggle(chip.facet, chip.value);
        this.q = '';
        return this.sync(true);
      },
      closeFacet(facet) {
        window.FlowbiteInstances.getInstance('Dropdown', `dd-${facet}`).hide();
        document.getElementById(`dd-${facet}-b`).focus();
      },
      // By group the cards sit under their group's heading; by name or status in one list. The
      // cards themselves move, so reading and tabbing follow the order on the screen.
      order() {
        const card = (it) => this.$root.querySelector(`[data-connector="${it.id}"]`);
        if (this.sort === 'group') {
          for (const it of items) this.$root.querySelector(`[data-group="${it.group}"] > ul`).append(card(it));
          return;
        }
        const by = this.sort === 'name' ? 'title' : 'status_label';
        const lang = document.documentElement.lang;
        const sorted = [...items].sort((a, b) => a[by].localeCompare(b[by], lang)
          || a.title.localeCompare(b.title, lang));
        this.$refs.flat.append(...sorted.map(card));
      },
      showCompare() {
        const h = document.getElementById('cmp');
        h.scrollIntoView({ block: 'start' });
        h.focus({ preventScroll: true });
      },
      has(facet, value) {
        return (this.sel[facet] || []).includes(value);
      },
      toggle(facet, value) {
        const cur = this.sel[facet] || [];
        const next = cur.includes(value) ? cur.filter((v) => v !== value) : cur.concat(value);
        this.sel = { ...this.sel, [facet]: next };
        this.sync(true);
      },
      compare(id) {
        if (this.cmp.includes(id)) this.cmp = this.cmp.filter((x) => x !== id);
        else if (!this.full) this.cmp = this.cmp.concat(id);
        this.sync(true);
      },
      reset() {
        this.q = '';
        this.sel = {};
        this.sync(true);
      },
      // A choice is a step Back can undo; typing only keeps the address current.
      sync(step) {
        const query = writeUrl(this.q, this.sel, this.cmp, this.sort);
        if (query === location.search) return;
        // Whatever the choice moved, an open filter menu stays at its button.
        this.$nextTick(() => window.dispatchEvent(new Event('resize')));
        const url = location.pathname + query + location.hash;
        if (step) history.pushState(null, '', url);
        else history.replaceState(null, '', url);
      },
      restore() {
        const { q, sel, cmp, sort } = readUrl(location.search);
        Object.assign(this, { q, sel, cmp: cmp.filter((id) => byId[id]), sort });
      },
    };
  }

  document.addEventListener('alpine:init', () => window.Alpine.data('gfAtlas', atlas));
})();
