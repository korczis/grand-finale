// The one table of the site (parts/table.html, rule project.tables-are-one-component). The page
// already carries every row and fact; this adds the search, the filters, the sorting and the count,
// and keeps them in the address under the table's own id (`?<id>-q=`, `?<id>-sort=`, a minus for
// descending, `?<id>-<column>=`), so two tables on one page never share a word of it.
document.addEventListener('alpine:init', () => {
  // A search finds "situace" in "Situace" and "rizeni" in "řízení".
  const fold = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

  window.Alpine.data('gfTable', (id) => {
    // The rows and the columns stay outside Alpine's reactivity: they are the page's own nodes.
    let rows = [];
    const cols = {};
    return {
      q: '',
      sort: '',
      dir: 'asc',
      f: {},
      shown: 0,
      wide: false,

      init() {
        rows = [...this.$refs.body.rows];
        this.$root.querySelectorAll('thead th').forEach((th, i) => { cols[th.dataset.col] = i; });
        const url = new URLSearchParams(location.search);
        this.q = url.get(`${id}-q`) || '';
        const sort = url.get(`${id}-sort`) || '';
        const key = sort.replace(/^-/, '');
        if (this.$root.querySelector(`[data-sort-by="${CSS.escape(key)}"]`)) {
          this.sort = key;
          this.dir = sort.startsWith('-') ? 'desc' : 'asc';
        }
        // A filter the address names with a value the column does not hold is no filter.
        this.f = Object.fromEntries([...this.$root.querySelectorAll('[data-table-facet]')].map((s) => {
          const v = url.get(`${id}-${s.dataset.tableFacet}`) || '';
          return [s.dataset.tableFacet, [...s.options].some((o) => o.value === v) ? v : ''];
        }));
        this.apply(false);
        // Measured again when the box gets another width, or is shown at last.
        const { box } = this.$refs;
        new ResizeObserver(() => { this.wide = box.scrollWidth > box.clientWidth; }).observe(box);
      },

      get filtered() {
        return this.q !== '' || Object.values(this.f).some(Boolean);
      },

      ariaSort(key) {
        if (this.sort !== key) return 'none';
        return this.dir === 'asc' ? 'ascending' : 'descending';
      },

      /** The first click on a column sorts up, the next one down. */
      sortBy(key) {
        this.dir = this.sort === key && this.dir === 'asc' ? 'desc' : 'asc';
        this.sort = key;
        this.apply();
      },

      /** The cards of a list have no heads to click: a column chosen by name sorts up, none is the page's order. */
      order(key) {
        this.dir = 'asc';
        this.sort = key;
        this.apply();
      },

      clear() {
        this.q = '';
        Object.keys(this.f).forEach((k) => { this.f[k] = ''; });
        this.apply();
        this.$root.querySelector('[data-table-search]').focus();
      },

      key(row, col) {
        // A result that a verification report fills in has no key of its own.
        const cell = row.cells[cols[col]];
        return cell.dataset.sort ?? cell.textContent.trim().toLowerCase();
      },

      apply(remember = true) {
        const words = fold(this.q).split(/\s+/).filter(Boolean);
        let shown = 0;
        for (const r of rows) {
          const text = fold(r.textContent);
          const keep = words.every((w) => text.includes(w))
            && Object.entries(this.f).every(([k, v]) => !v || this.key(r, k) === v);
          r.hidden = !keep;
          shown += keep ? 1 : 0;
        }
        this.shown = shown;
        const order = [...rows];
        if (this.sort) {
          const sign = this.dir === 'asc' ? 1 : -1;
          const lang = document.documentElement.lang;
          order.sort((a, b) => sign * this.key(a, this.sort).localeCompare(this.key(b, this.sort), lang, { numeric: true }));
        }
        this.$refs.body.append(...order);
        // What is drawn from the same rows beside the table (gfList) follows it.
        const kept = order.filter((r) => !r.hidden).map((r) => rows.indexOf(r));
        this.$dispatch('gf:rows', { kept, sorted: this.sort !== '' });
        if (remember) this.remember();
      },

      remember() {
        const url = new URL(location.href);
        const set = (k, v) => (v ? url.searchParams.set(`${id}-${k}`, v) : url.searchParams.delete(`${id}-${k}`));
        set('q', this.q);
        set('sort', this.sort && `${this.dir === 'desc' ? '-' : ''}${this.sort}`);
        Object.entries(this.f).forEach(([k, v]) => set(k, v));
        history.replaceState(history.state, '', url);
      },
    };
  });
});
