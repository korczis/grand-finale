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

    // A simulation page: step through the static trace, and replay the fixture in the browser.
    // One simulation page: the step (kept in the URL), the player (play, pause, keys) and the
    // engine run. Every step change says which plan node it is on (`gf:step`), so the graph
    // marks it; `nodes` and `offsets` come from the trace computed when the site was built.
    Alpine.data('gfSim', (data, total, nodes = [], offsets = []) => ({
      ready: true,
      total,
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
      init() {
        const q = new URLSearchParams(location.search).get('step');
        const h = /^#s(\d+)$/.exec(location.hash);
        const n = Number(q || (h && h[1]) || 1);
        this.step = Math.min(Math.max(1, n || 1), total);
        // Both ways: a node chosen in the graph moves to the next step on it.
        window.addEventListener('gf:node', (ev) => this.seek(ev.detail.node));
        this.$nextTick(() => {
          this.mark();
          if (q || h) this.focus(false);
        });
      },
      /** Tell the graph which node the current step is on. */
      mark() {
        window.dispatchEvent(new CustomEvent('gf:step', { detail: { n: this.step, node: nodes[this.step - 1] || '' } }));
      },
      go(n) {
        if (n < 1 || n > total) return;
        this.step = n;
        const url = new URL(location.href);
        url.searchParams.set('step', String(n));
        url.hash = `s${n}`;
        history.replaceState(null, '', url);
        this.mark();
        this.focus(true);
      },
      /** The next step on `node` after the current one (wrapping to the start); a node the
       * trace never reached moves nothing. */
      seek(node) {
        const after = nodes.findIndex((x, i) => i >= this.step && x === node);
        const i = after >= 0 ? after : nodes.indexOf(node);
        if (i < 0) return;
        this.pause();
        this.go(i + 1);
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
        if (this.step >= total) this.go(1);
        this.focus(true, true);
        this.tick();
      },
      tick() {
        clearInterval(this.timer);
        this.timer = setInterval(() => (this.step >= total ? this.pause() : this.go(this.step + 1)), 1600 / this.speed);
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
        this.busy = true;
        this.error = '';
        this.digest = '';
        try {
          const [call, fixture] = await Promise.all([load(), fetchJson(data)]);
          const r = call({ op: 'simulate', plan: fixture.plan, scenario: fixture.scenario });
          this.digest = r.trace.trace_digest;
          this.events = r.trace.events.length;
          this.match = this.digest === fixture.expect.trace_digest && r.trace.status.state === fixture.expect.state;
          document.body.dataset.simDigest = this.digest;
          document.body.dataset.simMatch = String(this.match);
          window.dispatchEvent(new CustomEvent('gf:trace', { detail: r.trace }));
        } catch (e) {
          this.error = String(e.message || e);
        } finally {
          this.busy = false;
        }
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
      // What the validator refuses and what it only warns about, each with the step and field it
      // is about; the site's words for fields and codes; why the graph does not show the plan
      // (`plan`: the engine cannot read it, `load`: a part of the editor did not load).
      issues: [],
      warnings: [],
      words: {},
      trouble: '',
      // The edit after which the engine could no longer read the plan: its report names no field.
      cause: null,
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
        window.addEventListener('gf:edit', (ev) => this.goTo(ev.detail.node));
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
      /** The site's word for a field or a code; an imported plan may hold a field it has none for. */
      word(key, fallback) {
        return this.words[key] || fallback;
      },
      /** A field's label: its meaning may depend on the kind of step it belongs to. */
      label(n, f) {
        return this.word(`field_${n.spec.type}_${f}`, this.word(`field_${f}`, f));
      },
      /** A validator finding in the reader's words, with the value and the range it names, and the
       * step and field its path leads to: `nodes[<n>].spec.<field>`, `nodes.<id>` or `edges[<n>]`. */
      explain(e) {
        const at = /^(nodes|edges)\[(\d+)\](?:\.spec\.([\w.]+))?/.exec(e.path);
        const item = at ? this.plan[at[1]][Number(at[2])] : {};
        const cause = (e.code === 'schema' && this.cause) || {};
        const id = cause.node || (at ? item.from || item.id : e.path.replace(/^nodes\./, ''));
        const n = this.plan.nodes.find((x) => x.id === id);
        const key = cause.field || (at && at[3]);
        const field = n && this.fields(n).includes(key) ? key : '';
        const [, value = ''] = /'([^']*)'/.exec(e.message) || [];
        const range = (/(\w+)\.\.=(\w+)/.exec(e.message) || []).slice(1).join('–');
        const text = this.word(`issue_${e.code}`, e.message).replace('{value}', () => value).replace('{range}', range);
        const where = n ? `${this.word(`nodename_${n.spec.type}`, n.spec.type)} (${n.id})${field ? `, ${this.label(n, field)}` : ''}` : '';
        return { ...e, text, where, node: n ? n.id : '', field };
      },
      /** The id of the message that explains what is wrong with a field, or nothing. */
      wrong(node, field) {
        const k = this.issues.findIndex((e) => e.node === node && e.field === field);
        return k < 0 ? null : `editor-issues-${k}`;
      },
      /** Move to a node's field: the named one, else its first. */
      goTo(node, field = '') {
        const box = this.$root.querySelector(`[data-node-fields="${CSS.escape(node)}"]`);
        const input = box && (box.querySelector(`[data-field$=".${field}"]`) || box.querySelector('input, select'));
        if (input) input.focus();
      },
      /** The graph marks the node whose field the reader is in. */
      here(node) {
        window.dispatchEvent(new CustomEvent('gf:step', { detail: { node } }));
      },
      /** A result belongs to the plan and the scenario it was computed from: when either changes,
       * it goes, and so does the path it marked in the graph. */
      forget() {
        this.result = null;
        window.dispatchEvent(new CustomEvent('gf:trace', { detail: null }));
      },
      async check(cause = null) {
        this.fit();
        this.forget();
        this.cause = cause;
        let call;
        try {
          call = await load();
        } catch (e) {
          // Nothing was checked, so nothing is said about the plan.
          Object.assign(this, { report: null, issues: [], warnings: [], auth: '', trouble: 'load', errors: String(e.message || e) });
          return;
        }
        // Without the site's words the plan is still checked, in the engine's own.
        if (!this.words.issue_bad_span) this.words = await fetchJson(`${siteBase}gen/words.${document.documentElement.lang}.json`).catch(() => ({}));
        this.report = call({ op: 'validate', plan: this.plan });
        this.issues = this.report.errors.map((e) => this.explain(e));
        this.warnings = this.report.warnings.map((e) => this.explain(e));
        this.errors = this.issues.map((e) => `${e.where ? `${e.where}: ` : ''}${e.text} (${e.code})`).join(' ');
        const a = this.report.authorization;
        this.auth = a.reason ? `${a.state}: ${a.reason}` : a.state;
        this.trouble = this.report.digest ? '' : 'plan';
        if (this.trouble) return;
        try {
          window.dispatchEvent(new CustomEvent('gf:graph', { detail: call({ op: 'project', plan: this.plan, words: this.words }) }));
        } catch (e) {
          this.trouble = 'load';
        }
      },
      async edit(i, f, value) {
        const n = this.plan.nodes[i];
        if (Array.isArray(n.spec[f])) n.spec[f] = value.split(',').map((x) => x.trim()).filter(Boolean);
        else n.spec[f] = typeof n.spec[f] === 'number' ? Number(value) : value;
        await this.check(this.report && this.report.digest ? { node: n.id, field: f } : this.cause);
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
        // A file the engine cannot read as a plan is refused, and the plan in the editor stays.
        try {
          const call = await load();
          const text = await file.text();
          const { digest, errors: [e] } = call({ op: 'validate', plan: text });
          if (!digest) throw new Error(`${this.word(`issue_${e.code}`, '')} (${e.code}: ${e.message})`);
          this.plan = JSON.parse(text);
        } catch (e) {
          this.errors = String(e.message || e);
          return;
        }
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
          const { trace } = this.result;
          window.dispatchEvent(new CustomEvent('gf:trace', { detail: trace }));
          // The step the plan ended on comes into view, so the drawing shows the outcome too; an
          // unsigned plan takes no step at all.
          for (const end of trace.cycles.flatMap((c) => c.path).slice(-1)) this.here(end.node);
        } catch (e) {
          this.errors = String(e.message || e);
        }
      },
    }));
  });
})();
