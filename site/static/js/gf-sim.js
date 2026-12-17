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
    Alpine.data('gfSim', (data, total) => ({
      ready: true,
      total,
      step: 1,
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
        if (q || h) this.$nextTick(() => this.focus(false));
      },
      go(n) {
        if (n < 1 || n > total) return;
        this.step = n;
        const url = new URL(location.href);
        url.searchParams.set('step', String(n));
        url.hash = `s${n}`;
        history.replaceState(null, '', url);
        this.focus(true);
      },
      focus(smooth) {
        const el = document.getElementById(`s${this.step}`);
        if (!el) return;
        const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        el.scrollIntoView({ behavior: smooth && !reduce ? 'smooth' : 'auto', block: 'center' });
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
        } catch (e) {
          this.error = String(e.message || e);
        } finally {
          this.busy = false;
        }
      },
    }));

    // The landing's live demo (AlgoGlyph's hero card): one scenario per audience, run in the
    // engine on Run, its trace drawn as a tapestry of cells, one per event, coloured by outcome.
    Alpine.data('gfDemo', (demos) => ({
      demos,
      i: 0,
      busy: false,
      status: '',
      cells: [],
      base: base(),
      get demo() { return this.demos[this.i]; },
      pick(n) {
        this.i = n;
        this.cells = [];
        this.status = '';
      },
      async run() {
        const t = this.$root.dataset;
        this.busy = true;
        this.status = t.tLoading;
        try {
          const [call, fixture] = await Promise.all([load(), fetchJson(this.base + this.demo.data)]);
          const r = call({ op: 'simulate', plan: fixture.plan, scenario: fixture.scenario });
          const ok = r.trace.trace_digest === fixture.expect.trace_digest;
          this.cells = r.trace.events.map((e) => e.kind);
          this.status = t.tDone.replace('{n}', this.cells.length).replace('{state}', r.trace.status.state)
            .replace('{match}', ok ? t.tMatch : t.tMismatch);
          this.$root.dataset.demoDigest = r.trace.trace_digest;
          this.$nextTick(() => this.draw());
        } catch (e) {
          this.status = String(e.message || e);
        } finally {
          this.busy = false;
        }
      },
      draw() {
        const c = this.$refs.canvas;
        const w = (c.width = c.clientWidth * devicePixelRatio);
        const h = (c.height = c.clientHeight * devicePixelRatio);
        const css = getComputedStyle(document.documentElement);
        const tone = { accepted: '--color-success', rejected: '--color-danger', outcome: '--color-brand' };
        const g = c.getContext('2d');
        const cols = Math.max(8, Math.ceil(Math.sqrt(this.cells.length * (w / h))));
        const size = w / cols;
        this.cells.forEach((k, n) => {
          g.fillStyle = css.getPropertyValue(tone[k] || '--color-neutral-tertiary-medium').trim();
          g.fillRect((n % cols) * size + 1, Math.floor(n / cols) * size + 1, size - 2, size - 2);
        });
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
      branches,
      scenario: branches.length ? branches[0].scenario : '',
      result: null,
      async init() {
        // The editor loads the engine when it scrolls into view.
        const io = new IntersectionObserver(async (entries) => {
          if (!entries.some((e) => e.isIntersecting)) return;
          io.disconnect();
          const saved = this.read();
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
      async reset() {
        this.plan = await fetchJson(`${siteBase}sim/plan.json`);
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
      async simulate() {
        this.note = '';
        try {
          const call = await load();
          const fixture = await fetchJson(`${siteBase}sim/${this.scenario}.json`);
          if (fixture.plan.id !== this.plan.id) {
            this.note = `${this.scenario}: plan ${fixture.plan.id}`;
            return;
          }
          this.result = call({ op: 'simulate', plan: this.plan, scenario: fixture.scenario });
        } catch (e) {
          this.errors = String(e.message || e);
        }
      },
    }));
  });
})();
