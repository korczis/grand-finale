// The one timeline component of the site: any timed events on a time axis, drawn by ECharts, which
// loads when the figure nears the viewport. What it must do, and its options, are in the rule
// project.timelines-are-one-component. Every method that changes it returns it, so a script can
// chain calls on `el.__gfTimeline`.
(() => {
  const base = () => document.body.dataset.base || '/';
  let library = null;
  const load = () => {
    library ??= new Promise((resolve, reject) => {
      const s = document.createElement('script');
      s.src = `${base()}vendor/echarts.min.js`;
      s.onload = () => resolve(window.echarts);
      s.onerror = () => {
        library = null;
        reject(new Error(`${s.src}: not loaded`));
      };
      document.head.append(s);
    });
    return library;
  };
  const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const escape = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const KINDS = {
    accepted: ['--color-fg-success', 'circle'], request: ['--color-fg-brand', 'circle'],
    policy: ['--color-fg-purple', 'circle'], status: ['--color-body-subtle', 'circle'],
    rejected: ['--color-fg-danger', 'rect'], ignored: ['--color-body-subtle', 'rect'],
    intent: ['--color-fg-warning', 'diamond'], late: ['--color-fg-warning', 'diamond'],
  };
  // Events of several kinds at one place: a mark of its own, for it is none of their kinds.
  const SEVERAL = ['--color-heading', 'roundRect'];
  // How much of its width a shape offers a label of this height; a rectangle offers all of it.
  const INSIDE = { circle: 0.85, diamond: 0.5 };
  let pen = null;
  const measure = (text, font) => {
    pen ??= document.createElement('canvas').getContext('2d');
    pen.font = font;
    return pen.measureText(text).width;
  };
  const MINUTE = 60e3;
  /** A time since the first step, as the run's list writes it: "+10d1h", "+45m", "+0m". */
  const since = (ms) => {
    const m = Math.round(ms / MINUTE);
    const parts = [[Math.floor(m / 1440), 'd'], [Math.floor(m / 60) % 24, 'h'], [m % 60, 'm']].filter(([n]) => n);
    return `+${parts.map((p) => p.join('')).join('') || '0m'}`;
  };
  /** The labels of the axis, those of the window only: the closest round times that stand apart. */
  const STEPS = [1, 2, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1440, 2880, 4320, 5760, 7200, 10080];
  const ticks = (from, to, plot, size) => {
    const first = (step) => Math.ceil(from / step);
    const all = (step) => Array.from({ length: Math.floor(to / step) - first(step) + 1 }, (_, i) => (first(step) + i) * step);
    const fits = (step) => {
      const apart = (step / (to - from)) * plot;
      return apart >= 24 && all(step).every((v) => size(since(v)) + 8 <= apart);
    };
    let step = STEPS.map((m) => m * MINUTE).find(fits);
    // A run of many months: weeks, doubled until they fit.
    for (step ??= STEPS.at(-1) * 2 * MINUTE; !fits(step);) step *= 2;
    return all(step);
  };
  const FIELDS = { id: 'n', at: 'at', lane: 'node_kind', kind: 'kind', kindLabel: 'kind_label', label: 'label', offset: 'offset', link: 'rule', cycle: 'cycle' };

  // The charts must hear Back and Forward before the page's player does, for the step it marks may
  // move the window: this listener is added before Alpine makes any component.
  const charts = new Set();
  window.addEventListener('popstate', () => charts.forEach((c) => c.restore()));

  document.addEventListener('alpine:init', () => window.Alpine.data('gfTimeline', (events, opts = {}) => ({
    state: 'idle',
    error: '',
    full: false,
    now: 0,
    // All it keeps is declared here: Alpine writes an unknown name to the component around.
    f: { ...FIELDS, ...opts.fields },
    kinds: { ...KINDS, ...opts.kinds },
    param: opts.param || 'tl',
    run: opts.run || '',
    names: (lane) => lane,
    events,
    root: null,
    chart: null,
    window: null,
    hidden: [],
    regroup: 0,
    undo: [],
    gone: false,
    behind: [],
    init() {
      // In a method called from a button, Alpine's $el is that button.
      this.root = this.$el;
      this.root.__gfTimeline = this;
      this.hidden = this.unwanted();
      const io = new IntersectionObserver((seen) => {
        if (!seen.some((s) => s.isIntersecting)) return;
        io.disconnect();
        this.mount();
      }, { rootMargin: '300px' });
      io.observe(this.$el);
      const step = (ev) => this.mark((ev.detail.run || '') === this.run ? ev.detail.n : 0);
      window.addEventListener('gf:step', step);
      charts.add(this);
      const theme = new MutationObserver(() => this.paint());
      theme.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
      this.undo = [() => io.disconnect(), () => window.removeEventListener('gf:step', step), () => charts.delete(this), () => theme.disconnect()];
    },
    /** Taken off the page, it leaves nothing that still listens, observes or waits. */
    destroy() {
      this.gone = true;
      clearTimeout(this.regroup);
      if (this.full) this.cover(false);
      for (const end of this.undo) end();
      this.chart = null;
      delete this.root.__gfTimeline;
    },
    async mount() {
      this.state = 'loading';
      try {
        const [echarts, words] = await Promise.all([load(), opts.words ? fetch(base() + opts.words).then((r) => (r.ok ? r.json() : {})) : {}]);
        if (this.gone) return;
        this.names = (lane) => words[`${opts.lanePrefix ?? ''}${lane}`] ?? lane;
        const chart = echarts.init(this.$refs.canvas, null, { renderer: 'svg' });
        // Kept out of Alpine's reactivity, like the graph's Cytoscape instance.
        chart.__v_skip = true;
        this.chart = chart;
        chart.on('click', (p) => p.data && this.choose(p.data.id));
        // The marks are grouped again once the reader stops.
        chart.on('datazoom', () => {
          this.remember();
          clearTimeout(this.regroup);
          this.regroup = setTimeout(() => {
            this.window = this.current();
            this.paint();
          }, 150);
        });
        const size = new ResizeObserver(() => {
          chart.resize();
          this.paint();
        });
        size.observe(this.$refs.canvas);
        this.undo.push(() => size.disconnect(), () => chart.dispose());
        this.paint();
        this.state = 'ready';
        this.root.dataset.ready = '';
      } catch (e) {
        this.state = 'error';
        this.error = String(e.message || e);
      }
    },
    /** The window the URL keeps, in percent of the whole run; the whole run without one. */
    asked() {
      const [a, b] = (new URLSearchParams(location.search).get(this.param) || '').split('-').map(Number);
      return a >= 0 && b <= 100 && a < b ? [a, b] : [0, 100];
    },
    /** The kinds the URL hides (`tlhide=rejected,intent`). */
    unwanted() {
      return (new URLSearchParams(location.search).get(`${this.param}hide`) || '').split(',').filter(Boolean);
    },
    /** The kinds of the run, for the buttons above the drawing. */
    get legend() {
      const { f } = this;
      const names = new Map(this.events.map((e) => [e[f.kind], e[f.kindLabel]]));
      return [...names].map(([kind, label]) => {
        const [color, shape] = this.look(kind);
        return { kind, label, color, shape, on: !this.hidden.includes(kind) };
      });
    },
    look(kind) {
      return this.kinds[kind] ?? ['--color-heading', 'circle'];
    },
    toggle(kind) {
      this.hidden = this.hidden.includes(kind) ? this.hidden.filter((k) => k !== kind) : [...this.hidden, kind];
      return this.remember().paint();
    },
    /** The axis and, in percent, where an event stands on it: events at one time in the middle.
     * The drawing and the window both read it here. */
    scale() {
      const times = this.events.map((e) => Date.parse(e[this.f.at]));
      const lo = Math.min(...times);
      const run = times.length ? Math.max(...times) - lo : 0;
      const span = run || MINUTE / 2;
      const from = run ? 0 : -span / 2;
      return { lo, span, from, at: (e) => ((Date.parse(e[this.f.at]) - lo - from) / span) * 100 };
    },
    /** The ECharts option for the events and the theme as they are now. */
    option() {
      const { f, hidden } = this;
      const lanes = [...new Set(this.events.map((e) => e[f.lane]))];
      const [ink, body, line, card] = ['--color-heading', '--color-body', '--color-default', '--color-neutral-primary'].map(token);
      const kinds = [...new Set(this.events.map((e) => e[f.kind]))];
      const { lo, span, from, at } = this.scale();
      const [start, end] = this.window ?? this.asked();
      // The real font, not "inherit": a name measured too short is cut at the edge.
      const { fontFamily } = getComputedStyle(this.$refs.canvas);
      // A mark is as wide as its label needs in its shape.
      const wide = (m) => {
        const symbol = m.kind ? this.look(m.kind)[1] : SEVERAL[1];
        return Math.max(22, Math.ceil(measure(this.numbers(m.ids), `700 12px ${fontFamily}`) / (INSIDE[symbol] ?? 1)) + 8);
      };
      // Steps of one lane whose marks would touch are one mark. A hidden step never takes a shown one
      // with it, nor one outside the window one inside: a mark stands where its first step is.
      const side = (p) => (p < start - 1e-6 ? -1 : Number(p > end + 1e-6));
      const placed = (plot) => {
        const rows = new Map(lanes.map((lane) => [lane, []]));
        this.events.forEach((e) => {
          if (hidden.includes(e[f.kind])) return;
          const row = rows.get(e[f.lane]);
          const x = ((at(e) - start) / (end - start)) * plot;
          row.push({ x, side: side(at(e)), value: [Date.parse(e[f.at]) - lo, lanes.indexOf(e[f.lane])], kind: e[f.kind], ids: [e[f.id]], steps: [this.told(e)] });
          while (row.length > 1) {
            const [m, next] = row.slice(-2);
            if (m.side !== next.side || next.x - m.x >= (wide(m) + wide(next)) / 2 + 6) break;
            row.pop();
            m.ids.push(...next.ids);
            m.steps.push(...next.steps);
            if (m.kind !== next.kind) m.kind = '';
          }
        });
        return [...rows.values()].flat();
      };
      // The room before the axis and after it: what the marks at either end reach over.
      const left = 8 + Math.min(200, Math.max(0, ...lanes.map((lane) => measure(this.names(lane), `13px ${fontFamily}`))));
      const room = (marks, plot) => [(m) => m.x, (m) => plot - m.x].map((clear) => Math.ceil(Math.max(16, ...marks
        .filter((m) => !m.side).map((m) => wide(m) / 2 + 12 - clear(m)))));
      const width = this.chart.getWidth() - left;
      // A figure in a closed view has no width; it is painted again when it opens.
      const plot = Math.max(120, width - room(placed(width - 32), width - 32).reduce((x, y) => x + y));
      const groups = placed(plot);
      const [before, after] = room(groups, plot);
      const [first, last] = [start, end].map((p) => Math.round(from + (span * p) / 100));
      const size = (text) => measure(text, `13px ${fontFamily}`);
      const round = ticks(first, last, plot, size);
      // Where each cycle of several opens: a line with its name. Where the names would touch or be cut,
      // the word stands once beside the lanes and a line has its number.
      const opens = new Map();
      for (const e of this.events) if (!opens.has(e[f.cycle])) opens.set(e[f.cycle], Date.parse(e[f.at]) - lo);
      const named = (word) => {
        let free = 0;
        return [...opens].map(([cycle, xAxis]) => {
          const name = word + cycle;
          const x = ((xAxis - first) / (last - first)) * (width - before - after);
          const show = x >= free && x + size(name) <= width - before;
          if (show) free = x + size(name) + 8;
          return { name, xAxis, label: { show } };
        });
      };
      let cycles = opens.size < 2 ? [] : named(`${opts.cycle} `);
      const short = cycles.some((c) => !c.label.show);
      if (short) cycles = named('');
      return {
        animation: !matchMedia('(prefers-reduced-motion: reduce)').matches,
        aria: { enabled: false },
        grid: { left: 8, right: after, top: cycles.length ? 32 : 12, bottom: 64, containLabel: true },
        textStyle: { fontFamily },
        tooltip: {
          trigger: 'item', enterable: true, confine: true, backgroundColor: card, borderColor: line, textStyle: { color: ink, fontSize: 14 },
          formatter: ({ data }) => `${data.steps.map((x) => `<strong>${escape(x.id)}. ${escape(x.label)}</strong>${
            x.link ? `<br><a class="gf-tl-link" href="${escape(base() + x.link.path)}">${escape(x.link.title)} →</a>` : ''}<br>${escape(x.kindLabel)} · ${escape(x.offset)}`).join('<br>')}`,
        },
        // The round times are named one by one: ECharts counts its own from the window's edge.
        xAxis: { type: 'value', min: from, max: from + span, axisTick: { customValues: round }, axisLabel: { color: body, fontSize: 13, customValues: round, formatter: (v) => since(v) }, axisLine: { lineStyle: { color: line } }, splitLine: { show: true, lineStyle: { color: line, type: 'dashed' } } },
        yAxis: { type: 'category', inverse: true, name: short ? opts.cycle : '', nameLocation: 'start', nameGap: 5, nameTextStyle: { color: ink, fontSize: 13, align: 'right', padding: [0, before, 0, 0] }, data: lanes.map(this.names), axisLabel: { color: ink, fontSize: 13, margin: before, width: 200, overflow: 'truncate' }, axisLine: { lineStyle: { color: line } }, axisTick: { show: false }, splitLine: { show: true, lineStyle: { color: line } } },
        dataZoom: [
          { type: 'inside', start, end, zoomOnMouseWheel: 'ctrl', moveOnMouseWheel: false, moveOnMouseMove: true, preventDefaultMouseMove: false },
          { type: 'slider', start, end, height: 24, bottom: 12, showDataShadow: false, labelFormatter: (v) => since(v), borderColor: line, fillerColor: `color-mix(in srgb, ${token('--color-brand')} 20%, transparent)`, textStyle: { color: body } },
        ],
        series: [...kinds, ''].map((kind) => {
          const [color, symbol] = kind ? this.look(kind) : SEVERAL;
          return {
            type: 'scatter', name: kind, symbol,
            data: groups.filter((m) => m.kind === kind).map((m) => {
              const { value, ids, steps } = m;
              const now = ids.includes(this.now);
              return {
                value, id: ids[0], ids, steps,
                symbolSize: [wide(m) + (now ? 4 : 0), now ? 26 : 22],
                // Opaque, or its own glow shows through it and the number loses contrast.
                itemStyle: { opacity: 1, color: card, borderColor: token(color), borderWidth: now ? 3 : 2, shadowBlur: now ? 12 : 0, shadowColor: token(color) },
              };
            }),
            label: { show: true, formatter: ({ data }) => this.numbers(data.ids), color: ink, fontSize: 12, fontWeight: 700 },
            emphasis: { scale: 1.2 },
            markLine: kind ? null : { z: 1, silent: true, animation: false, symbol: 'none', data: cycles, lineStyle: { color: ink, type: 'solid', width: 1 }, label: { position: 'start', align: 'left', formatter: '{b}', color: ink, fontSize: 13, fontFamily } },
          };
        }),
      };
    },
    /** The window and the hidden kinds the address names. */
    restore() {
      clearTimeout(this.regroup);
      this.window = null;
      this.hidden = this.unwanted();
      return this.paint();
    },
    told(e) {
      const { f } = this;
      return { id: e[f.id], label: e[f.label], kindLabel: e[f.kindLabel], offset: e[f.offset], link: e[f.link] };
    },
    get chosen() {
      const e = this.events.find((x) => x[this.f.id] === this.now);
      return e ? this.told(e) : null;
    },
    get reason() {
      return this.chosen?.link ? base() + this.chosen.link.path : null;
    },
    /** The steps of one mark: "7", "12–15" when they follow each other, else "12 +2". */
    numbers(ids) {
      if (ids.length === 1) return String(ids[0]);
      return ids.at(-1) - ids[0] === ids.length - 1 ? `${ids[0]}–${ids.at(-1)}` : `${ids[0]} +${ids.length - 1}`;
    },
    paint() {
      this.chart?.setOption(this.option(), true);
      return this;
    },
    /** Other events, the same fields: a script draws another run without a new component. */
    show(list) {
      this.events = list;
      this.hidden = [];
      this.window = null;
      return this.paint();
    },
    /** The step a player is on: marked, and brought into the window if it is outside it. */
    mark(n) {
      this.now = n;
      const e = this.events.find((x) => x[this.f.id] === n);
      if (e && this.chart) {
        const at = this.scale().at(e);
        const [s, end] = this.current();
        if (at < s || at > end) {
          this.window = this.clamp(at - (end - s) / 2, at + (end - s) / 2);
          this.remember(this.window);
        }
      }
      return this.paint();
    },
    /** The reader chose an event: a player of this run goes to its step, other listeners are told. */
    choose(n) {
      this.mark(n);
      const detail = { n, run: this.run };
      window.dispatchEvent(new CustomEvent('gf:go', { detail }));
      window.dispatchEvent(new CustomEvent('gf:timeline', { detail }));
      return this;
    },
    current() {
      const z = this.chart?.getOption().dataZoom?.[0];
      return z ? [z.start, z.end] : this.asked();
    },
    clamp(a, b) {
      const w = Math.min(100, Math.max(2, b - a));
      const s = Math.min(100 - w, Math.max(0, a));
      return [s, s + w];
    },
    zoom(by) {
      const [s, e] = this.current();
      const c = (s + e) / 2;
      const half = ((e - s) * by) / 2;
      this.window = this.clamp(c - half, c + half);
      this.remember(this.window);
      return this.paint();
    },
    reset() {
      this.window = [0, 100];
      this.remember(this.window);
      return this.paint();
    },
    /** The window in the URL, so a link opens the same part of the run. */
    remember(w = this.current()) {
      const [s, e] = w.map(Math.round);
      const url = new URL(location.href);
      if (s <= 0 && e >= 100) url.searchParams.delete(this.param); else url.searchParams.set(this.param, `${s}-${e}`);
      const hide = this.hidden.join(',');
      if (hide) url.searchParams.set(`${this.param}hide`, hide); else url.searchParams.delete(`${this.param}hide`);
      history.replaceState(history.state, '', url);
      return this;
    },
    key(ev) {
      const ids = this.events.map((e) => e[this.f.id]);
      const at = Math.max(0, ids.indexOf(this.now));
      const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: ids.length - 1 }[ev.key];
      if (to === undefined || !ids.length || ev.ctrlKey || ev.metaKey || ev.altKey) return this;
      ev.preventDefault();
      return this.choose(ids[Math.min(ids.length - 1, Math.max(0, to))]);
    },
    toggleFull() {
      this.full = !this.full;
      this.cover(this.full);
      this.$nextTick(() => {
        this.chart?.resize();
        // Inside when opened, back on the button that opened it when closed.
        this.root.querySelector('[data-tl-full]').focus({ preventScroll: true });
      });
      return this;
    },
    /** Nothing behind a full screen takes the focus or scrolls; then all is as before. */
    cover(on) {
      document.documentElement.classList.toggle('overflow-hidden', on);
      if (on) {
        for (let el = this.root; el !== document.body; el = el.parentElement) {
          this.behind.push(...[...el.parentElement.children].filter((x) => x !== el && !x.inert));
        }
      }
      for (const x of on ? this.behind : this.behind.splice(0)) x.inert = on;
    },
  })));
})();
