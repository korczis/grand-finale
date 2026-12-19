// The one list of the site (rule project.lists-are-one-component), drawn by gf/parts/collection.html:
// every index of things shows its items as dense cards or as a table, finds them by words, sorts them
// and keeps all three in the address under its own keys (`?<id>-q=`, `?<id>-sort=`, `?<id>-view=`),
// so a chosen list is a link. The markup holds every item in both views; without JavaScript the
// cards are shown in their groups. A sorted card keeps its place in the markup and is given its
// place in the grid (CSS `order`); a table's rows are put in order, as a table has no such place.
(() => {
  /** Text without accents and case, so "predani" finds "Předání". */
  const plain = (t) => (t || '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

  /** How the items are put in order: as the page lists them, by name, by status, by group. */
  const ORDERS = {
    given: (a, b) => a.at - b.at,
    name: (a, b) => a.title.localeCompare(b.title) || a.at - b.at,
    status: (a, b) => a.status.localeCompare(b.status) || a.title.localeCompare(b.title) || a.at - b.at,
    group: (a, b) => a.group.localeCompare(b.group) || a.at - b.at,
  };

  document.addEventListener('alpine:init', () => {
    window.Alpine.data('gfList', (id, views, sorts) => ({
      q: '',
      sort: sorts[0],
      view: views[0],
      shown: 0,
      total: 0,
      /** Each view's items, read once from the markup. */
      items: {},
      init() {
        for (const v of views) {
          const holder = this.$root.querySelector(`[data-list-view="${v}"]`);
          this.items[v] = [...holder.querySelectorAll('[data-list-item]')].map((el, at) => ({
            el,
            at,
            title: el.dataset.title,
            status: el.dataset.status || '',
            group: el.dataset.listG || '',
            text: plain(el.textContent),
          }));
        }
        this.restore();
        window.addEventListener('popstate', () => this.restore());
      },
      /** The address's choice, or the list's first one; a value the list does not offer leaves it. */
      restore() {
        const url = new URL(location.href);
        let dropped = false;
        const read = (name, allowed, first) => {
          const asked = url.searchParams.get(`${id}-${name}`);
          if (asked === null) return first;
          if (allowed === null || allowed.includes(asked)) return asked;
          url.searchParams.delete(`${id}-${name}`);
          dropped = true;
          return first;
        };
        this.q = read('q', null, '');
        this.sort = read('sort', sorts, sorts[0]);
        this.view = read('view', views, views[0]);
        if (dropped) history.replaceState(null, '', url);
        this.apply();
      },
      /** Writes the list's state into the address, leaving every other key as it is. A typed word
       * replaces the entry; a chosen sort or view is an entry of its own. */
      keep(entry) {
        const url = new URL(location.href);
        for (const [name, value, first] of [['q', this.q.trim(), ''], ['sort', this.sort, sorts[0]], ['view', this.view, views[0]]]) {
          if (value === first) url.searchParams.delete(`${id}-${name}`);
          else url.searchParams.set(`${id}-${name}`, value);
        }
        if (url.href === location.href) return;
        history[entry ? 'pushState' : 'replaceState'](null, '', url);
      },
      find() {
        this.apply();
        this.keep(false);
      },
      order(sort) {
        this.sort = sort;
        this.apply();
        this.keep(true);
      },
      look(view) {
        this.view = view;
        this.apply();
        this.keep(true);
      },
      /** Shows the items whose text holds every word, in the chosen order, and hides a group with
       * none left. A group's heading names the group only while the items stand in their groups. */
      apply() {
        const words = plain(this.q).split(/\s+/).filter(Boolean);
        const grouped = this.sort === 'given' || this.sort === 'group';
        for (const v of views) {
          const list = this.items[v];
          const ranked = [...list].sort(ORDERS[this.sort]);
          const kept = new Set();
          ranked.forEach((it, place) => {
            const hit = words.every((w) => it.text.includes(w));
            it.el.hidden = !hit;
            it.el.style.order = grouped ? '' : String(place);
            if (hit) kept.add(it.group);
          });
          const rows = list[0]?.el.tagName === 'TR' && list[0].el.parentElement;
          if (rows) rows.append(...(this.sort === 'given' ? list : ranked).map((it) => it.el));
          for (const head of this.$root.querySelectorAll(`[data-list-view="${v}"] [data-list-group]`)) {
            head.hidden = !grouped || !kept.has(head.dataset.listGroup);
          }
          if (v === this.view) {
            this.shown = list.filter((it) => !it.el.hidden).length;
            this.total = list.length;
          }
        }
        this.$root.dataset.listFlat = grouped ? 'false' : 'true';
      },
      /** Arrows, Home and End move between the view buttons. */
      tab(ev) {
        const i = views.indexOf(this.view);
        const n = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: views.length - 1 }[ev.key];
        if (n === undefined || ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
        ev.preventDefault();
        this.look(views[(n + views.length) % views.length]);
        this.$root.querySelector(`[data-list-tab="${this.view}"]`).focus();
      },
      reset() {
        this.q = '';
        this.sort = sorts[0];
        this.apply();
        this.keep(true);
      },
    }));
  });
})();
