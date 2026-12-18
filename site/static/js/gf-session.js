// A recorded safety session, minute by minute (parts/session.html). Everything it says is in the
// page: this component only chooses a case and a time. `check` replays the case with the engine
// itself (gfEngine in gf-sim.js) and compares the digest with the recorded one.
document.addEventListener('alpine:init', () => {
  window.Alpine.data('gfSession', (cases, data, start) => ({
    ready: false,
    id: cases[0].id,
    minute: 0,
    timer: null,
    same: null,
    error: '',
    digest: '',
    init() {
      const q = new URLSearchParams(location.search);
      const asked = cases.find((c) => c.id === q.get('case'));
      this.pick((asked || cases[0]).id, false);
      const minute = Number(q.get('minute'));
      if (asked && q.has('minute') && minute >= 0 && minute <= this.current.until) this.minute = Math.ceil(minute);
      this.ready = true;
    },
    destroy() {
      this.pause();
    },
    get current() {
      return cases.find((c) => c.id === this.id);
    },
    /** The last thing that happened by the chosen minute. */
    get now() {
      return this.current.moments.findLast((m) => m.at <= this.minute) || this.current.moments[0];
    },
    /** The last position that arrived by the chosen minute. */
    get fix() {
      return this.current.fixes.findLast((f) => f.at <= this.minute) || null;
    },
    /** Whether the engine called the position unknown after it last arrived. */
    get lost() {
      const since = this.fix ? this.fix.at : -1;
      return this.current.moments.some((m) => /^geo\.(stale|unavailable)$/.test(m.rule) && m.at > since && m.at <= this.minute);
    },
    /** Every position so far, as dots: a path of zero-length strokes with round ends. */
    get trail() {
      return this.current.fixes.filter((f) => f.at <= this.minute).map((f) => `M${f.x} ${f.y}h0`).join('');
    },
    /** Choose a case and stop at the first moment that tells somebody or makes the state unknown. */
    pick(id, write = true) {
      this.pause();
      this.id = id;
      const { moments } = this.current;
      const telling = moments.find((m) => m.told.length || m.phase === 'paused_unknown') || moments.at(-1);
      this.minute = Math.ceil(telling.at);
      this.same = null;
      this.error = '';
      if (write) this.write();
    },
    go(minute) {
      this.pause();
      this.minute = minute;
      this.write();
    },
    /** To the next (1) or the previous (-1) thing that happened. */
    step(by) {
      const at = this.current.moments.map((m) => Math.ceil(m.at));
      const to = by > 0 ? at.find((t) => t > this.minute) : at.findLast((t) => t < this.minute);
      this.go(to ?? (by > 0 ? this.current.until : 0));
    },
    play() {
      if (this.timer) {
        this.pause();
        this.write();
        return;
      }
      if (this.minute >= this.current.until) this.minute = 0;
      this.timer = setInterval(() => {
        this.minute = Math.min(this.minute + 1, this.current.until);
        if (this.minute >= this.current.until) this.play();
      }, 80);
    },
    pause() {
      clearInterval(this.timer);
      this.timer = null;
    },
    write() {
      const url = new URL(location.href);
      url.searchParams.set('case', this.id);
      url.searchParams.set('minute', this.minute);
      history.replaceState(history.state, '', url);
    },
    /** The time of day `minute` minutes after the session's start. */
    clock(minute) {
      const [h, m] = start.split(':').map(Number);
      const t = h * 60 + m + minute;
      return `${String(Math.floor(t / 60) % 24).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}`;
    },
    async check() {
      const { id } = this;
      this.error = '';
      try {
        const [engine, file] = await Promise.all([window.gfEngine(), fetch(data).then((r) => (r.ok ? r.json() : Promise.reject(new Error(`HTTP ${r.status}`))))]);
        const { scenario, trace_digest: recorded } = file.cases.find((c) => c.scenario.id === id);
        const run = engine({ op: 'safety_simulate', session: file.session, scenario });
        this.digest = run.trace_digest;
        this.same = run.trace_digest === recorded;
      } catch (e) {
        this.error = e.message;
      }
    },
  }));
});
