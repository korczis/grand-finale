// The one view switch of the site, drawn by gf/parts/views.html: the views of a page (gfViews,
// `?view=`) and the views of a figure of parts and their connections (gfParts, rule
// project.composition-is-one-component, gf/parts/composition.html, `?<key>=`). A view is a panel; tabs
// from md up and a select on a phone choose it, the arrows, Home and End move between the tabs, a
// choice gets its own entry in the browser's history, and an in-page anchor inside a view opens that
// view, so a link is never a link to something hidden.
// A list shows its items as cards or as the one table (gfList, rule project.lists-are-one-component,
// gf/parts/collection.html, `?<id>-view=`), and the cards follow what the table finds and sorts.
(() => {
  /** A switch between `views`, kept in the URL under `key`; `first` is what a reader sees before
   * choosing. A view is the panel `#<prefix>view-<id>`: a page's own views have no prefix, a figure's
   * views the figure's id. */
  const switcher = (views, key, first, prefix) => ({
    views,
    view: first,
    /** The address names a step, and this switch has the view that plays steps. */
    stepped() {
      return views.includes('flow') && new URLSearchParams(location.search).has('step');
    },
    restore() {
      const url = new URL(location.href);
      const asked = url.searchParams.get(key);
      // A step with no view is shown where steps are played; a view nobody knows leaves the address.
      const start = this.stepped() ? 'flow' : first;
      const at = location.hash.length > 1 && document.getElementById(location.hash.slice(1));
      const holder = at && views.find((v) => document.getElementById(`${prefix}view-${v}`)?.contains(at));
      this.view = views.includes(asked) ? asked : holder && start !== 'flow' ? holder : start;
      // The browser looked for the anchor before its view was shown.
      if (holder && this.view === holder) this.$nextTick(() => at.scrollIntoView());
      if (asked === null || views.includes(asked)) return;
      url.searchParams.delete(key);
      history.replaceState(null, '', url);
    },
    /** A reader chose a view: it gets its own entry in the browser's history, and the other figures
     * that keep their view under the same key follow (the drawings of one player are one figure). */
    look(id) {
      if (id === this.view) return;
      this.view = id;
      const url = new URL(location.href);
      url.searchParams.set(key, id);
      history.pushState(null, '', url);
      window.dispatchEvent(new CustomEvent('gf:look', { detail: { key, view: id } }));
    },
    /** Show a view, then act on it: Alpine reveals it in the next frame, and only then can the page
     * move to it. */
    show(id, act) {
      this.look(id);
      this.$nextTick(() => requestAnimationFrame(() => act()));
    },
    /** Arrows, Home and End move between the tabs and never reach a player. */
    tab(ev) {
      const i = views.indexOf(this.view);
      const n = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: views.length - 1 }[ev.key];
      if (n === undefined || ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
      ev.preventDefault();
      ev.stopPropagation();
      this.look(views[(n + views.length) % views.length]);
      ev.currentTarget.querySelector(`[data-tab="${this.view}"], [data-look="${this.view}"]`).focus();
    },
  });

  document.addEventListener('alpine:init', () => {
    const { Alpine } = window;

    // A scenario's or an audience's views (?view=<id>, rule project.presentation-doctrine line 2):
    // the first one is the default and needs no parameter.
    Alpine.data('gfViews', (views) => ({
      ...switcher(views, 'view', views[0], ''),
      init() {
        this.restore();
        window.addEventListener('popstate', () => this.restore());
        // A link to a step opens on it. The simulation around this component looked for it before
        // any view was chosen, so it is done here once the view is on the page.
        if (this.stepped()) this.$nextTick(() => this.focus(false));
      },
    }));

    // What a thing consists of and how its parts connect: the drawing, a tree and a table of one
    // projection. `id` names the figure's panels and parts, `key` keeps its view in the URL. A part
    // chosen in the tree or the table is shown in the drawing. A figure that `follow`s a player, a
    // walk or the editor marks the part the current step is on in its tree and table too, and a
    // `live` one (the editor) lists the plan being edited and what the validator says about it.
    Alpine.data('gfParts', (id, key, views, first, follow = false, live = false) => ({
      ...switcher(views, key, first, `${id}-`),
      // Every field is declared here: an undeclared one would be read from, and written to, the
      // component this figure is nested in.
      now: '',
      shut: [],
      found: [],
      topology: null,
      init() {
        this.restore();
        window.addEventListener('popstate', () => this.restore());
        window.addEventListener('gf:look', (ev) => {
          if (ev.detail.key === key && views.includes(ev.detail.view)) this.view = ev.detail.view;
        });
        if (follow) {
          const rows = this.$root.querySelectorAll('[data-table-row]');
          window.addEventListener('gf:step', (ev) => {
            this.now = ev.detail.node || '';
            for (const r of rows) {
              if (r.dataset.node === this.now) r.setAttribute('aria-current', 'step');
              else r.removeAttribute('aria-current');
            }
          });
        }
        if (live) {
          window.addEventListener('gf:graph', (ev) => { this.topology = ev.detail; });
          window.addEventListener('gf:found', (ev) => { this.found = ev.detail; });
        }
      },
      /** A part's name in the tree or the table was pressed. */
      chosen(ev) {
        const part = ev.target.closest('[data-locate]')?.closest('[data-node]');
        if (part) this.locate(part.dataset.node);
      },
      /** Show a part in the drawing, which chooses it as soon as it is drawn. */
      locate(node) {
        this.look('graph');
        this.$nextTick(() => this.$root.querySelector('[data-graph]').dispatchEvent(new CustomEvent('gf:show', { detail: { node } })));
      },
      /** Fold a part's connections in the tree away, or show them again. */
      fold(node) {
        this.shut = this.shut.includes(node) ? this.shut.filter((x) => x !== node) : [...this.shut, node];
      },
      /** What the validator says about one part of the plan being edited. */
      about(node) {
        return this.found.filter((f) => f.node === node);
      },
    }));

    // An index of pages: cards, or the one table (gfTable) of the same items, which holds the search,
    // the filters and the sort for both.
    Alpine.data('gfList', (id) => ({
      ...switcher(['cards', 'table'], `${id}-view`, 'cards', `${id}-`),
      init() {
        this.restore();
        window.addEventListener('popstate', () => this.restore());
      },
      /** The table shows the items `kept`, by their place in the page's order. The cards show the same
       * ones, in the table's order when a reader sorted it; only the page's own order has groups.
       * A group's heading says how many of its cards are shown. */
      follow({ kept, sorted }) {
        const place = new Map(kept.map((item, at) => [item, at]));
        let item = 0;
        let head = null;
        let shown = 0;
        for (const li of this.$root.querySelector('[data-list-view="cards"]').children) {
          if ('listGroup' in li.dataset) {
            head = li;
            head.hidden = true;
            shown = 0;
            continue;
          }
          const at = place.get(item);
          item += 1;
          li.hidden = at === undefined;
          li.style.order = sorted && !li.hidden ? at : '';
          if (head && !li.hidden && !sorted) {
            head.hidden = false;
            shown += 1;
            head.querySelector('[data-group-count]').textContent = shown;
          }
        }
      },
    }));
  });
})();
