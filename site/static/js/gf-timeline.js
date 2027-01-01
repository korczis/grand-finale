// The one timeline component of the site (rule project.timelines-are-one-component): any list
// of timed events drawn on a time axis by ECharts, one row per lane, one mark per event whose
// colour and shape both say its kind (so the meaning never rests on colour alone). It is generic:
// `fields` names which property of an event is its id, time, lane, kind and label, `kinds` maps
// a kind to a theme token and a symbol, `words` is a file of names for the lanes. It follows
// the theme, zooms and pans (buttons, Ctrl/Cmd + wheel, a drag), opens full screen, keeps its
// window in the URL, and is chained both ways to a player of the same run (`run`): it marks the
// step a `gf:step` of that run names and asks for the step a reader chooses (`gf:go` with `n` and
// `run`, and `gf:timeline` for anyone else). A step of another run is another event: it marks
// nothing here. The chosen step is said in words under the chart (`chosen`).
// Every method that changes it returns it, so a script can chain calls on `el.__gfTimeline`.
// ECharts loads on use, when the figure nears the viewport.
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
  const FIELDS = { id: 'n', at: 'at', lane: 'node_kind', kind: 'kind', kindLabel: 'kind_label', label: 'label', offset: 'offset', link: 'rule' };

  // Back and forward bring the window and the kinds of that address. The player of the page marks
  // its step on the same event, and a step outside the window moves it, so the charts must hear it
  // first: listeners on the window run in the order they were added, and this one is added before
  // Alpine makes any component.
  const charts = new Set();
  window.addEventListener('popstate', () => charts.forEach((c) => c.restore()));

  document.addEventListener('alpine:init', () => window.Alpine.data('gfTimeline', (events, opts = {}) => ({
    state: 'idle',
    error: '',
    full: false,
    now: 0,
    // Everything the chart keeps is declared here: Alpine writes a name it does not find to the
    // component around, and the player has a `run` of its own.
    f: { ...FIELDS, ...opts.fields },
    kinds: { ...KINDS, ...opts.kinds },
    param: opts.param || 'tl',
    run: opts.run || '',
    names: (lane) => lane,
    events,
    root: null,
    chart: null,
    window: null,
    hidden: null,
    regroup: 0,
    init() {
      // The figure itself: inside a method called from a button, Alpine's $el is that button.
      this.root = this.$el;
      this.root.__gfTimeline = this;
      const io = new IntersectionObserver((seen) => {
        if (!seen.some((s) => s.isIntersecting)) return;
        io.disconnect();
        this.mount();
      }, { rootMargin: '300px' });
      io.observe(this.$el);
      window.addEventListener('gf:step', (ev) => this.mark((ev.detail.run || '') === this.run ? ev.detail.n : 0));
      charts.add(this);
      new MutationObserver(() => this.paint()).observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
    },
    async mount() {
      this.state = 'loading';
      try {
        const [echarts, words] = await Promise.all([load(), opts.words ? fetch(base() + opts.words).then((r) => (r.ok ? r.json() : {})) : {}]);
        this.names = (lane) => words[`${opts.lanePrefix ?? ''}${lane}`] ?? lane;
        const chart = echarts.init(this.$refs.canvas, null, { renderer: 'svg' });
        // Kept out of Alpine's reactivity, like the graph's Cytoscape instance.
        chart.__v_skip = true;
        this.chart = chart;
        chart.on('click', (p) => p.data && this.choose(p.data.id));
        // The legend hides and shows kinds; the hidden ones are kept in the URL with the window,
        // and the marks are grouped again from the events that stay.
        chart.on('legendselectchanged', (p) => {
          this.hidden = Object.keys(p.selected).filter((k) => !p.selected[k]);
          this.remember();
          this.paint();
        });
        // A new window: kept in the URL, and the marks grouped again for it once the reader stops.
        chart.on('datazoom', () => {
          this.remember();
          clearTimeout(this.regroup);
          this.regroup = setTimeout(() => {
            this.window = this.current();
            this.paint();
          }, 150);
        });
        new ResizeObserver(() => chart.resize()).observe(this.$refs.canvas);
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
    /** The ECharts option for the events and the theme as they are now. */
    option() {
      const { f } = this;
      const lanes = [...new Set(this.events.map((e) => e[f.lane]))];
      const [ink, body, line, card] = ['--color-heading', '--color-body', '--color-default', '--color-neutral-primary'].map(token);
      const mark = (kind) => this.kinds[kind] ?? ['--color-heading', 'circle'];
      const kinds = [...new Set(this.events.map((e) => e[f.kind]))];
      const labels = Object.fromEntries(this.events.map((e) => [e[f.kind], e[f.kindLabel]]));
      const hidden = this.hidden ?? this.unwanted();
      // Steps of one lane closer in time than a mark's width at the window shown are one mark, so
      // no two marks overlap; zooming in parts them again. One pass, in the run's order, over the
      // kinds the legend shows: a hidden kind never takes a shown step with it.
      const times = this.events.map((e) => Date.parse(e[f.at]));
      const [lo, hi] = [Math.min(...times), Math.max(...times)];
      const [ws, we] = this.window ?? this.asked();
      const plot = Math.max(200, (this.chart?.getWidth() ?? 800) - 200);
      const near = (((hi - lo) * (we - ws)) / 100 / plot) * 26;
      const groups = [];
      const open = new Map();
      this.events.forEach((e, i) => {
        if (hidden.includes(e[f.kind])) return;
        const g = open.get(e[f.lane]);
        if (g && times[i] - g.t <= near) g.list.push(e);
        else {
          open.set(e[f.lane], { t: times[i], list: [e] });
          groups.push(open.get(e[f.lane]).list);
        }
      });
      const [start, end] = this.window ?? this.asked();
      return {
        animation: !matchMedia('(prefers-reduced-motion: reduce)').matches,
        aria: { enabled: false },
        grid: { left: 8, right: 16, top: 44, bottom: 64, containLabel: true },
        // The real font, not "inherit": ECharts measures the lanes and the legend with it, and a
        // name it measures too short is cut at the edge.
        textStyle: { fontFamily: getComputedStyle(this.$refs.canvas).fontFamily },
        tooltip: {
          trigger: 'item', enterable: true, confine: true, backgroundColor: card, borderColor: line, textStyle: { color: ink, fontSize: 14 },
          // The step's rule is a link in the tooltip, so a mark leads to the page that explains it.
          formatter: ({ data }) => `${data.steps.map((x) => `<strong>${escape(x.id)}. ${escape(x.label)}</strong>${
            x.link ? `<br><a class="gf-tl-link" href="${escape(base() + x.link.path)}">${escape(x.link.title)} →</a>` : ''}<br>${escape(x.kindLabel)} · ${escape(x.offset)}`).join('<br>')}`,
        },
        xAxis: { type: 'time', axisLabel: { color: body, fontSize: 13, hideOverlap: true }, axisLine: { lineStyle: { color: line } }, splitLine: { show: true, lineStyle: { color: line, type: 'dashed' } } },
        yAxis: { type: 'category', inverse: true, data: lanes.map(this.names), axisLabel: { color: ink, fontSize: 13, margin: 18, width: 200, overflow: 'truncate' }, axisLine: { lineStyle: { color: line } }, axisTick: { show: false }, splitLine: { show: true, lineStyle: { color: line } } },
        dataZoom: [
          { type: 'inside', start, end, zoomOnMouseWheel: 'ctrl', moveOnMouseWheel: false, moveOnMouseMove: true, preventDefaultMouseMove: false },
          { type: 'slider', start, end, height: 24, bottom: 12, borderColor: line, fillerColor: `color-mix(in srgb, ${token('--color-brand')} 20%, transparent)`, textStyle: { color: body }, dataBackground: { lineStyle: { color: line }, areaStyle: { color: line } } },
        ],
        legend: {
          type: 'scroll', top: 0, left: 0, itemGap: 16, itemWidth: 14, itemHeight: 14, textStyle: { color: body, fontSize: 13 },
          pageTextStyle: { color: body }, inactiveColor: line,
          selected: Object.fromEntries(hidden.map((k) => [k, false])),
          data: kinds.map((k) => ({ name: k, icon: mark(k)[1], itemStyle: { color: card, borderColor: token(mark(k)[0]), borderWidth: 2 } })),
          formatter: (k) => labels[k] ?? k,
        },
        // Steps of one lane at one instant are one mark (its label "12–15", or "12 +2" when they
        // do not follow each other), so no two marks are ever drawn over each other; its tooltip
        // lists every step it holds with its own kind and time. Steps of one kind keep its colour
        // and shape; steps of several kinds are a mark of their own.
        series: [...kinds, ''].map((kind) => {
          const [color, symbol] = kind ? mark(kind) : SEVERAL;
          return {
            type: 'scatter', name: kind, symbol,
            data: groups.filter((g) => (g.every((x) => x[f.kind] === g[0][f.kind]) ? g[0][f.kind] : '') === kind).map((g) => {
              const e = g[0];
              const ids = g.map((x) => x[f.id]);
              const now = ids.includes(this.now);
              return {
                value: [e[f.at], lanes.indexOf(e[f.lane])], id: e[f.id], ids,
                steps: g.map((x) => this.told(x)),
                symbolSize: now ? 30 : 22,
                itemStyle: { color: card, borderColor: token(color), borderWidth: now ? 4 : 2, shadowBlur: now ? 12 : 0, shadowColor: token(color) },
              };
            }),
            label: { show: true, formatter: ({ data }) => this.numbers(data.ids), color: ink, fontSize: 12, fontWeight: 700 },
            emphasis: { scale: 1.2 },
          };
        }),
      };
    },
    /** The window and the hidden kinds the address names, nothing kept from before. */
    restore() {
      clearTimeout(this.regroup);
      this.window = null;
      this.hidden = null;
      return this.paint();
    },
    /** What is said about an event, wherever it is said. */
    told(e) {
      const { f } = this;
      return { id: e[f.id], label: e[f.label], kindLabel: e[f.kindLabel], offset: e[f.offset], link: e[f.link] };
    },
    /** The step marked now, in words, or null. */
    get chosen() {
      const e = this.events.find((x) => x[this.f.id] === this.now);
      return e ? this.told(e) : null;
    },
    /** Where the marked step's rule is explained. */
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
        const t = Date.parse(e[this.f.at]);
        const times = this.events.map((x) => Date.parse(x[this.f.at]));
        const [lo, hi] = [Math.min(...times), Math.max(...times)];
        const at = hi > lo ? ((t - lo) / (hi - lo)) * 100 : 50;
        const [s, end] = this.current();
        if (at < s || at > end) {
          this.window = this.clamp(at - (end - s) / 2, at + (end - s) / 2);
          this.remember(this.window);
        }
      }
      return this.paint();
    },
    /** The reader chose an event: it is marked here, a player of this run goes to its step, and
     * whoever listens is told. */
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
      const hide = (this.hidden ?? this.unwanted()).join(',');
      if (hide) url.searchParams.set(`${this.param}hide`, hide); else url.searchParams.delete(`${this.param}hide`);
      history.replaceState(history.state, '', url);
      return this;
    },
    /** The arrows choose the step before and after the marked one, Home and End the first and last. */
    key(ev) {
      const ids = this.events.map((e) => e[this.f.id]);
      const at = Math.max(0, ids.indexOf(this.now));
      const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: ids.length - 1 }[ev.key];
      if (to === undefined || ev.ctrlKey || ev.metaKey || ev.altKey) return this;
      ev.preventDefault();
      return this.choose(ids[Math.min(ids.length - 1, Math.max(0, to))]);
    },
    toggleFull() {
      this.full = !this.full;
      this.$nextTick(() => this.chart?.resize());
      return this;
    },
  })));
})();
