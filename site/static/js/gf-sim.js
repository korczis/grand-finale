// The simulation pages' Alpine components. The engine is the Rust core compiled to WASM
// (crates/gf-wasm, called through gf-wasm.js); it is fetched only when a reader runs a simulation
// or opens the editor (load on use).
(() => {
  // data-base is relative (scripts/relativize.mjs); resolved against the page, it is an absolute
  // address that fetch, import() and a Worker read alike, whatever the host (I0490).
  const base = () => new URL(document.body.dataset.base || './', document.baseURI).href;
  let engine = null;

  async function load() {
    if (engine) return engine;
    engine = (async () => {
      const res = await fetch(`${base()}wasm/gf_wasm.wasm`);
      if (!res.ok) throw new Error(`gf_wasm.wasm: HTTP ${res.status}`);
      const [{ engineFrom }, bytes] = await Promise.all([import(`${base()}js/gf-wasm.js`), res.arrayBuffer()]);
      return engineFrom(bytes);
    })();
    // A failed load is forgotten, so the next run fetches the engine again.
    engine.catch(() => { engine = null; });
    return engine;
  }
  window.gfEngine = load;

  /** The run a player plays, whatever base its data was asked from: `sim/<scenario>.json`. */
  const runOf = (data) => data.slice(data.lastIndexOf('sim/'));
  const fetchJson = async (url) => {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
    return r.json();
  };

  document.addEventListener('alpine:init', () => {
    const Alpine = window.Alpine;

    // The player both pages share: the step (kept in the URL), play, pause, keys and the engine
    // run. Every step change says which node it is on and which edge led there (`gf:step`), so the
    // graph marks them; `nodes`, `edges` and `offsets` come from the trace computed when the site
    // was built. The graph is the run's own flowchart (`own`), so a step also says what has
    // happened so far; only the page about the plan draws the whole plan instead.
    const player = (data, total, nodes = [], offsets = []) => ({
      ready: true,
      own: true,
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
      /** Tell the graph which node the current step is on and which edge led to it; `show` when the
       * reader asked for this step, so the page brings it on the screen. */
      mark(show = false) {
        const i = this.step - 1;
        const past = this.own ? { nodes: this.nodes.slice(0, i + 1), edges: this.edges.slice(0, i + 1) } : null;
        window.dispatchEvent(new CustomEvent('gf:step', { detail: { run: runOf(this.data), n: this.step, node: this.nodes[i] || '', edge: this.edges[i] || '', past, show } }));
      },
      /** The step's place in the URL. */
      address(url, n) {
        url.searchParams.set('step', String(n));
        url.hash = `s${n}`;
      },
      /** What other components ask of the player: a step from the graph's full screen (`gf:go`).
       * They ask by an event, because a component nested in this one that called `go` itself would
       * run it against its own `mark` and `now`. One that names its run asks only that run's player:
       * step 3 of another run is another moment. */
      hear() {
        window.addEventListener('gf:go', ({ detail: { run, n, by } }) => {
          if (run && run !== runOf(this.data)) return;
          this.go(n ?? this.step + by);
        });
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
        this.mark(true);
        this.focus(true);
        this.$nextTick(() => this.follow());
      },
      /** Beside a graph, bring the current moment of the timeline into view: first inside its own
       * box, then by bringing the player under the site's header (its controls stand at its top,
       * so they come along), and only for a run whose drawing is taller than the screen by moving
       * the page what is still missing. Small steps, so they are made at once. */
      follow() {
        const line = document.querySelector('[data-timeline=play] [aria-current=step]');
        const box = line?.closest('[data-timeline-box]');
        // A view that hides the player (the record, the timeline) has nothing here to follow.
        if (!box || innerWidth < 1024 || !box.getClientRects().length) return;
        const pad = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) || 0;
        const shown = () => { const l = line.getBoundingClientRect(); return l.top >= pad && l.bottom <= innerHeight; };
        const inside = () => {
          const b = box.getBoundingClientRect();
          const [top, bottom] = [Math.max(b.top, pad) + 8, Math.min(b.bottom, innerHeight) - 8];
          if (bottom <= top) return;
          const m = line.closest('[data-when]').getBoundingClientRect();
          const r = m.height > bottom - top ? line.getBoundingClientRect() : m;
          const by = r.top < top ? r.top - top : Math.max(0, r.bottom - bottom);
          if (by) box.scrollBy({ top: by, behavior: 'instant' });
        };
        inside();
        if (shown()) return;
        const player = document.querySelector('#player');
        if (Math.abs(player.getBoundingClientRect().top - pad) > 1) {
          player.scrollIntoView({ block: 'start', behavior: 'instant' });
          inside();
          if (shown()) return;
        }
        const l = line.getBoundingClientRect();
        window.scrollBy({ top: l.top < pad ? l.top - pad - 8 : l.bottom - innerHeight + 8, behavior: 'instant' });
      },
      /** The next step on `node` after the current one (wrapping to the start); a node the
       * trace never reached moves nothing. A reader who walks `back` never goes forward: the run
       * stays where it is when it already stands on the node or was never on it before. */
      seek(node, back = false) {
        if (!node) return false;
        if (back && this.nodes.includes(node)) {
          const before = this.nodes.slice(0, this.step).lastIndexOf(node);
          this.pause();
          if (before >= 0) this.go(before + 1);
          return true;
        }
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
        return ['#player', '[data-timeline] [aria-current=step]', `#s${this.step}`]
          .flatMap((x) => [...document.querySelectorAll(x)])
          .find((x) => x.getClientRects().length > 0) ?? null;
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
       * that scrolls by these keys, or while the player is out of sight; never a key another
       * control already took (the timeline's arrows choose a step themselves). */
      key(ev) {
        const t = ev.target;
        if (ev.defaultPrevented || !this.ready || ev.altKey || ev.ctrlKey || ev.metaKey || ev.shiftKey || t.isContentEditable) return;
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
          // The engine names the plan's nodes: its path belongs on the drawing of the whole plan.
          if (!this.own) window.dispatchEvent(new CustomEvent('gf:trace', { detail: r.trace }));
        } catch (e) {
          if (run === this.runs) this.error = String(e.message || e);
        } finally {
          if (run === this.runs) this.busy = false;
        }
      },
    });

    // One simulation page: its own trace, its steps static in the markup and its own flowchart.
    Alpine.data('gfSim', (data, total, nodes, offsets, edges) => ({
      ...player(data, total, nodes, offsets),
      edges,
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
        window.addEventListener('gf:node', (ev) => this.seek(ev.detail.node, ev.detail.back));
        this.$nextTick(() => {
          this.mark(Boolean(asked()));
          // A link to a step opens on the player, wherever the browser put the anchor.
          if (asked()) this.focus(false, true);
          // A link that asks to play (the home page's prepared run, I0432) starts the run once: the
          // request leaves the address, so a reload never starts a run the reader has paused.
          const url = new URL(location.href);
          const play = url.searchParams.get('play');
          if (play === null) return;
          url.searchParams.delete('play');
          history.replaceState(history.state, '', url);
          if (play === '1') this.play();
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

    // How it works (one plan, many situations) and a lesson's practice. A situation brings its own
    // steps and its own flowchart (a grand-finale.case/v1 file derived from the engine's trace);
    // `whole` shows them on the graph of the whole plan instead. The chosen one and the step are
    // kept in the URL (?case=<scenario>&step=N), and back and forward move between situations.
    Alpine.data('gfCases', (cases, first, whole = false) => ({
      ...player('', 0),
      own: !whole,
      ready: false,
      cases,
      id: first,
      chosen: null,
      failed: '',
      init() {
        this.hear();
        window.addEventListener('gf:node', (ev) => this.node(ev.detail.node, ev.detail.back));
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
        const at = known && id ? id : first;
        await this.open(at, q.get('step') ?? String(this.start(at)), show);
        if (known || !this.ready) return;
        this.adjusted = true;
        this.write();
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
        await this.open(id, String(n), true);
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
          this.nodes = whole ? c.plan.nodes : c.steps.map((s) => s.node);
          this.edges = whole ? c.plan.edges : c.steps.map((s) => s.edge);
          this.offsets = c.steps.map((s) => s.offset);
          this.labels = c.steps.map((s) => s.label);
          this.loading = false;
          this.ready = true;
          this.ask(step);
          // The path this situation took through the plan, from the same trace as the steps.
          if (whole) window.dispatchEvent(new CustomEvent('gf:trace', { detail: c.plan.path }));
          this.mark(show);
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
        if (!this.chosen) return {};
        const s = this.chosen.steps[this.step - 1];
        return whole ? { ...s, node_name: this.chosen.plan.names[this.step - 1] } : s;
      },
      /** The flowchart of the chosen situation: the page shows this one of its drawings. */
      get graph() {
        return this.cases.find((c) => c.id === this.id).graph;
      },
      /** A node was chosen in the graph: go to its step, or say which situations reach it. */
      node(id, back) {
        this.missed = null;
        if (!id || !this.ready || this.seek(id, back)) return;
        this.missed = this.cases.filter((c) => c.nodes.includes(id));
      },
    }));

    // The plan editor: edit, validate, re-sign with the public test key, save, reload, export,
    // import and simulate, all through the same engine.
    const KEY = 'grand-finale.editor.plan/v1';
    const SKIP = new Set(['type', 'purpose', 'first']);
    // Fields that name another step; each is called after the kind of step it names.
    const REFS = new Set(['challenge', 'attestation']);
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
      // The file the engine could not read, as a finding of its own: the plan in the editor stays.
      unread: [],
      words: {},
      trouble: '',
      // The plans before and after the one shown, as text: undoing a change brings back the very
      // revision it changed, with its digest and its signature.
      past: [],
      future: [],
      // The engine's last projection: it knows which outcomes each step has.
      drawing: null,
      // The plan in plain sentences, written by the same engine; null while it cannot read the
      // plan. `heard` holds the sentences before the last edit, so the changed ones are marked.
      said: null,
      heard: null,
      // The edit after which the engine could no longer read the plan: its report names no field.
      cause: null,
      // The last connection made and the refusals it brought, so it is marked where it was drawn.
      made: null,
      all: branches,
      branches: [],
      scenario: '',
      result: null,
      // A template is a fixture scenario named in the URL (`?template=<scenario>`): its plan
      // opens in the editor and its own scenario is the one offered first.
      template: null,
      // The editor's first plan and its checks, begun once the editor is seen: a file the reader
      // chooses meanwhile waits for them, or their check would clear what is said about the file.
      loaded: null,
      // The file whose plan is not in the editor yet; its promise says whether it was taken. A Save
      // pressed meanwhile waits for it; from then on Save keeps what the editor shows.
      importing: null,
      // The same file to the end of its checks, which the next file waits for.
      reading: null,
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
        window.addEventListener('gf:wire', ({ detail: { node, outcome, to } }) => this.connect(node, outcome, to));
        const t = new URLSearchParams(location.search).get('template');
        this.template = this.all.find((b) => b.scenario === t) || null;
        // The editor loads the engine when it scrolls into view; a template asked for in the URL
        // wins over a plan saved in this browser, which stays saved until the reader loads it.
        const io = new IntersectionObserver((entries) => {
          if (!entries.some((e) => e.isIntersecting)) return;
          io.disconnect();
          this.loaded = (async () => {
            const saved = this.template ? null : this.read();
            if (saved) this.plan = saved;
            else await this.reset();
            await this.check();
          })();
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
        return Object.keys(n.spec).filter((k) => !SKIP.has(k) && (['string', 'number'].includes(typeof v(k)) || listOfText(k)))
          // The step's own values come first, the steps it relies on after them.
          .sort((a, b) => REFS.has(a) - REFS.has(b));
      },
      /** The steps a field may name, and the one it does name when that is gone; null for a field
       * that names no step. */
      named(n, f) {
        if (!REFS.has(f)) return null;
        const ids = this.plan.nodes.filter((x) => x.spec.type === f).map((x) => x.id);
        return [...new Set([n.spec[f], ...ids])].map((id) => ({ id, gone: !ids.includes(id) }));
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
        if (f.startsWith('on:')) return this.word(`wire_${f.slice(3)}`, f.slice(3));
        return this.word(`field_${n.spec.type}_${f}`, this.word(`field_${f}`, f));
      },
      /** A validator finding in the reader's words, with the value and the range it names, and the
       * step and field its path leads to: `nodes[<n>].spec.<field>`, `nodes.<id>` or `edges[<n>]`. */
      explain(e, grave) {
        const at = /^(nodes|edges)\[(\d+)\](?:\.spec\.([\w.]+))?/.exec(e.path);
        const item = at ? this.plan[at[1]][Number(at[2])] : {};
        const cause = (e.code === 'schema' && this.cause) || {};
        const id = cause.node || (at ? item.from || item.id : e.path.replace(/^nodes\./, ''));
        const n = this.plan.nodes.find((x) => x.id === id);
        const [, value = ''] = /'([^']*)'/.exec(e.message) || [];
        const on = item.on || (e.code === 'unhandled_outcome' && value);
        const key = cause.field || (on ? `on:${on}` : at && at[3]);
        const field = n && (on || this.fields(n).includes(key)) ? key : '';
        const range = (/(\w+)\.\.=(\w+)/.exec(e.message) || []).slice(1).join('–');
        const say = (t) => t.replace('{value}', () => value).replace('{range}', range);
        const text = say(this.word(`issue_${e.code}`, e.message));
        const harm = say(this.word(`harm_${e.code}`, grave ? this.word('harm_error', '') : ''));
        const fix = say(this.word(`fix_${e.code}`, ''));
        const where = n ? `${this.word(`nodename_${n.spec.type}`, n.spec.type)} (${n.id})${field ? `, ${this.label(n, field)}` : ''}` : '';
        return { ...e, text, harm, fix, where, node: n ? n.id : '', field };
      },
      /** The id of the message that explains what is wrong with a field, or nothing. */
      wrong(node, field) {
        const k = this.issues.findIndex((e) => e.node === node && e.field === field);
        return k < 0 ? null : `editor-issues-${k}`;
      },
      /** Move to a node's field: the named one, else its first. */
      goTo(node, field = '') {
        const box = this.$root.querySelector(`[data-node-fields="${CSS.escape(node)}"]`);
        const input = box && (box.querySelector(`[data-field="${CSS.escape(`${node}.${field}`)}"]`) || box.querySelector('input, select'));
        if (!input) return;
        // A connection's choice sits in a closed section.
        for (const d of box.querySelectorAll('details')) d.open = d.open || d.contains(input);
        input.focus();
      },
      /** What the plan will do, in sentences. A plan the engine cannot read has none, and neither
       * has a page whose words did not load: a gap in a sentence would be worse than no sentence. */
      say(call) {
        if (this.said) this.heard = new Set(this.said.sections.flatMap((s) => s.lines.map((l) => l.text)));
        this.said = this.report.digest && this.words.say_h ? call({ op: 'describe', plan: this.plan, words: this.words }) : null;
      },
      /** Mark the route a sentence speaks of in the graph, until the next edit or run. */
      show(path) {
        window.dispatchEvent(new CustomEvent('gf:trace', { detail: { cycles: [{ path }] } }));
        this.$root.querySelector('[data-editor="graph"]').scrollIntoView({ block: 'start' });
      },
      changed(text) {
        return this.heard !== null && !this.heard.has(text);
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
        this.unread = [];
        let call;
        try {
          call = await load();
        } catch (e) {
          // Nothing was checked, so nothing is said about the plan.
          Object.assign(this, { report: null, issues: [], warnings: [], auth: '', said: null, trouble: 'load', errors: String(e.message || e) });
          return;
        }
        // Without the site's words the plan is still checked, in the engine's own.
        if (!this.words.issue_bad_span) this.words = await fetchJson(`${siteBase}gen/words.${document.documentElement.lang}.json`).catch(() => ({}));
        this.report = call({ op: 'validate', plan: this.plan });
        const before = this.issues.map(this.same);
        this.issues = this.report.errors.map((e) => this.explain(e, true));
        if (this.made && !this.made.brought) this.made.brought = this.issues.map(this.same).filter((k) => !before.includes(k));
        this.warnings = this.report.warnings.map((e) => this.explain(e, false));
        this.errors = this.issues.map((e) => `${e.where ? `${e.where}: ` : ''}${e.text} (${e.code})`).join(' ');
        const a = this.report.authorization;
        this.auth = a.reason ? `${a.state}: ${a.reason}` : a.state;
        this.trouble = this.report.digest ? '' : 'plan';
        this.say(call);
        // The same findings in the drawing, at the step and the outcome they are about.
        const at = (kind) => (e) => ({ kind, node: e.node, outcome: e.field.startsWith('on:') ? e.field.slice(3) : '', text: e.text });
        window.dispatchEvent(new CustomEvent('gf:found', {
          detail: [...this.warnings.map(at('warn')), ...this.issues.map(at('bad')), ...this.refused()].filter((f) => f.node),
        }));
        if (this.trouble) return;
        try {
          const drawing = call({ op: 'project', plan: this.plan, words: this.words });
          // Two steps that read the same, such as a step and its copy, are told apart by their ids.
          const read = (n) => `${n.kind}: ${n.sub}`;
          const all = drawing.nodes.map(read);
          drawing.nodes.filter((n, i) => all.indexOf(all[i]) !== all.lastIndexOf(all[i])).forEach((n) => { n.sub += ` (${n.id})`; });
          // What a connection drawn in the graph may start from and lead to, by the editor's rule.
          for (const n of drawing.nodes) {
            n.next = this.followers(n).map((x) => x.id);
            n.says = Object.fromEntries(n.outcomes.map((o) => [o, this.label(n, `on:${o}`)]));
          }
          this.drawing = drawing;
          window.dispatchEvent(new CustomEvent('gf:graph', { detail: this.drawing }));
        } catch (e) {
          this.trouble = 'load';
        }
      },
      /** A finding's identity across two checks; its path counts places that a change shifts. */
      same(e) {
        return `${e.code} ${e.node} ${e.field}`;
      },
      /** The refusals the last connection brought, said at that connection as long as the plan has
       * both; one that already stands there is not said twice. */
      refused() {
        const { from, on, to, brought } = this.made || { brought: [] };
        if (!(this.plan.edges || []).some((e) => e.from === from && e.on === on && e.to === to)) return [];
        return this.issues.filter((e) => brought.includes(this.same(e)) && !(e.node === from && e.field === `on:${on}`))
          .map((e) => ({ kind: 'bad', node: from, outcome: on, text: `${this.word('wire_refused', on)} ${e.text}` }));
      },
      /** Keep the plan as it is, before a change to it. */
      remember() {
        this.past.push(JSON.stringify(this.plan));
        this.future = [];
      },
      /** One change back or forward: `from` gives the plan, `to` takes the one shown. */
      async travel(from, to) {
        to.push(JSON.stringify(this.plan));
        this.plan = JSON.parse(from.pop());
        // A button with nothing left to do loses the focus; the one that takes it back has it then.
        const back = this.$root.querySelector(`[data-editor=${from === this.past ? 'redo' : 'undo'}]`);
        if (!from.length) this.$nextTick(() => back.focus());
        await this.check();
      },
      /** The outcomes of a step, each with the step that follows: those its kind has, then those
       * only a leftover connection names. */
      wires(n) {
        const drawn = this.drawing && this.drawing.nodes.find((x) => x.id === n.id);
        const has = drawn ? drawn.outcomes : [];
        const own = (this.plan.edges || []).filter((e) => e.from === n.id);
        return [...new Set([...has, ...own.map((e) => e.on)])].map((on) => ({
          on, known: has.includes(on), to: (own.find((e) => e.on === on) || { to: '' }).to,
        }));
      },
      /** The steps a connection may lead to: any other one, except the schedule that opens a cycle. */
      followers(n) {
        return this.plan.nodes.filter((x) => x.id !== n.id && x.spec.type !== 'schedule');
      },
      /** Lead an outcome to another step, or nowhere; the validator judges the plan that results. */
      async connect(from, on, to) {
        const at = this.plan.edges.findIndex((e) => e.from === from && e.on === on);
        // Drawn where it already leads: nothing changes, the signature stays.
        if (at >= 0 && this.plan.edges[at].to === to) return;
        this.remember();
        this.made = { from, on, to };
        if (at >= 0) this.plan.edges.splice(at, 1);
        if (to) this.plan.edges.splice(at >= 0 ? at : this.plan.edges.length, 0, { from, to, on });
        await this.check();
      },
      /** A new step is a copy of one the plan has, with the same settings and the same steps after
       * it. Nothing leads to it yet; the validator says so and the reader connects it. */
      async copyStep(i) {
        this.remember();
        const { nodes, edges } = this.plan;
        const from = nodes[i].id;
        const stem = from.replace(/-\d+$/, '').slice(0, 60);
        let k = 2;
        while (nodes.some((n) => n.id === `${stem}-${k}`)) k += 1;
        const id = `${stem}-${k}`;
        nodes.splice(i + 1, 0, { ...JSON.parse(JSON.stringify(nodes[i])), id });
        edges.push(...edges.filter((e) => e.from === from).map((e) => ({ ...e, from: id })));
        // The focus moves now: the reader may be in another field by the time the engine answers.
        this.$nextTick(() => this.goTo(id));
        await this.check();
      },
      /** Take a step away with every connection from it and to it; what the plan then lacks, the
       * validator says. The way back is at hand: the focus goes to undo. */
      async removeStep(i) {
        // The button asked goes with the step, and nothing can be looked up from it afterwards.
        const undo = this.$root.querySelector('[data-editor=undo]');
        this.remember();
        const [{ id }] = this.plan.nodes.splice(i, 1);
        this.plan.edges = this.plan.edges.filter((e) => e.from !== id && e.to !== id);
        this.$nextTick(() => undo.focus());
        await this.check();
      },
      async edit(i, f, value) {
        this.remember();
        const n = this.plan.nodes[i];
        if (Array.isArray(n.spec[f])) n.spec[f] = value.split(',').map((x) => x.trim()).filter(Boolean);
        else n.spec[f] = typeof n.spec[f] === 'number' ? Number(value) : value;
        await this.check(this.report && this.report.digest ? { node: n.id, field: f } : this.cause);
      },
      async save() {
        if (this.importing && !(await this.importing)) return;
        localStorage.setItem(KEY, JSON.stringify(this.plan));
        this.note = new Date().toISOString();
      },
      async loadSaved() {
        const saved = this.read();
        if (saved) {
          this.remember();
          this.plan = saved;
          await this.check();
        }
      },
      /** Back to the template the page was opened with, or to the reference plan. */
      async reset() {
        if (this.plan) this.remember();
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
        this.remember();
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
        // Otherwise the same file, repaired as told, could not be chosen again.
        ev.target.value = '';
        // Files are read in the order they were chosen: the last one stays, however long each takes.
        const taking = Promise.allSettled([this.reading]).then(() => this.take(file));
        this.importing = taking;
        this.reading = taking.then((taken) => taken && this.check());
        const { reading } = this;
        await taking;
        if (this.importing === taking) this.importing = null;
        await reading;
      },
      /** Put the plan of a file into the editor; false when the file is refused, and the editor says why. */
      async take(file) {
        await Promise.allSettled([this.loaded]);
        this.unread = [];
        // A file the engine cannot read as a plan is refused, and the plan in the editor stays.
        try {
          const call = await load();
          const text = await file.text();
          const { digest, errors: [e] } = call({ op: 'validate', plan: text });
          if (!digest) {
            const [, line = ''] = /^line (\d+)$/.exec(e.path) || [];
            // In a file a value of the wrong kind is only one of the ways not to be a plan.
            const key = e.code === 'schema' ? 'schema_file' : e.code;
            const said = this.word(`issue_${key}`, e.message);
            // The part the engine refused, as the file names it; a step also in the reader's words.
            const [, i] = /^nodes\[(\d+)\]$/.exec(e.path) || [];
            const step = (i && JSON.parse(text).nodes[i]) || {};
            const kind = this.word(`nodename_${step.spec && step.spec.type}`, '');
            const part = line ? '' : [e.path, kind && `${kind}${step.id ? ` (${step.id})` : ''}`].filter(Boolean).join(' – ');
            this.unread = [{ ...e, text: said, where: [file.name, part].filter(Boolean).join(', '), line, fix: this.word(`fix_${key}`, ''), node: '', field: '' }];
            this.errors = `${file.name}: ${said} (${e.code})`;
            return false;
          }
          this.remember();
          this.plan = JSON.parse(text);
          return true;
        } catch (e) {
          this.errors = String(e.message || e);
          return false;
        }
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

    // A rule's two examples, run again here (I0173): the reader picks the accepted or the refused
    // one, switches its events off or on, and the engine says what this rule decided. The plan,
    // the scenario and the build's trace digest load with the engine, on the first run.
    Alpine.data('gfRuleRun', (url, count, ends) => ({
      ends, // the site's words for every way a run can end, by the engine's own name
      pick: 0,
      off: Array.from({ length: count }, () => []),
      busy: false,
      error: '',
      result: null,
      toggle(example, n, on) {
        const off = this.off[example].filter((x) => x !== n);
        this.off[example] = on ? off : [...off, n];
        this.result = null; // it was the answer to the events as they were
      },
      async run() {
        const { pick } = this;
        const off = this.off[pick];
        // toggle() writes a new list, so the same list means the same events.
        const asked = () => this.pick === pick && this.off[pick] === off;
        this.busy = true;
        this.error = '';
        try {
          const [call, data] = await Promise.all([load(), fetchJson(url)]);
          if (!asked()) return;
          const ex = data.examples[pick];
          const simulate = (events) => call({ op: 'simulate', plan: ex.plan, scenario: { ...ex.scenario, events } });
          const all = ex.scenario.events;
          const r = simulate(all.filter((_, i) => !off.includes(i)));
          const own = (e) => data.engine_rules.some((x) => x === e.rule || (x.endsWith('.') && e.rule.startsWith(x)));
          const named = (e) => e.rule === ex.expect.rule && e.kind === ex.expect.kind;
          const decided = (run) => run.trace.events.map((e, n) => ({ n, ...e })).filter((e) => own(e) || named(e));
          // What the reader sees of a run: how it ended and what this rule decided in it.
          const told = (run) => JSON.stringify([run.ending, decided(run).map((e) => [e.kind, e.rule, e.detail])]);
          this.result = {
            end: r.ending,
            same: r.trace.trace_digest === ex.expect.trace_digest,
            // A switch that moves nothing must not look broken: the same run with every event tells.
            unmoved: off.length > 0 && told(r) === told(simulate(all)),
            decided: decided(r),
          };
        } catch (e) {
          this.result = null;
          if (asked()) this.error = String(e.message || e);
        } finally {
          this.busy = false;
        }
      },
    }));
  });
})();
