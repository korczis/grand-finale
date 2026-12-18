// The simulation pages' Alpine components. The engine is the Rust core compiled to WASM
// (crates/gf-wasm, raw C ABI: gf_alloc, gf_free, gf_call returning (ptr << 32) | len); it is
// fetched only when a reader runs a simulation or opens the editor (load on use).
(() => {
  const base = () => document.body.dataset.base || '/';
  let engine = null;

  async function load() {
    if (engine) return engine;
    engine = (async () => {
      const res = await fetch(`${base()}wasm/gf_wasm.wasm`);
      if (!res.ok) throw new Error(`gf_wasm.wasm: HTTP ${res.status}`);
      const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
      const x = instance.exports;
      const enc = new TextEncoder();
      const dec = new TextDecoder();
      return (request) => {
        const bytes = enc.encode(JSON.stringify(request));
        const ptr = x.gf_alloc(bytes.length);
        new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
        const packed = BigInt.asUintN(64, BigInt(x.gf_call(ptr, bytes.length)));
        x.gf_free(ptr, bytes.length);
        const outPtr = Number(packed >> 32n);
        const outLen = Number(packed & 0xffffffffn);
        const text = dec.decode(new Uint8Array(x.memory.buffer, outPtr, outLen).slice());
        x.gf_free(outPtr, outLen);
        const reply = JSON.parse(text);
        if (!reply.ok) throw new Error(reply.error);
        return reply.result;
      };
    })();
    // A failed load is forgotten, so the next run fetches the engine again.
    engine.catch(() => { engine = null; });
    return engine;
  }
  window.gfEngine = load;

  const fetchJson = async (url) => {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
    return r.json();
  };

  document.addEventListener('alpine:init', () => {
    const Alpine = window.Alpine;

    // The player both pages share: the step (kept in the URL), play, pause, keys and the engine
    // run. Every step change says which plan node it is on and which edge led there (`gf:step`),
    // so the graph marks them; `nodes`, `edges` and `offsets` come from the trace computed when
    // the site was built.
    const player = (data, total, nodes = [], offsets = []) => ({
      ready: true,
      data,
      total,
      nodes,
      edges: [],
      offsets,
      labels: [],
      loading: false,
      adjusted: false,
      missed: null,
      copied: '',
      step: 1,
      playing: false,
      timer: null,
      speed: 1,
      busy: false,
      error: '',
      digest: '',
      match: false,
      events: 0,
      runs: 0,
      /** Tell the graph which node the current step is on and which edge led to it. */
      mark() {
        const i = this.step - 1;
        window.dispatchEvent(new CustomEvent('gf:step', { detail: { n: this.step, node: this.nodes[i] || '', edge: this.edges[i] || '' } }));
      },
      /** The step's place in the URL. */
      address(url, n) {
        url.searchParams.set('step', String(n));
        url.hash = `s${n}`;
      },
      /** What other components ask of the player: a step from the graph's full screen (`gf:go`).
       * They ask by an event, because a component nested in this one that called `go` itself would
       * run it against its own `mark` and `now`. */
      hear() {
        window.addEventListener('gf:go', (ev) => this.go(this.step + ev.detail.by));
      },
      /** The step an address asks for: a whole number inside the run, else the nearest one, and
       * then the reader is told (`adjusted`) and the address is put right. */
      ask(text) {
        const n = Number(text);
        this.step = Math.min(Math.max(1, Math.trunc(n) || 1), this.total);
        if (text === null || this.step === n) return;
        this.adjusted = true;
        this.write();
      },
      write() {
        const url = new URL(location.href);
        this.address(url, this.step);
        history.replaceState(null, '', url);
      },
      go(n) {
        if (!this.ready || this.loading || n < 1 || n > this.total) return;
        this.step = n;
        this.missed = null;
        this.adjusted = false;
        this.copied = '';
        this.write();
        this.mark();
        this.focus(true);
      },
      /** The next step on `node` after the current one (wrapping to the start); a node the
       * trace never reached moves nothing. */
      seek(node) {
        if (!node) return false;
        const after = this.nodes.findIndex((x, i) => i >= this.step && x === node);
        const i = after >= 0 ? after : this.nodes.indexOf(node);
        if (i < 0) return false;
        this.pause();
        this.go(i + 1);
        return true;
      },
      /** Where the current step is shown: the player, or the step's line in a view that shows the
       * timeline or the record instead; null where no view on the page shows a step. */
      place() {
        const line = document.querySelector('[data-timeline] [aria-current=step]');
        return [document.getElementById('player'), line, document.getElementById(`s${this.step}`)]
          .find((x) => x && x.getClientRects().length > 0) ?? null;
      },
      /** Keep the player in view: stepping moves the page only when the player is off screen;
       * playing (`start`) brings it to the top. */
      focus(smooth, start = false) {
        const el = this.place();
        if (!el) return;
        const r = el.getBoundingClientRect();
        if (start ? r.top >= 0 && r.top < 120 : r.top < innerHeight - 120 && r.bottom > 120) return;
        const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        el.scrollIntoView({ behavior: smooth && !reduce ? 'smooth' : 'auto', block: 'start' });
      },
      /** Play steps one by one from the current one (from the start when at the end); the
       * engine runs once in the browser so the graph also shows the path it took. */
      play() {
        if (this.playing) return this.pause();
        this.playing = true;
        if (!this.digest && !this.busy) this.run();
        if (this.step >= this.total) this.go(1);
        this.focus(true, true);
        this.tick();
      },
      tick() {
        clearInterval(this.timer);
        this.timer = setInterval(() => (this.step >= this.total ? this.pause() : this.go(this.step + 1)), 1600 / this.speed);
      },
      /** 1×, 2× and 4×, in a loop; a running player keeps playing at the new pace. */
      faster() {
        this.speed = this.speed >= 4 ? 1 : this.speed * 2;
        if (this.playing) this.tick();
      },
      pause() {
        clearInterval(this.timer);
        this.timer = null;
        this.playing = false;
      },
      /** ← and → move a step, the space bar plays and pauses; never while typing, inside the
       * graph (its arrows pan), over a control that the space bar already presses, in a region
       * that scrolls by these keys, or while the player is out of sight. */
      key(ev) {
        const t = ev.target;
        if (!this.ready || ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey || t.isContentEditable) return;
        if (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.closest('[data-graph], [role=region][tabindex]')) return;
        const box = this.place()?.getBoundingClientRect();
        if (!box || box.bottom < 0 || box.top > innerHeight) return;
        if (ev.key === 'ArrowLeft' || ev.key === 'ArrowRight') {
          ev.preventDefault();
          this.go(this.step + (ev.key === 'ArrowRight' ? 1 : -1));
        } else if (ev.key === ' ' && !/^(BUTTON|A|SUMMARY)$/.test(t.tagName)) {
          ev.preventDefault();
          this.play();
        }
      },
      async run() {
        if (this.loading) return;
        const run = ++this.runs;
        this.busy = true;
        this.error = '';
        this.digest = '';
        try {
          const [call, fixture] = await Promise.all([load(), fetchJson(this.data)]);
          // Another situation was chosen meanwhile: its own run answers for it.
          if (run !== this.runs) return;
          const r = call({ op: 'simulate', plan: fixture.plan, scenario: fixture.scenario });
          this.digest = r.trace.trace_digest;
          this.events = r.trace.events.length;
          this.match = this.digest === fixture.expect.trace_digest && r.trace.status.state === fixture.expect.state;
          document.body.dataset.simDigest = this.digest;
          document.body.dataset.simMatch = String(this.match);
          window.dispatchEvent(new CustomEvent('gf:trace', { detail: r.trace }));
        } catch (e) {
          if (run === this.runs) this.error = String(e.message || e);
        } finally {
          if (run === this.runs) this.busy = false;
        }
      },
    });

    // One simulation page: its own trace, its steps static in the markup.
    Alpine.data('gfSim', (data, total, nodes, offsets) => ({
      ...player(data, total, nodes, offsets),
      init() {
        const asked = () => new URLSearchParams(location.search).get('step') ?? (/^#s(\d+)$/.exec(location.hash) || [])[1] ?? null;
        this.labels = [...document.querySelectorAll('[data-step-label]')].map((x) => x.textContent);
        this.ask(asked());
        this.hear();
        // Back and forward bring the step of that address, not only its view.
        window.addEventListener('popstate', () => {
          this.pause();
          this.ask(asked());
          this.mark();
        });
        // Both ways: a node chosen in the graph moves to the next step on it.
        window.addEventListener('gf:node', (ev) => this.seek(ev.detail.node));
        this.$nextTick(() => {
          this.mark();
          if (asked()) this.focus(false);
        });
      },
    }));

    // A scenario's switchable views (?view=<id>, rule project.presentation-doctrine line 2): the
    // first one is the default and needs no parameter. An in-page anchor that lives inside a view
    // opens it, so a link to a step or a heading is never a link to something hidden.
    Alpine.data('gfViews', (views) => ({
      views,
      view: views[0],
      init() {
        this.restore();
        window.addEventListener('popstate', () => this.restore());
        // A link to a step opens on it. The simulation around this component looked for it before
        // any view was chosen, so it is done here once the view is on the page.
        if (this.stepped()) this.$nextTick(() => this.focus(false));
      },
      /** The address names a step, and this page has the view that plays steps. */
      stepped() {
        return views.includes('flow') && new URLSearchParams(location.search).has('step');
      },
      restore() {
        const url = new URL(location.href);
        const asked = url.searchParams.get('view');
        // A step with no view is shown where steps are played; a view nobody knows leaves the address.
        const start = this.stepped() ? 'flow' : views[0];
        const at = location.hash.length > 1 && document.getElementById(location.hash.slice(1));
        const holder = at && at.closest('[data-view]');
        this.view = views.includes(asked) ? asked : holder && start !== 'flow' ? holder.dataset.view : start;
        if (asked === null || views.includes(asked)) return;
        url.searchParams.delete('view');
        history.replaceState(null, '', url);
      },
      /** A reader chose a view: it gets its own entry in the browser's history. */
      look(id) {
        if (id === this.view) return;
        this.view = id;
        const url = new URL(location.href);
        url.searchParams.set('view', id);
        history.pushState(null, '', url);
      },
      /** Show a view, then act on it: Alpine reveals it in the next frame, and only then can the
       * page move to it. */
      show(id, act) {
        this.look(id);
        this.$nextTick(() => requestAnimationFrame(() => act()));
      },
      /** Arrows, Home and End move between the tabs and never reach the player. */
      tab(ev) {
        const i = views.indexOf(this.view);
        const n = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: views.length - 1 }[ev.key];
        if (n === undefined || ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey) return;
        ev.preventDefault();
        ev.stopPropagation();
        this.look(views[(n + views.length) % views.length]);
        this.$refs.tabs.querySelector(`[data-tab="${this.view}"]`).focus();
      },
    }));

    // How it works: one plan, many situations. A situation brings its own steps (a
    // grand-finale.case/v1 file derived from the engine's trace); the chosen one and the step are
    // kept in the URL (?case=<scenario>&step=N), and back and forward move between situations.
    Alpine.data('gfCases', (cases, first) => ({
      ...player('', 0),
      ready: false,
      cases,
      id: first,
      chosen: null,
      failed: '',
      init() {
        this.hear();
        window.addEventListener('gf:node', (ev) => this.node(ev.detail.node));
        // Back and forward; a plain in-page anchor fires it too, names the view already shown and
        // leaves it alone.
        window.addEventListener('popstate', () => {
          const q = new URLSearchParams(location.search);
          const other = (q.get('case') || first) !== this.id;
          if (other || Number(q.get('step') || 1) !== this.step) this.restore(other);
        });
        const q = new URLSearchParams(location.search);
        this.restore(q.has('case') || q.has('step'));
      },
      /** The situation and step the address names; an unknown situation is the first one. */
      async restore(show) {
        const q = new URLSearchParams(location.search);
        const id = q.get('case');
        const known = id === null || cases.some((c) => c.id === id);
        await this.open(known && id ? id : first, q.get('step'), show);
        if (known || !this.ready) return;
        this.adjusted = true;
        this.write();
      },
      address(url, n) {
        url.searchParams.set('case', this.id);
        url.searchParams.set('step', String(n));
      },
      /** A reader chose a situation: it starts from its first step and gets its own entry in
       * the browser's history. */
      async choose(id) {
        const playing = this.playing;
        this.pause();
        const url = new URL(location.href);
        url.searchParams.set('case', id);
        url.searchParams.set('step', '1');
        url.hash = '';
        history.pushState(null, '', url);
        await this.open(id, '1', true);
        if (playing && this.ready) this.play();
      },
      async open(id, step, show) {
        this.id = id;
        this.failed = '';
        this.missed = null;
        this.adjusted = false;
        this.copied = '';
        // Until the new situation is here nothing can be stepped or checked: the steps and the
        // data on the page still belong to the one before. Its drawn path and its proof go at once.
        this.loading = true;
        this.runs += 1;
        this.busy = false;
        this.digest = '';
        this.error = '';
        window.dispatchEvent(new CustomEvent('gf:trace', { detail: null }));
        try {
          const c = await fetchJson(base() + this.cases.find((x) => x.id === id).src);
          if (this.id !== id) return;
          this.chosen = c;
          this.data = base() + c.data;
          this.total = c.steps.length;
          this.nodes = c.steps.map((s) => s.node);
          this.edges = c.steps.map((s) => s.edge);
          this.offsets = c.steps.map((s) => s.offset);
          this.labels = c.steps.map((s) => s.label);
          this.loading = false;
          this.ready = true;
          this.ask(step);
          this.mark();
          if (show) this.$nextTick(() => this.focus(false, true));
        } catch (e) {
          if (this.id !== id) return;
          this.loading = false;
          this.ready = false;
          this.failed = String(e.message || e);
          // The graph must not keep a place of the situation before.
          window.dispatchEvent(new CustomEvent('gf:step', { detail: { n: 0, node: '', edge: '' } }));
        }
      },
      /** Bring the current moment's chip into the strip: on every step, and when the strip gets its
       * size (a hidden one cannot be scrolled, and nothing says when the player is revealed). */
      strip() {
        const chip = this.$refs.strip.querySelector('[aria-current=step]')?.closest('li');
        if (chip) this.$refs.strip.scrollLeft = chip.offsetLeft - 96;
      },
      /** Copy the address of this view; where the browser refuses, say where to find it. */
      async share() {
        try {
          await navigator.clipboard.writeText(location.href);
          this.copied = 'yes';
        } catch {
          this.copied = 'no';
        }
      },
      /** The step shown now; an empty one until the situation is loaded. */
      get now() {
        return this.chosen ? this.chosen.steps[this.step - 1] : {};
      },
      /** A node was chosen in the graph: go to its step, or say which situations reach it. */
      node(id) {
        this.missed = null;
        if (!id || !this.ready || this.seek(id)) return;
        this.missed = this.cases.filter((c) => c.nodes.includes(id));
      },
    }));

    // The plan editor: edit, validate, re-sign with the public test key, save, reload, export,
    // import and simulate, all through the same engine.
    const KEY = 'grand-finale.editor.plan/v1';
    const SKIP = new Set(['type', 'challenge', 'attestation', 'purpose', 'first']);
    Alpine.data('gfEditor', (siteBase, branches) => ({
      plan: null,
      report: null,
      auth: '',
      errors: '',
      note: '',
      all: branches,
      branches: [],
      scenario: '',
      result: null,
      // A template is a fixture scenario named in the URL (`?template=<scenario>`): its plan
      // opens in the editor and its own scenario is the one offered first.
      template: null,
      // The editor offers only the scenarios written for the plan it holds: a scenario of
      // another plan would replay evidence that plan never asked for.
      fit() {
        const id = this.plan && this.plan.id;
        this.branches = this.all.filter((b) => b.plan === id);
        if (!this.branches.some((b) => b.scenario === this.scenario)) {
          this.scenario = this.branches.length ? this.branches[0].scenario : '';
        }
      },
      async init() {
        const t = new URLSearchParams(location.search).get('template');
        this.template = this.all.find((b) => b.scenario === t) || null;
        // The editor loads the engine when it scrolls into view; a template asked for in the URL
        // wins over a plan saved in this browser, which stays saved until the reader loads it.
        const io = new IntersectionObserver(async (entries) => {
          if (!entries.some((e) => e.isIntersecting)) return;
          io.disconnect();
          const saved = this.template ? null : this.read();
          if (saved) this.plan = saved;
          else await this.reset();
          await this.check();
        });
        io.observe(this.$el);
      },
      read() {
        try {
          const t = localStorage.getItem(KEY);
          return t ? JSON.parse(t) : null;
        } catch (e) {
          return null;
        }
      },
      fields(n) {
        const v = (k) => n.spec[k];
        const listOfText = (k) => Array.isArray(v(k)) && v(k).every((x) => typeof x === 'string');
        return Object.keys(n.spec).filter((k) => !SKIP.has(k) && (['string', 'number'].includes(typeof v(k)) || listOfText(k)));
      },
      shown(n, f) {
        return Array.isArray(n.spec[f]) ? n.spec[f].join(', ') : n.spec[f];
      },
      async check() {
        this.fit();
        try {
          const call = await load();
          this.report = call({ op: 'validate', plan: this.plan });
          this.errors = this.report.errors.map((e) => `${e.code}: ${e.message}`).join('; ');
          const a = this.report.authorization || {};
          this.auth = a.reason ? `${a.state}: ${a.reason}` : a.state || '';
        } catch (e) {
          this.report = { ok: false, errors: [] };
          this.errors = String(e.message || e);
          this.auth = '';
        }
      },
      async edit(i, f, value) {
        const n = this.plan.nodes[i];
        if (Array.isArray(n.spec[f])) n.spec[f] = value.split(',').map((x) => x.trim()).filter(Boolean);
        else n.spec[f] = typeof n.spec[f] === 'number' ? Number(value) : value;
        this.result = null;
        await this.check();
      },
      save() {
        localStorage.setItem(KEY, JSON.stringify(this.plan));
        this.note = new Date().toISOString();
      },
      async loadSaved() {
        const saved = this.read();
        if (saved) {
          this.plan = saved;
          await this.check();
        }
      },
      /** Back to the template the page was opened with, or to the reference plan. */
      async reset() {
        if (this.template) {
          this.plan = (await fetchJson(`${siteBase}sim/${this.template.scenario}.json`)).plan;
          this.scenario = this.template.scenario;
        } else this.plan = await fetchJson(`${siteBase}sim/plan.json`);
        this.result = null;
        this.note = '';
        this.errors = '';
        await this.check();
      },
      async sign() {
        const call = await load();
        this.plan = call({ op: 'sign_test', plan: this.plan });
        await this.check();
      },
      exportJson() {
        const blob = new Blob([`${JSON.stringify(this.plan, null, 2)}\n`], { type: 'application/json' });
        const a = document.createElement('a');
        a.href = URL.createObjectURL(blob);
        a.download = `${this.plan.id}.plan.json`;
        a.click();
        URL.revokeObjectURL(a.href);
      },
      async importJson(ev) {
        const file = ev.target.files && ev.target.files[0];
        if (!file) return;
        this.errors = '';
        try {
          this.plan = JSON.parse(await file.text());
        } catch (e) {
          this.errors = String(e.message || e);
          return;
        }
        this.result = null;
        await this.check();
      },
      /** The command that replays the same plan and scenario in the CLI: the exported file under
       * its own name, the scenario as the repository holds it. */
      cli() {
        if (!this.plan || !this.scenario) return '';
        return `grand-finale simulate fixtures/scenarios/${this.scenario}.scenario.json --plan ${this.plan.id}.plan.json --json`;
      },
      async simulate() {
        this.note = '';
        try {
          const call = await load();
          const fixture = await fetchJson(`${siteBase}sim/${this.scenario}.json`);
          this.result = call({ op: 'simulate', plan: this.plan, scenario: fixture.scenario });
        } catch (e) {
          this.errors = String(e.message || e);
        }
      },
    }));
  });
})();
