// The landing's live parts (rule project.landing-is-dense-and-live): the stories filtered by how
// their run ended, with the filter in the URL; the steps "from a check-in to a decision" chained
// with the timeline chart beside them and played on request; and the build the reader sees, its
// age counted live and a newer deploy announced without a reload.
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

    /** Stories narrowed to the runs that ended one way; `outcome` in the URL keeps the choice. */
    Alpine.data('gfStories', () => ({
      outcome: param('outcome'),
      choose(o) {
        this.outcome = this.outcome === o ? '' : o;
        keep('outcome', this.outcome);
      },
      shown(state) {
        return !this.outcome || this.outcome === state;
      },
    }));

    /** The highlighted steps of the reference run: one is chosen, the chart marks it, a mark
     * chosen on the chart chooses it here, and play walks them in order. */
    Alpine.data('gfRunSteps', (ids) => ({
      ids,
      now: ids[0],
      playing: false,
      init() {
        window.addEventListener('gf:go', (ev) => {
          const at = this.ids.indexOf(this.now);
          this.pick(ev.detail.n ?? this.ids[Math.min(this.ids.length - 1, Math.max(0, at + ev.detail.by))]);
        });
      },
      pick(n) {
        this.now = n;
        window.dispatchEvent(new CustomEvent('gf:step', { detail: { n } }));
      },
      play() {
        if (this.playing) {
          clearInterval(this.timer);
          this.playing = false;
          return;
        }
        this.playing = true;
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

    /** The build this page comes from: its age in words, counted live, and a newer one noticed. */
    Alpine.data('gfLive', (commit, builtAt) => ({
      ago: '',
      newer: false,
      init() {
        this.tick();
        this.clock = setInterval(() => this.tick(), 30000);
        this.poll = setInterval(() => this.check(), 60000);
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
          const r = await fetch(`${base()}build.json`, { cache: 'no-store' });
          const b = await r.json();
          this.newer = Boolean(b.commit) && b.commit !== commit;
        } catch {
          // Offline or a deploy in flight: the next check asks again.
        }
        return this;
      },
    }));
  });
})();
