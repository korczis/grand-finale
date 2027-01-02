// The landing's live parts (rule project.landing-is-dense-and-live): the demonstration's runs of
// one plan (I0432); the stories filtered by how their run ended and by need, with the filters in
// the URL; the steps "from a check-in to a decision" chained with the timeline chart beside them
// and played on request; and the build the reader sees, its age counted live and a newer deploy
// announced without a reload.
(() => {
  const base = () => document.body.dataset.base || '/';
  const param = (k) => new URLSearchParams(location.search).get(k) || '';
  const keep = (k, v) => {
    const url = new URL(location.href);
    if (v) url.searchParams.set(k, v); else url.searchParams.delete(k);
    history.replaceState(history.state, '', url);
  };

  document.addEventListener('alpine:init', () => {
    const { Alpine } = window;

    /** Stories narrowed to the runs that ended one way and to one need; `outcome` and `need` in
     * the URL keep the choices. A need chosen above the catalogue (`gf:need`) also brings it on
     * the screen. */
    Alpine.data('gfStories', () => ({
      outcome: param('outcome'),
      need: param('need'),
      choose(o) {
        this.outcome = this.outcome === o ? '' : o;
        keep('outcome', this.outcome);
      },
      pick(n, show = false) {
        this.need = show || this.need !== n ? n : '';
        keep('need', this.need);
        if (show) this.$root.scrollIntoView({ block: 'start' });
      },
      shown(state, need) {
        return (!this.outcome || this.outcome === state) && (!this.need || this.need === need);
      },
    }));

    /** The demonstration: one run of the plan shown at a time, the one the hero plays first, the
     * chosen one kept in the URL (`run`); the arrow keys move between the runs as in a tab list. */
    Alpine.data('gfDemo', (ids, first) => ({
      ids,
      now: ids.includes(param('run')) ? param('run') : first,
      choose(id) {
        this.now = id;
        keep('run', id === first ? '' : id);
      },
      keys(ev) {
        const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[ev.key];
        if (!by) return;
        ev.preventDefault();
        const next = this.ids[(this.ids.indexOf(this.now) + by + this.ids.length) % this.ids.length];
        this.choose(next);
        this.$root.querySelector(`[data-demo-choice="${next}"]`).focus();
      },
    }));

    /** The highlighted steps of the reference run: one is chosen, the chart of the same run marks
     * it, and play walks them in order. The chart shows every step of the run: one chosen there
     * opens the highlighted step it belongs to, the last one at or before it. */
    Alpine.data('gfRunSteps', (ids, run) => ({
      ids,
      now: ids[0],
      playing: false,
      timer: 0,
      leave: null,
      init() {
        const follow = ({ detail }) => {
          if (detail.run === run) this.now = this.ids.findLast((n) => n <= detail.n) ?? this.ids[0];
        };
        window.addEventListener('gf:go', follow);
        this.leave = () => window.removeEventListener('gf:go', follow);
        // The chart starts on the step this list starts on.
        this.$nextTick(() => this.pick(this.now));
      },
      destroy() {
        clearInterval(this.timer);
        this.leave();
      },
      pick(n) {
        this.now = n;
        window.dispatchEvent(new CustomEvent('gf:step', { detail: { n, run } }));
      },
      /** A step's row is a link to its moment in the simulation; here it opens in place, unless the
       * reader asks for a new tab. */
      take(ev, n) {
        if (ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
        ev.preventDefault();
        this.pick(n);
      },
      play() {
        if (this.playing) {
          clearInterval(this.timer);
          this.playing = false;
          return;
        }
        this.playing = true;
        // After the end it is played again from the beginning.
        if (this.now === this.ids.at(-1)) this.pick(this.ids[0]);
        this.timer = setInterval(() => {
          const at = this.ids.indexOf(this.now);
          if (at >= this.ids.length - 1) {
            this.play();
            return;
          }
          this.pick(this.ids[at + 1]);
        }, 1600);
      },
    }));

    /** The marks of a story's run, each a link to its step: the one under the pointer or the focus
     * is named below them. One tab stop for them all; the arrows, Home and End move between them. */
    Alpine.data('gfRunMarks', () => ({
      hint: '',
      marks: [],
      init() {
        this.marks = [...this.$root.querySelectorAll('[data-run-strip] a')];
        this.stop(this.marks[0]);
      },
      stop(mark) {
        for (const m of this.marks) m.tabIndex = m === mark ? 0 : -1;
      },
      name(ev) {
        this.hint = ev.target.closest('a')?.getAttribute('aria-label') ?? '';
      },
      keys(ev) {
        const at = this.marks.indexOf(ev.target);
        const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: this.marks.length - 1 }[ev.key];
        if (!this.marks[to]) return;
        ev.preventDefault();
        this.stop(this.marks[to]);
        this.marks[to].focus();
      },
    }));

    /** The build this page comes from: its age in words, counted live, and a newer one noticed.
     * One question at a time: the next one waits for the answer to the last. */
    Alpine.data('gfLive', (commit, builtAt) => ({
      ago: '',
      newer: false,
      clock: 0,
      poll: 0,
      gone: false,
      init() {
        this.tick();
        this.clock = setInterval(() => this.tick(), 30000);
        this.next();
      },
      destroy() {
        this.gone = true;
        clearInterval(this.clock);
        clearTimeout(this.poll);
      },
      next() {
        this.poll = setTimeout(async () => {
          await this.check();
          if (!this.gone) this.next();
        }, 60000);
      },
      tick(now = Date.now()) {
        const s = Math.round((Date.parse(builtAt) - now) / 1000);
        const [n, unit] = Math.abs(s) < 3600 ? [Math.round(s / 60), 'minute']
          : Math.abs(s) < 86400 ? [Math.round(s / 3600), 'hour'] : [Math.round(s / 86400), 'day'];
        this.ago = new Intl.RelativeTimeFormat(document.documentElement.lang || 'en', { numeric: 'auto' }).format(n, unit);
        return this;
      },
      async check() {
        if (document.hidden) return this;
        try {
          const r = await fetch(`${base()}build.json`, { cache: 'no-store', signal: AbortSignal.timeout(20000) });
          const b = await r.json();
          // Newer is a later build of another commit: an edge may still answer with an older one.
          this.newer = b.commit !== commit && Date.parse(b.built_at) > Date.parse(builtAt);
        } catch {
          // Offline or a deploy in flight: the next check asks again.
        }
        return this;
      },
    }));
  });
})();
