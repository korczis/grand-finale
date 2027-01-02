// The one node-graph component of the site (rule project.graphs-are-responsive). It draws a
// grand-finale.graph/v1 projection (cargo xtask gen, site/static/gen/graph/) with Cytoscape.js,
// laid out by ELK Layered in a web worker: crossing minimisation, orthogonal edges, one centred
// port per side, outcome labels placed by ELK so none overlaps. The orientation follows the
// width (left to right where it reads at full size, top to bottom otherwise), the drawing fits
// its box, and the page never scrolls sideways. Gestures follow the map convention: the page
// keeps one-finger and plain-wheel scrolling; two fingers, Ctrl/Cmd + wheel, a trackpad pinch,
// a mouse drag, the buttons and the keyboard zoom and pan the graph; full screen frees every
// gesture. The libraries load on use, when the figure nears the viewport.
(() => {
  // data-base is relative (scripts/relativize.mjs); resolved against the page, it is an absolute
  // address that fetch, import() and a Worker read alike, whatever the host (I0490).
  const base = () => new URL(document.body.dataset.base || './', document.baseURI).href;
  const loaded = new Map();

  function script(src) {
    if (!loaded.has(src)) {
      loaded.set(src, new Promise((resolve, reject) => {
        const s = document.createElement('script');
        s.src = src;
        s.onload = resolve;
        s.onerror = () => {
          loaded.delete(src);
          reject(new Error(`${src}: not loaded`));
        };
        document.head.append(s);
      }));
    }
    return loaded.get(src);
  }

  async function libs() {
    await Promise.all([script(`${base()}vendor/cytoscape.min.js`), script(`${base()}vendor/elk-api.js`)]);
    return { cytoscape: window.cytoscape };
  }

  // The layout runs in a worker. ELK does not listen for a worker that fails to load, so its
  // answer would never come and the figure would say "drawing" for ever. Here the failure is the
  // answer, and the next layout starts a new worker.
  let elk = null;
  function layouter() {
    const url = `${base()}vendor/elk-worker.min.js`;
    const worker = new Worker(url);
    const failed = new Promise((_, reject) => {
      worker.addEventListener('error', () => {
        worker.terminate();
        elk = null;
        reject(new Error(`${url}: not loaded`));
      }, { once: true });
    });
    failed.catch(() => {}); // Also when no layout waits for it.
    const api = new window.ELK({ workerFactory: () => worker });
    return (graph) => Promise.race([api.layout(graph), failed]);
  }
  function layOut(graph) {
    elk ??= layouter();
    return elk(graph);
  }

  // Node sizes (a compact set below 640 px of canvas) and the narrowest scale at which a
  // layout still reads; below it the other orientation is tried, and the canvas grows in height
  // rather than ever scrolling sideways.
  const SIZES = { wide: { w: 188, h: 60, font: 13, gap: 64, pad: 20 }, compact: { w: 140, h: 58, font: 12, gap: 52, pad: 10 } };
  // A run top to bottom is a column of sentences: wide cards and close layers keep it to a screen.
  const COLUMN = { w: 250, h: 44, font: 13, gap: 44, pad: 20 };
  const READABLE = 0.85;
  // The smallest scale a player may shrink a drawing to so that it fits the screen.
  const LEAST = 0.72;
  const PORT = 26;
  const FONT = 'Inter, ui-sans-serif, system-ui, sans-serif';
  const WORDS = 12;
  // How wide an outcome's words are in the font this reader really has. A guess per character
  // held on a Mac and let the words overlap on Linux, whose fonts are wider.
  const pen = document.createElement('canvas').getContext('2d');
  const wide = (text) => { pen.font = `${WORDS}px ${FONT}`; return Math.ceil(pen.measureText(text).width); };
  const KIND_ACCENT = {
    schedule: '--color-fg-brand', challenge: '--color-fg-brand', window: '--color-fg-brand',
    branch: '--color-fg-purple', attestation: '--color-fg-warning', quorum: '--color-fg-warning',
    action: '--color-fg-danger', pause: '--color-body-subtle', complete: '--color-fg-success',
    // The parts of an architecture page.
    component: '--color-fg-brand', contract: '--color-fg-purple', surface: '--color-fg-warning',
    control: '--color-fg-success', effect: '--color-fg-danger', threat: '--color-fg-danger',
  };

  /** An outcome as the reader reads it; a projection without words says its id. */
  const said = (n, outcome) => n.outcome_names?.[n.outcomes.indexOf(outcome)] ?? outcome;

  /** The ELK input: a node per plan node with one input port and one output port per outcome
   * (typed ports, in the kind's outcome order), so every edge leaves from its own outcome. */
  function elkGraph(g, dir, size, width) {
    const [inSide, outSide] = dir === 'RIGHT' ? ['WEST', 'EAST'] : ['NORTH', 'SOUTH'];
    // Left to right an outcome's words stand between two layers, so the longest sets the gap; top
    // to bottom they take one line, so the layers stand closer.
    const longest = Math.max(0, ...g.nodes.flatMap((n) => n.outcomes.map((o) => wide(said(n, o)))));
    const gap = dir === 'RIGHT' ? Math.max(size.gap, longest + 18) : size.gap - 18;
    return {
      id: 'root',
      layoutOptions: {
        'elk.algorithm': 'layered',
        'elk.direction': dir,
        'elk.edgeRouting': 'ORTHOGONAL',
        'elk.layered.crossingMinimization.strategy': 'LAYER_SWEEP',
        'elk.layered.nodePlacement.strategy': 'NETWORK_SIMPLEX',
        'elk.layered.considerModelOrder.strategy': 'NODES_AND_EDGES',
        'elk.spacing.nodeNode': '24',
        'elk.spacing.edgeNode': '14',
        'elk.spacing.edgeEdge': '10',
        'elk.layered.spacing.nodeNodeBetweenLayers': String(gap),
        'elk.layered.spacing.edgeNodeBetweenLayers': '16',
        'elk.padding': `[top=20,left=${size.pad},bottom=20,right=${size.pad}]`,
      },
      children: g.nodes.map((n) => {
        const outs = n.outcomes.length;
        // Side by side (top to bottom) each port is as wide as its label, so ELK spaces them
        // apart; stacked (left to right) each takes one line.
        const label = (o) => wide(said(n, o)) + 4;
        const need = dir === 'RIGHT' ? (outs + 1) * PORT : n.outcomes.reduce((sum, o) => sum + label(o) + 6, 16);
        const w = dir === 'RIGHT' ? size.w : Math.max(size.w, need);
        const h = Math.max(dir === 'RIGHT' ? need : 0, textHeight(n, w, size));
        return {
          id: n.id,
          width: w,
          height: h,
          layoutOptions: { 'elk.portConstraints': 'FIXED_ORDER', 'elk.portAlignment.default': 'DISTRIBUTED' },
          ports: [
            { id: `${n.id}>in`, width: 1, height: 1, layoutOptions: { 'elk.port.side': inSide, 'elk.port.index': '0' } },
            ...n.outcomes.map((o, i) => ({
              id: `${n.id}>${o}`, width: dir === 'RIGHT' ? 1 : label(o), height: 1,
              layoutOptions: { 'elk.port.side': outSide, 'elk.port.index': String(dir === 'RIGHT' ? outs - i : i) },
            })),
          ],
        };
      }),
      edges: [
        ...drawable(g).map((e) => ({ id: e.id, sources: [`${e.from}>${e.outcome}`], targets: [`${e.to}>in`] })),
        ...rows(g, dir === 'DOWN' ? perRow(size, width) : g.nodes.length),
        ...(dir === 'DOWN' ? fans(g, perRow(size, width)) : []),
      ],
    };
  }

  /** Evidence stands between the decision before it (`after`) and the one it entered, in rows of
   * `per`, so a run reads in its own order and stays narrow. Only the layout sees these ties. */
  function rows(g, per) {
    const ties = [];
    for (const from of new Set(g.nodes.map((n) => n.after).filter(Boolean))) {
      const ids = g.nodes.filter((n) => n.after === from).map((n) => n.id);
      ids.forEach((id, i) => ties.push({ id: `row:${id}`, sources: [ids[i - per] ?? from], targets: [id] }));
    }
    return ties;
  }

  /** How many cards of this size stand side by side in the width. */
  const perRow = (size, width) => Math.max(1, Math.floor((width - 60) / (size.w + 24)));

  /** A tie keeps its two cards under each other, so a column stays one card wide. */
  const STRAIGHT = { 'elk.layered.priority.straightness': '20', 'elk.layered.priority.shortness': '20' };

  /** Parts that only lead to one part, or only come from one, would stand in one endless row top
   * to bottom: they stand in rows of `per` instead. Only the layout sees these ties. */
  function fans(g, per) {
    const wires = drawable(g).filter((e) => e.from !== e.to);
    // A tie runs from port to port: from the middle of the card it pushed each card aside.
    const out = (id) => { const o = g.nodes.find((n) => n.id === id).outcomes[0]; return o === undefined ? id : `${id}>${o}`; };
    const groups = new Map();
    for (const n of g.nodes.filter((m) => !m.after)) {
      const into = wires.filter((e) => e.to === n.id);
      const from = wires.filter((e) => e.from === n.id);
      const key = !into.length && from.length === 1 ? `to:${from[0].to}`
        : !from.length && into.length === 1 ? `from:${into[0].from}:${into[0].outcome}` : null;
      if (key) groups.set(key, [...(groups.get(key) ?? []), n.id]);
    }
    return [...groups.values()].flatMap((ids) => ids.slice(per)
      .map((id, i) => ({ id: `fan:${id}`, sources: [out(ids[i])], targets: [`${id}>in`], layoutOptions: STRAIGHT })));
  }

  /** The edges that have both ends. A plan being edited may wire an outcome or a step it no longer
   * has, or one outcome twice: the validator names it, and the text version still lists it. */
  function drawable(g) {
    const steps = new Set(g.nodes.map((n) => n.id));
    const ports = new Set(g.nodes.flatMap((n) => n.outcomes.map((o) => `${n.id}:${o}`)));
    const seen = new Set();
    return g.edges.filter((e) => steps.has(e.to) && ports.has(`${e.from}:${e.outcome}`) && !seen.has(e.id) && seen.add(e.id));
  }

  /** A finished plan without the outcomes it leads nowhere; only the editor shows those. */
  function wired(g) {
    const keep = (n) => n.outcomes.filter((o) => !n.unwired.includes(o));
    return { ...g, nodes: g.nodes.map((n) => ({ ...n, outcomes: keep(n), outcome_names: keep(n).map((o) => said(n, o)), unwired: [] })) };
  }

  /** A node's height: the kind's name and the plan's label, wrapped to the node's width. */
  function textHeight(n, w, size) {
    const perLine = Math.max(8, Math.floor((w - 24) / (size.font * 0.56)));
    const lines = Math.ceil(n.kind_name.length / perLine) + Math.ceil(n.sub.length / perLine);
    return Math.max(size.h, Math.ceil(lines * size.font * 1.3 + 22));
  }

  /** Cytoscape segment weights and distances of bend points, relative to the endpoint line. */
  function segments(s, t, points) {
    const dx = t.x - s.x;
    const dy = t.y - s.y;
    const len2 = dx * dx + dy * dy || 1;
    const len = Math.sqrt(len2);
    const weights = [];
    const distances = [];
    for (const p of points) {
      weights.push(((p.x - s.x) * dx + (p.y - s.y) * dy) / len2);
      distances.push(((p.y - s.y) * dx - (p.x - s.x) * dy) / len);
    }
    return { weights, distances };
  }

  /** Cytoscape elements from a projection and its ELK layout: nodes, a labelled dot per output
   * port (hollow when the plan wires nothing to it) and edges pinned to their ports. */
  function elements(g, laid, dir, size) {
    const box = new Map(laid.children.map((c) => [c.id, c]));
    const centre = (c) => ({ x: c.x + c.width / 2, y: c.y + c.height / 2 });
    const els = [];
    for (const n of g.nodes) {
      const c = box.get(n.id);
      els.push({
        group: 'nodes',
        data: { ...n, text: `${n.kind_name}\n${n.sub}`.replace(/[_-]/g, '$&\u200b'), w: c.width, h: c.height, font: size.font },
        position: centre(c),
        classes: `node kind-${n.kind}${n.status === 'simulated' ? ' simulated' : ''}`,
      });
      for (const p of c.ports.filter((q) => !q.id.endsWith('>in'))) {
        const outcome = p.id.slice(n.id.length + 1);
        els.push({
          group: 'nodes',
          data: { id: `port:${p.id}`, text: said(n, outcome), outcome, node: n.id, edge: `${n.id}:${outcome}` },
          position: { x: c.x + p.x + p.width / 2, y: c.y + p.y + p.height / 2 },
          classes: `port ${dir === 'RIGHT' ? 'port-right' : 'port-down'}${n.unwired.includes(outcome) ? ' open' : ''}`,
          grabbable: false,
          selectable: false,
        });
      }
    }
    for (const le of laid.edges) {
      const e = g.edges.find((x) => x.id === le.id);
      if (!e) continue;
      const sec = (le.sections || [])[0];
      const a = centre(box.get(e.from));
      const b = centre(box.get(e.to));
      const s = sec.startPoint;
      const t = sec.endPoint;
      const { weights, distances } = segments(s, t, sec.bendPoints || []);
      els.push({
        group: 'edges',
        data: {
          ...e, source: e.from, target: e.to, weights, distances,
          se: `${s.x - a.x}px ${s.y - a.y}px`, te: `${t.x - b.x}px ${t.y - b.y}px`,
        },
        classes: `edge${(sec.bendPoints || []).length ? ' bent' : ''}${e.outcome === 'unknown' ? ' fallback' : ''}`,
      });
    }
    return els;
  }

  // Tailwind 4 tokens are oklch(); Cytoscape reads only hex, rgb and hsl. A 1x1 canvas paints
  // the token and reads the pixel back as sRGB.
  let paint = null;
  function token(name, fallback) {
    const css = getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
    paint ??= document.createElement('canvas').getContext('2d', { willReadFrequently: true });
    paint.clearRect(0, 0, 1, 1);
    paint.fillStyle = fallback;
    paint.fillStyle = css;
    paint.fillRect(0, 0, 1, 1);
    const [r, g, b] = paint.getImageData(0, 0, 1, 1).data;
    return `rgb(${r}, ${g}, ${b})`;
  }

  function style() {
    const ink = token('--color-heading', '#111827');
    const body = token('--color-body', '#4b5563');
    const card = token('--color-neutral-primary', '#ffffff');
    const ground = token('--color-neutral-primary-soft', '#ffffff');
    const line = token('--color-default-medium', '#d1d5db');
    const edge = token('--color-body-subtle', '#6b7280');
    const brand = token('--color-fg-brand', '#1d4ed8');
    const s = [
      { selector: 'node.node', style: {
        shape: 'round-rectangle', width: 'data(w)', height: 'data(h)', 'background-color': card,
        'border-width': 1.5, 'border-color': line, label: 'data(text)', color: ink,
        'font-family': FONT, 'font-size': 'data(font)',
        'font-weight': 600, 'text-wrap': 'wrap', 'text-max-width': (n) => `${n.data('w') - 24}px`,
        'text-valign': 'center', 'text-halign': 'center', 'line-height': 1.3,
        'background-fill': 'linear-gradient', 'background-gradient-direction': 'to-right',
        'background-gradient-stop-positions': [0, 3, 3, 100],
        // A kind without an accent of its own still paints.
        'background-gradient-stop-colors': [edge, edge, card, card],
      } },
      // The dashes say that the effect is only simulated, so they have to be seen.
      { selector: 'node.simulated', style: { 'border-style': 'dashed', 'border-color': edge } },
      { selector: 'node.port', style: {
        shape: 'ellipse', width: 7, height: 7, 'background-color': edge, 'border-width': 0,
        label: 'data(text)', color: body, 'font-size': WORDS,
        'font-family': FONT, events: 'no',
        // Above the edges, on the canvas's own colour, so no line runs through a word.
        'text-background-color': ground, 'text-background-opacity': 1, 'text-background-padding': 2, 'z-index': 12,
      } },
      { selector: 'node.port-right', style: { 'text-halign': 'right', 'text-valign': 'top', 'text-margin-x': 3, 'text-margin-y': -1 } },
      { selector: 'node.port-down', style: { 'text-halign': 'center', 'text-valign': 'bottom', 'text-margin-y': 3 } },
      { selector: 'node.port.open', style: { 'background-color': card, 'border-width': 1.5, 'border-color': edge } },
      { selector: 'edge', style: {
        width: 1.5, 'line-color': edge, 'target-arrow-color': edge, 'target-arrow-shape': 'triangle',
        'arrow-scale': 0.8, 'curve-style': 'straight', 'source-endpoint': 'data(se)',
        'target-endpoint': 'data(te)',
      } },
      { selector: 'edge.bent', style: {
        'curve-style': 'segments', 'edge-distances': 'endpoints', 'segment-weights': 'data(weights)',
        'segment-distances': 'data(distances)',
      } },
      // Weaker than the usual way, and still 3 to 1 on its ground: it is the way to the safe stop.
      { selector: 'edge.fallback', style: { 'line-style': 'dashed', 'line-dash-pattern': [5, 4], opacity: 0.8 } },
      { selector: 'node.node:selected', style: { 'border-width': 3, 'border-color': brand } },
      { selector: '.dim', style: { opacity: 0.4 } },
      // The steps a run left out are paler, and their words can still be read.
      { selector: 'node.node.dim', style: { opacity: 0.65 } },
      // What did not happen stays readable: the reader compares it with what did.
      { selector: 'node.port.dim', style: { opacity: 0.85 } },
      // Without the grey slab Cytoscape lays over a pressed card.
      { selector: 'node:active', style: { 'overlay-opacity': 0 } },
      { selector: '.far', style: { opacity: 0.3 } },
      { selector: 'node.aim', style: { 'border-width': 4, 'border-color': brand } },
      { selector: 'node.on', style: { 'border-width': 2.5, 'border-color': brand } },
      { selector: 'edge.on', style: { width: 3, 'line-color': brand, 'target-arrow-color': brand, opacity: 1 } },
      { selector: 'node.port.on', style: { 'background-color': brand, color: brand, opacity: 1 } },
      { selector: 'node.node.now', style: {
        'border-width': 3, 'border-color': brand, opacity: 1, 'underlay-color': brand,
        'underlay-opacity': 0.16, 'underlay-padding': 8, 'underlay-shape': 'round-rectangle',
      } },
    ];
    s.push({ selector: 'edge.now', style: { width: 4, 'line-color': brand, 'target-arrow-color': brand, opacity: 1, 'z-index': 9 } });
    for (const [found, v] of [['warn', '--color-fg-warning'], ['bad', '--color-fg-danger']]) {
      const c = token(v, '#b91c1c');
      s.push({ selector: `node.node.${found}`, style: { 'border-width': 5, 'border-style': 'double', 'border-color': c } });
      s.push({ selector: `node.port.${found}`, style: { width: 11, height: 11, shape: 'diamond', 'background-color': c, color: c, opacity: 1 } });
      s.push({ selector: `edge.${found}`, style: { width: 3, 'line-color': c, 'target-arrow-color': c, 'target-arrow-shape': 'diamond', 'arrow-scale': 1.2, opacity: 1 } });
    }
    for (const [kind, v] of Object.entries(KIND_ACCENT)) {
      const c = token(v, brand);
      s.push({ selector: `node.kind-${kind}`, style: { 'background-gradient-stop-colors': [c, c, card, card] } });
    }
    return s;
  }

  document.addEventListener('alpine:init', () => {
    window.Alpine.data('gfGraph', (src, focus = '', max = 0, live = false) => ({
      live,
      state: 'idle',
      error: '',
      dir: '',
      full: false,
      // The newest projection could not be drawn, so the canvas shows an earlier one.
      behind: false,
      hint: false,
      // The focus came to the drawing by the keyboard, so its keys are shown.
      keyed: false,
      graph: null,
      selected: null,
      seq: 0,
      cy: null,
      // Every field is declared here: an undeclared one would be read from, and written to, the
      // component this graph is nested in.
      fig: null,
      ro: null,
      now: '',
      via: '',
      traced: null,
      // What a run's own flowchart has shown so far: the steps up to the current one.
      past: null,
      // The reader asked for the current step and it has not been brought on the screen yet.
      wanted: false,
      // A part chosen in the composition's tree or table, shown as soon as the drawing exists.
      located: '',
      // What the validator says about the plan drawn: each finding with its step and outcome.
      found: [],
      home: 1,
      // The canvas holds the whole drawing; otherwise it follows the current step.
      whole: true,
      from: null,
      // The connection being drawn (`node`, `outcome`, and `asked` when a button began it) and
      // the line from its port to the pointer.
      wiring: null,
      aim: null,
      pinch: null,
      finger: { x: 0, y: 0, swiped: false },
      hintTimer: null,
      init() {
        this.fig = this.$el;
        const io = new IntersectionObserver((seen) => {
          if (!seen.some((s) => s.isIntersecting)) return;
          io.disconnect();
          this.mount();
        }, { rootMargin: '400px' });
        io.observe(this.fig);
        // The composition (gf/parts/composition.html) shows here a part chosen in its tree or table.
        this.fig.addEventListener('gf:show', (ev) => {
          this.located = ev.detail.node;
          this.pick(this.located, true);
        });
        // A graph the page hides has no width to lay out for; showing it fires this again.
        this.ro = new ResizeObserver(() => this.cy && this.$refs.canvas.clientWidth && this.draw());
        window.addEventListener('gf:step', (ev) => {
          // A graph opened on its own step explains that step, whatever a player beside it does.
          if (focus && !live) return;
          // The inspector explains the node the reader chose; a step elsewhere ends that choice.
          if (this.selected && this.selected.id !== ev.detail.node) this.select('', false);
          this.past = ev.detail.past || null;
          this.mark(ev.detail.node, ev.detail.edge);
          this.wanted = Boolean(ev.detail.show);
          this.reveal();
        });
        // A player on a wide screen fits the screen's height, which changes without the width.
        let tall = innerHeight;
        window.addEventListener('resize', () => {
          if (innerHeight !== tall && max && this.whole && this.cy) this.draw();
          tall = innerHeight;
        });
        // A trace or a step may arrive before the drawing exists; it is kept and applied after.
        window.addEventListener('gf:trace', (ev) => this.trace(ev.detail));
        if (live) {
          window.addEventListener('gf:graph', (ev) => this.show(ev.detail));
          window.addEventListener('gf:found', (ev) => this.flag(ev.detail));
        }
        new MutationObserver(() => this.cy && this.cy.style(style()))
          .observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
      },
      async mount() {
        this.state = 'loading';
        this.error = '';
        try {
          const [{ cytoscape }, g] = await Promise.all([libs(), fetch(`${base()}${src}`).then((r) => {
            if (!r.ok) throw new Error(`${src}: HTTP ${r.status}`);
            return r.json();
          })]);
          // A projection of the plan being edited may have arrived while the libraries loaded.
          this.graph = this.graph || (live ? g : wired(g));
          const cy = cytoscape({
            container: this.$refs.canvas, style: style(), elements: [],
            userZoomingEnabled: false, userPanningEnabled: false, boxSelectionEnabled: false,
            autoungrabify: true, minZoom: 0.2, maxZoom: 3,
          });
          // Kept out of Alpine's reactivity: a proxied instance is slower and is never equal
          // to the one Cytoscape hands its events.
          cy.__v_skip = true;
          this.cy = cy;
          const chosen = (act) => (ev) => !this.finger.swiped && act(ev);
          this.cy.on('tap', 'node.node', chosen((ev) => this.pick(ev.target.id(), false)));
          this.cy.on('tap', chosen((ev) => ev.target === ev.cy && this.pick('', false)));
          this.$refs.canvas.__gf = this;
          await this.draw();
          // The player shows its controls only once its situation is loaded, which can be later.
          const bar = this.bar();
          if (bar) this.ro.observe(bar);
          if (this.located || focus) this.select(this.located || focus, Boolean(this.located));
        } catch (e) {
          this.state = 'error';
          this.error = String(e.message || e);
        }
      },
      /** The reader asks for a drawing that failed once more. The button goes away with the error,
       * so the focus moves to the drawing. */
      async retry() {
        this.state = 'loading';
        this.$refs.canvas.focus({ preventScroll: true });
        await (this.cy ? this.draw() : this.mount());
      },
      /** Draw another projection: the plan in the editor after an edit. The path an earlier
       * simulation took belongs to the earlier plan, so it goes. */
      async show(g) {
        this.graph = g;
        this.trace(null);
        // A connection begun in the earlier plan may start at a step this one does not have.
        this.unwire();
        if (!this.cy) return;
        await this.draw();
        if (this.selected) this.select(this.selected.id, false);
      },
      /** Lay out and say how it went: the first drawing that succeeds makes the figure ready
       * (also after a failure), a later failure leaves the previous one and marks it behind. */
      async draw() {
        const done = this.layout();
        const run = this.seq;
        try {
          await done;
          if (run !== this.seq) return;
          this.behind = false;
          if (this.state !== 'ready') this.ro.observe(this.$refs.canvas);
          const first = this.state !== 'ready';
          this.state = 'ready';
          if (first) {
            // The toolbar is shown only now, so only now is it known what it would cover.
            await this.$nextTick();
            if (run !== this.seq) return;
            this.fit();
          }
          this.reveal();
        } catch (e) {
          this.behind = this.state === 'ready';
          this.error = String(e.message || e);
          if (!this.behind) this.state = 'error';
        }
      },
      /** Lay out for the current width: left to right when that reads at full size, else top
       * to bottom; the canvas takes the drawing's height (the page scrolls down, never sideways).
       * A result that a later call overtook is dropped. */
      async layout() {
        const run = ++this.seq;
        const width = this.$refs.canvas.clientWidth || 320;
        let size = width < 640 ? SIZES.compact : SIZES.wide;
        let dir = 'RIGHT';
        let laid = await layOut(elkGraph(this.graph, dir, size, width));
        if (width / laid.width < READABLE) {
          const column = max && size === SIZES.wide && this.graph.nodes.every((n) => n.outcomes.length < 2);
          if (column) size = COLUMN;
          const down = await layOut(elkGraph(this.graph, 'DOWN', size, width));
          if (width / down.width > width / laid.width) {
            dir = 'DOWN';
            laid = down;
          }
        }
        if (run !== this.seq) return;
        let scale = Math.min(1, width / laid.width);
        // A player on a wide screen shows the whole drawing at once: it shrinks to the screen as
        // far as its words stay readable, and past that the page scrolls. Nothing is ever cut.
        // On a small screen only a drawing with a player is cut, because the player moves it.
        const screen = innerWidth >= 1024;
        this.whole = !max || screen || !this.bar();
        if (max && screen) scale = Math.min(scale, Math.max(LEAST, this.screen() / laid.height));
        let h = this.full ? window.innerHeight - 72 : Math.max(220, Math.ceil(laid.height * scale) + 4);
        // On a phone or tablet the drawing takes about half the screen, so it fits one screen
        // together with the controls above it.
        if (!this.whole && !this.full) h = Math.min(h, Math.max(220, Math.min(Math.round(innerHeight / 2), Math.floor(this.screen()))));
        this.$refs.canvas.style.height = `${h}px`;
        const sel = this.selected && this.selected.id;
        const els = elements(this.graph, laid, dir, size);
        this.cy.batch(() => {
          this.cy.elements().remove();
          this.cy.add(els);
        });
        this.cy.resize();
        this.dir = dir;
        this.fit();
        if (sel) this.cy.$id(sel).select();
        if (this.traced) this.trace(this.traced);
        if (this.now) this.mark(this.now, this.via);
        this.flag(this.found);
        if (this.wiring) this.offer();
        this.fig.dataset.dir = dir;
      },
      /** The height left for the canvas once its player (or the figure itself) stands right under
       * the site's bar, where a deep link and every step bring the page. */
      screen() {
        const top = (this.fig.closest('#player') ?? this.fig).getBoundingClientRect().top;
        const above = this.$refs.canvas.getBoundingClientRect().top - top;
        return innerHeight - parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) - above - 16;
      },
      /** The controls of the player this drawing stands in; null outside of one. */
      bar() {
        return this.fig.closest('#player')?.querySelector('[data-scrubber]') ?? null;
      },
      /** The whole drawing; one taller than the canvas (a height limit) fits the width and
       * starts at the top, the current step then keeps itself in view. */
      fit() {
        const w = this.cy.width();
        const bb = this.cy.elements().boundingBox();
        // The margin holds the current step's highlight (border and underlay), so it never
        // reaches past the canvas.
        const pad = 12;
        const z = Math.min(1, (w - 2 * pad) / bb.w);
        if (!this.whole && !this.full && bb.h * z > this.cy.height() - 2 * pad) {
          this.cy.zoom(z);
          this.cy.pan({ x: (w - bb.w * z) / 2 - bb.x1 * z, y: pad - bb.y1 * z });
        } else {
          this.cy.fit(undefined, pad);
          if (this.cy.zoom() > 1 && !this.full) this.cy.zoom(1) && this.cy.center();
          const side = this.under();
          if (side) {
            const room = w - side;
            const beside = Math.min(1, (room - 2 * pad) / bb.w, (this.cy.height() - 2 * pad) / bb.h);
            this.cy.zoom(beside);
            this.cy.pan({ x: side + (room - bb.w * beside) / 2 - bb.x1 * beside, y: (this.cy.height() - bb.h * beside) / 2 - bb.y1 * beside });
          }
        }
        this.fig.dataset.scale = this.cy.zoom().toFixed(2);
        this.home = this.cy.zoom();
        this.cy.minZoom(this.home / 2);
      },
      /** The right edge of the toolbar, from the canvas's left, where a wide player's toolbar lies
       * over a node; 0 when every node is clear of it. */
      under() {
        const at = this.$refs.canvas.getBoundingClientRect();
        const bar = this.fig.querySelector('[role=toolbar]').getBoundingClientRect();
        const covers = (b) => bar.width > 0 && at.left + b.x1 < bar.right && at.left + b.x2 > bar.left && at.top + b.y1 < bar.bottom && at.top + b.y2 > bar.top;
        return this.cy.nodes('.node').some((n) => covers(n.renderedBoundingBox())) ? bar.right - at.left : 0;
      },
      zoom(f, at) {
        const r = this.$refs.canvas.getBoundingClientRect();
        const level = Math.min(this.cy.maxZoom(), Math.max(this.cy.minZoom(), this.cy.zoom() * f));
        this.cy.zoom({ level, renderedPosition: at || { x: r.width / 2, y: r.height / 2 } });
      },
      /** Ctrl/Cmd + wheel and a trackpad pinch zoom at the pointer; a plain wheel scrolls the
       * page, except in full screen, and briefly says how to zoom. */
      wheel(ev) {
        if (!(ev.ctrlKey || ev.metaKey || this.full)) {
          this.hint = true;
          clearTimeout(this.hintTimer);
          this.hintTimer = setTimeout(() => { this.hint = false; }, 1400);
          return;
        }
        ev.preventDefault();
        const r = this.$refs.canvas.getBoundingClientRect();
        this.zoom(Math.exp(-ev.deltaY / 300), { x: ev.clientX - r.left, y: ev.clientY - r.top });
      },
      /** Two fingers pinch and pan; one finger is left to the page unless in full screen. */
      touch(ev) {
        const t = ev.touches;
        if (ev.type === 'touchstart') this.finger = { x: t[0].clientX, y: t[0].clientY, swiped: false };
        if (t.length !== 2) {
          this.pinch = null;
          // Cytoscape listens on the window and holds the page still when a finger starts on a
          // card. Outside full screen it does not hear one finger move, so the page scrolls from
          // anywhere; the tap it then reports at the end is a swipe, not a choice.
          if (ev.type === 'touchmove' && !this.full) {
            ev.stopPropagation();
            if (Math.hypot(t[0].clientX - this.finger.x, t[0].clientY - this.finger.y) > 8) this.finger.swiped = true;
          }
          return;
        }
        ev.preventDefault();
        const r = this.$refs.canvas.getBoundingClientRect();
        const mid = { x: (t[0].clientX + t[1].clientX) / 2 - r.left, y: (t[0].clientY + t[1].clientY) / 2 - r.top };
        const dist = Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
        if (ev.type === 'touchmove' && this.pinch) {
          this.cy.panBy({ x: mid.x - this.pinch.mid.x, y: mid.y - this.pinch.mid.y });
          this.zoom(dist / this.pinch.dist, mid);
        }
        this.pinch = { mid, dist };
      },
      /** + − 0 and the arrows move the drawing, N and P walk its steps in the order of the text
       * version, Enter goes to what is said about the chosen one. With Ctrl, Cmd or Alt a key is
       * the browser's own: Ctrl and + enlarges the page. */
      key(ev) {
        if (ev.ctrlKey || ev.metaKey || ev.altKey || !this.cy) return;
        const step = 60;
        const act = {
          n: () => this.walk(1), p: () => this.walk(-1),
          // Alpine shows what is said about a step at the next frame after the choice (x-show),
          // and an Enter right after N can come sooner: the focus waits for that frame.
          enter: () => this.selected && requestAnimationFrame(() => this.$refs.about.focus()),
          '+': () => this.zoom(1.25), '=': () => this.zoom(1.25), '-': () => this.zoom(0.8),
          0: () => this.fit(), arrowleft: () => this.cy.panBy({ x: step, y: 0 }),
          arrowright: () => this.cy.panBy({ x: -step, y: 0 }), arrowup: () => this.cy.panBy({ x: 0, y: step }),
          arrowdown: () => this.cy.panBy({ x: 0, y: -step }),
        }[ev.key.toLowerCase()];
        if (!act) return;
        ev.preventDefault();
        act();
      },
      /** Choose the next or previous step, round the end. While a connection is being drawn a
       * choice would end it, so the walk does nothing then. */
      walk(by) {
        if (this.wiring) return;
        // An imported plan may have no step, or two of one name, which are drawn as one.
        const ids = [...new Set(this.graph.nodes.map((n) => n.id))];
        if (!ids.length) return;
        const at = this.selected ? ids.indexOf(this.selected.id) : by > 0 ? -1 : 0;
        this.pick(ids[(at + by + ids.length) % ids.length], true, by < 0);
      },
      /** A mouse or pen drag pans, or draws a connection when it starts at an outcome's port; a
       * touch is left to touch(). */
      drag(ev) {
        if (ev.pointerType === 'touch') return;
        const r = this.$refs.canvas.getBoundingClientRect();
        const at = { x: ev.clientX - r.left, y: ev.clientY - r.top };
        if (this.aim) {
          this.draws(ev, at);
          return;
        }
        const port = !this.from && this.port(at);
        this.$refs.canvas.style.cursor = port ? 'crosshair' : '';
        if (ev.type === 'pointerdown' && ev.button === 0 && port) {
          const { x, y } = port.renderedPosition();
          this.wire(port.data('node'), port.data('outcome'));
          this.aim = { x1: x, y1: y, x2: x, y2: y };
          // Full screen pans by itself, and the release may come outside the canvas.
          this.cy.userPanningEnabled(false);
          this.$refs.canvas.setPointerCapture(ev.pointerId);
          return;
        }
        if (ev.type === 'pointerdown' && ev.button === 0) {
          this.from = { x: ev.clientX, y: ev.clientY };
          // A swipe before it says nothing about this click.
          this.finger.swiped = false;
          return;
        }
        if (ev.type === 'pointermove' && this.from) {
          this.cy.panBy({ x: ev.clientX - this.from.x, y: ev.clientY - this.from.y });
          this.from = { x: ev.clientX, y: ev.clientY };
          return;
        }
        this.from = null;
      },
      /** The port of an outcome at a point of the canvas, in a plan that can be edited. */
      port(at) {
        if (!live || !this.cy || !this.graph.nodes[0].next) return null;
        const far = (p) => Math.hypot(p.renderedPosition('x') - at.x, p.renderedPosition('y') - at.y);
        return this.cy.nodes('.port').toArray().filter((p) => far(p) <= 12).sort((a, b) => far(a) - far(b))[0];
      },
      /** Begin a connection from an outcome: the steps it may lead to stay bright. */
      wire(node, outcome, asked = false) {
        this.wiring = { node, outcome, asked, says: this.graph.nodes.find((n) => n.id === node).says[outcome] };
        this.offer();
        if (!asked) return;
        // The button asked is gone with the inspector; the way out takes its place.
        this.$nextTick(() => {
          if (!this.asking()) return; // A step was chosen already, or a line is being drawn.
          this.fig.querySelector('[data-graph-unwire]').focus({ preventScroll: true });
          this.$refs.canvas.scrollIntoView({ block: 'nearest' });
        });
      },
      /** Whether the reader is asked to choose a step. Nothing around the drawing changes while a
       * line is drawn: in full screen the drawing would move from under the pointer. */
      asking() {
        return this.wiring && !this.aim;
      },
      offer() {
        this.cy.nodes('.node').forEach((n) => n.toggleClass('far', !this.leads(n.id())));
      },
      /** Whether the connection being drawn may lead to a step; the editor says which may follow. */
      leads(id) {
        return this.graph.nodes.find((n) => n.id === this.wiring.node).next.includes(id);
      },
      /** The line follows the pointer, and the release over a step connects it. A press and
       * release in place leaves the choice open for the next click; a release elsewhere ends it. */
      draws(ev, at) {
        const over = this.cy.nodes('.node').toArray().find((n) => {
          const b = n.renderedBoundingBox({ includeLabels: false });
          return at.x >= b.x1 && at.x <= b.x2 && at.y >= b.y1 && at.y <= b.y2 && this.leads(n.id());
        });
        this.cy.nodes('.aim').removeClass('aim');
        if (ev.type === 'pointermove') {
          if (over) over.addClass('aim');
          Object.assign(this.aim, { x2: at.x, y2: at.y });
          return;
        }
        const moved = Math.hypot(at.x - this.aim.x1, at.y - this.aim.y1) > 12;
        this.aim = null;
        this.cy.userPanningEnabled(this.full);
        if (over) this.connect(over.id());
        else if (moved) this.unwire();
      },
      /** The chosen step ends the connection; the editor changes the plan and draws it again. */
      connect(to) {
        const { node, outcome } = this.wiring;
        this.unwire();
        // The step it starts at stays chosen, so what the editor says about it is in view.
        this.select(node, false);
        window.dispatchEvent(new CustomEvent('gf:wire', { detail: { node, outcome, to } }));
      },
      /** No connection is being drawn any more. */
      unwire() {
        const asked = this.wiring && this.wiring.asked;
        this.wiring = null;
        this.aim = null;
        if (this.cy) this.cy.nodes().removeClass('far aim');
        if (asked) this.$refs.canvas.focus({ preventScroll: true });
      },
      toggleFull() {
        this.full = !this.full;
        document.documentElement.classList.toggle('overflow-hidden', this.full);
        // Full screen covers the page, so nothing behind it can be reached by keyboard.
        for (let el = this.fig; el !== document.body; el = el.parentElement) {
          for (const x of el.parentElement.children) if (x !== el) x.inert = this.full;
        }
        this.cy.userZoomingEnabled(this.full);
        this.cy.userPanningEnabled(this.full);
        this.$nextTick(() => {
          this.draw();
          // The control that had the focus may be gone with the full screen.
          if (!this.full) this.fig.querySelector('[data-graph-full]').focus({ preventScroll: true });
        });
      },
      /** To the selected step's fields, which full screen would cover. */
      editStep() {
        if (this.full) this.toggleFull();
        // After the full screen gave the focus back, so the field keeps it.
        this.$nextTick(() => window.dispatchEvent(new CustomEvent('gf:edit', { detail: { node: this.selected.id } })));
      },
      /** Select a node (or none), show it in the inspector and, when asked, centre it. */
      select(id, center) {
        this.cy.$(':selected').unselect();
        const n = id && this.cy.$id(id);
        if (!n || n.empty()) {
          this.selected = null;
          return;
        }
        n.select();
        const out = this.graph.edges.filter((e) => e.from === id).map((e) => ({ ...e, label: e.to_label }));
        this.selected = { ...this.graph.nodes.find((x) => x.id === id), out };
        if (center) this.cy.animate({ center: { eles: n } }, { duration: matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 250 });
      },
      /** A reader chose a node (a tap, the text version, the inspector): select it and say so,
       * so a simulation on the page can move to the step on it, `back` to an earlier one. */
      pick(id, center, back = false) {
        // While a connection is drawn, the choice is the step it leads to.
        if (this.wiring) {
          if (this.leads(id)) this.connect(id);
          return;
        }
        // Without the drawing the text version still moves the simulation.
        if (this.cy) this.select(id, center);
        window.dispatchEvent(new CustomEvent('gf:node', { detail: { node: id, back } }));
      },
      /** Mark the node the simulation's current step is on and the edge that led to it, and bring
       * the node into view when it is outside the canvas. */
      mark(node, edge = '') {
        this.now = node;
        this.via = edge;
        if (!this.cy) return;
        this.cy.elements('.now').removeClass('now');
        if (this.past) this.light(new Set(this.past.nodes), new Set(this.past.edges), '');
        if (edge) this.cy.$id(edge).addClass('now');
        const n = node && this.cy.$id(node);
        if (!n || n.empty()) return;
        n.addClass('now');
        // A move still under way would fight the new one, so it ends where it is; then move only
        // along the axis the node is outside of, so a drawing that fits the width is never pushed
        // sideways.
        this.cy.stop();
        const b = n.renderedBoundingBox();
        const w = this.cy.width();
        const h = this.cy.height();
        const all = this.cy.elements().renderedBoundingBox();
        // Centre the node, but never past the end of the drawing.
        const move = (lo, hi, size, first, last) => {
          if (lo >= 0 && hi <= size) return 0;
          const want = size / 2 - (lo + hi) / 2;
          return Math.min(Math.max(want, Math.min(0, size - 12 - last)), Math.max(0, 12 - first));
        };
        const dx = move(b.x1, b.x2, w, all.x1, all.x2);
        const dy = move(b.y1, b.y2, h, all.y1, all.y2);
        if (!dx && !dy) return;
        const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
        const at = this.cy.pan();
        this.cy.animate({ pan: { x: at.x + dx, y: at.y + dy } }, { duration: reduce ? 0 : 300 });
      },
      /** Bring the step the reader asked for on the screen: a whole drawing can be taller than the
       * window, so the page moves below its header. */
      reveal() {
        const n = this.wanted && this.state === 'ready' && !this.full && this.cy.$id(this.now);
        if (!n || n.empty() || !this.$refs.canvas.clientWidth) return;
        this.wanted = false;
        const first = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) || 0;
        const last = innerHeight;
        const at = this.$refs.canvas.getBoundingClientRect().top;
        const box = n.renderedBoundingBox();
        // A step outside a canvas with a height limit is on its way to the middle of it.
        const h = this.cy.height();
        const b = box.y1 >= 0 && box.y2 <= h ? box : { y1: h / 2, y2: h / 2 };
        if (at + b.y1 >= first && at + b.y2 <= last) return;
        const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
        window.scrollBy({ top: at + (b.y1 + b.y2) / 2 - (first + last) / 2, behavior: reduce ? 'auto' : 'smooth' });
      },
      /** Mark what the validator found where it is: the step, and the outcome and connection it
       * names. The marks have a shape of their own, and the words are in the inspector and in the
       * text version. */
      flag(found) {
        this.found = found;
        if (!this.cy) return;
        this.cy.elements().removeClass('bad warn');
        for (const { node, outcome, kind } of found) {
          this.cy.$id(node).addClass(kind);
          if (outcome) this.cy.elements().filter((x) => [x.id(), x.data('edge')].includes(`${node}:${outcome}`)).addClass(kind);
        }
      },
      /** The findings about one step. */
      about(id) {
        return this.found.filter((f) => f.node === id);
      },
      /** Mark the path an engine trace took; everything it did not touch is dimmed. No trace
       * takes the marks back. */
      trace(t) {
        this.traced = t;
        if (!this.cy) return;
        if (!t) {
          this.cy.elements().removeClass('on dim');
          delete this.fig.dataset.traced;
          return;
        }
        const on = new Set();
        const edges = new Set();
        for (const c of t.cycles) {
          c.path.forEach((s, i) => {
            on.add(s.node);
            if (i + 1 < c.path.length) edges.add(`${s.node}:${s.outcome}`);
          });
        }
        this.light(on, edges, 'dim');
      },
      /** Light these nodes, these edges and the ports they leave from; `rest` is the class of
       * everything else. */
      light(on, edges, rest) {
        this.cy.batch(() => {
          this.cy.elements().removeClass('on dim');
          this.cy.nodes('.node').forEach((n) => n.addClass(on.has(n.id()) ? 'on' : rest));
          const ports = new Set();
          this.cy.edges().forEach((e) => {
            e.addClass(edges.has(e.id()) ? 'on' : rest);
            if (edges.has(e.id())) ports.add(`${e.data('from')}:${e.data('outcome')}`);
          });
          this.cy.nodes('.port').forEach((p) => p.addClass(ports.has(p.data('edge')) ? 'on' : rest));
        });
        this.fig.dataset.traced = String(on.size);
      },
    }));
  });
})();
