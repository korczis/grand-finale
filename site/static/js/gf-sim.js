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
      go(n) {
        if (n < 1 || n > this.total) return;
        this.step = n;
        const url = new URL(location.href);
        this.address(url, n);
        history.replaceState(null, '', url);
        this.mark();
        this.focus(true);
      },
      /** The next step on `node` after the current one (wrapping to the start); a node the
       * trace never reached moves nothing. */
      seek(node) {
        const after = this.nodes.findIndex((x, i) => i >= this.step && x === node);
        const i = after >= 0 ? after : this.nodes.indexOf(node);
        if (i < 0) return false;
        this.pause();
        this.go(i + 1);
        return true;
      },
      /** Keep the player in view: stepping moves the page only when the player is off screen;
       * playing (`start`) brings it to the top. */
      focus(smooth, start = false) {
        const el = this.$refs.player || document.getElementById(`s${this.step}`);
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
       * graph (its arrows pan) or over a control that the space bar already presses. */
      key(ev) {
        const t = ev.target;
        if (ev.altKey || ev.ctrlKey || ev.metaKey || t.isContentEditable) return;
        if (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.closest('[data-graph]')) return;
        if (ev.key === 'ArrowLeft' || ev.key === 'ArrowRight') {
          ev.preventDefault();
          this.go(this.step + (ev.key === 'ArrowRight' ? 1 : -1));
        } else if (ev.key === ' ' && !/^(BUTTON|A|SUMMARY)$/.test(t.tagName)) {
          ev.preventDefault();
          this.play();
        }
      },
      async run() {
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

    // One simulation page: its own trace, its steps static in the markup. The graph shows the path
    // this run took from the start (`path`), so two simulations of one plan never look the same.
    Alpine.data('gfSim', (data, total, nodes, offsets, edges, path) => ({
      ...player(data, total, nodes, offsets),
      edges,
      init() {
        const q = new URLSearchParams(location.search).get('step');
        const h = /^#s(\d+)$/.exec(location.hash);
        const n = Number(q || (h && h[1]) || 1);
        this.step = Math.min(Math.max(1, n || 1), total);
        // Both ways: a node chosen in the graph moves to the next step on it.
        window.addEventListener('gf:node', (ev) => this.seek(ev.detail.node));
        this.$nextTick(() => {
          window.dispatchEvent(new CustomEvent('gf:trace', { detail: path }));
          this.mark();
          if (q || h) this.focus(false);
        });
      },
    }));

    // How it works (one plan, many situations) and a lesson's practice. A situation brings its own steps (a
    // grand-finale.case/v1 file derived from the engine's trace); the chosen one and the step are
    // kept in the URL (?case=<scenario>&step=N), and back and forward move between situations.
    Alpine.data('gfCases', (cases, first) => ({
      ...player('', 0),
      ready: false,
      cases,
      id: first,
      chosen: null,
      failed: '',
      missed: null,
      init() {
        window.addEventListener('gf:node', (ev) => this.node(ev.detail.node));
        // Back and forward; a plain in-page anchor fires it too and leaves the situation alone.
        window.addEventListener('popstate', () => {
          if ((new URLSearchParams(location.search).get('case') || first) !== this.id) this.restore(true);
        });
        const q = new URLSearchParams(location.search);
        this.restore(q.has('case') || q.has('step'));
      },
      /** The situation and step the address names; an unknown one is the first. */
      restore(show) {
        const q = new URLSearchParams(location.search);
        const id = q.get('case');
        const at = cases.some((c) => c.id === id) ? id : first;
        return this.open(at, Number(q.get('step')) || this.start(at), show);
      },
      /** The step a situation opens on: the moment the page is about, else the first. */
      start(id) {
        return cases.find((c) => c.id === id).start || 1;
      },
      address(url, n) {
        url.searchParams.set('case', this.id);
        url.searchParams.set('step', String(n));
      },
      /** A reader chose a situation, or a moment in it: it opens there and gets its own entry in
       * the browser's history. */
      async choose(id, n = this.start(id)) {
        const playing = this.playing;
        this.pause();
        const url = new URL(location.href);
        url.searchParams.set('case', id);
        url.searchParams.set('step', String(n));
        url.hash = '';
        history.pushState(null, '', url);
        await this.open(id, n, true);
        if (playing && this.ready) this.play();
      },
      async open(id, n, show) {
        this.id = id;
        this.failed = '';
        this.missed = null;
        // The path drawn for the situation before no longer holds, nor does its proof.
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
          this.step = Math.min(Math.max(1, n), this.total);
          this.ready = true;
          // The path this situation took, from the same trace the steps come from.
          window.dispatchEvent(new CustomEvent('gf:trace', { detail: c.path }));
          this.mark();
          if (show) this.$nextTick(() => this.focus(false, true));
        } catch (e) {
          if (this.id !== id) return;
          this.ready = false;
          this.failed = String(e.message || e);
        }
      },
      /** The step shown now; an empty one until the situation is loaded. */
      get now() {
        return this.chosen ? this.chosen.steps[this.step - 1] : {};
      },
      /** The graph projection of the chosen situation's plan: a page whose situations run on
       * several plans shows this one. */
      get graph() {
        return this.cases.find((c) => c.id === this.id).graph;
      },
      /** A node was chosen in the graph: go to its step, or say which situations reach it. */
      node(id) {
        this.missed = null;
        if (!this.ready || this.seek(id)) return;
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
