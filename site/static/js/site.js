// Alpine components of the site: theme toggle, search (index loaded on first open) and the
// repository map (ECharts loaded when the map scrolls into view). Registered before Alpine starts.
(() => {
  const base = () => document.body.dataset.base || '/';
  const loaded = {};
  const script = (src) =>
    (loaded[src] ||= new Promise((resolve, reject) => {
      const s = document.createElement('script');
      s.src = src;
      s.onload = resolve;
      s.onerror = () => reject(new Error(`failed to load ${src}`));
      document.head.append(s);
    }));
  const siteDir = (dir) => dir.split('/').filter(Boolean).map((s) => s.replace(/^\.+/, '')).join('/');
  const folderUrl = (dir) => `${base()}en/docs/${dir ? `${siteDir(dir)}/` : ''}`;

  // The language switch keeps what the URL carries beyond the page (a simulation step, an anchor).
  document.addEventListener('click', (e) => {
    const a = e.target.closest && e.target.closest('a[data-lang-switch]');
    if (!a || (!location.search && !location.hash)) return;
    const url = new URL(a.href);
    url.search = location.search;
    url.hash = location.hash;
    a.href = url.href;
  });

  // Code blocks scroll sideways on a phone; a keyboard reaches a scrollable region (WCAG 2.1.1).
  document.addEventListener('DOMContentLoaded', () => {
    // Every code block becomes a macOS-style window: traffic lights, its language, a copy button.
    for (const pre of document.querySelectorAll('.format pre')) {
      const lang = pre.querySelector('code')?.dataset.lang || 'text';
      pre.tabIndex = 0;
      pre.setAttribute('role', 'region');
      pre.setAttribute('aria-label', `Code (${lang})`);
      const frame = document.createElement('figure');
      frame.className = 'not-format my-6 overflow-hidden rounded-base border border-[#30363d] bg-[#0d1117] shadow-xl';
      const bar = document.createElement('figcaption');
      bar.className = 'flex items-center gap-2 border-b border-[#30363d] bg-[#161b22] px-3';
      bar.innerHTML =
        '<span class="h-3 w-3 rounded-full bg-[#ff5f57]"></span><span class="h-3 w-3 rounded-full bg-[#febc2e]"></span>' +
        '<span class="h-3 w-3 rounded-full bg-[#28c840]"></span>' +
        `<span class="ms-2 flex-1 font-mono text-sm text-[#8b949e]">${lang}</span>`;
      const copy = document.createElement('button');
      copy.type = 'button';
      copy.className = 'min-h-11 min-w-11 rounded-base px-2 text-sm text-[#c9d1d9] hover:bg-[#30363d]';
      copy.textContent = 'Copy';
      copy.setAttribute('aria-label', `Copy the ${lang} code`);
      copy.addEventListener('click', async () => {
        await navigator.clipboard.writeText(pre.innerText);
        copy.textContent = 'Copied';
        setTimeout(() => (copy.textContent = 'Copy'), 1500);
      });
      bar.append(copy);
      pre.replaceWith(frame);
      pre.classList.add('m-0', 'rounded-none', 'p-4');
      frame.append(bar, pre);
    }
  });

  // Flowbite marks the closed drawer aria-hidden; make it inert too, so its links leave the tab
  // order while it is closed (WCAG 4.1.2, axe aria-hidden-focus).
  document.addEventListener('DOMContentLoaded', () => {
    const drawer = document.getElementById('sidebar');
    if (!drawer) return;
    const sync = () => {
      const closed = drawer.getAttribute('aria-hidden') === 'true' || !drawer.hasAttribute('aria-modal');
      drawer.inert = closed && getComputedStyle(drawer).display !== 'none' && drawer.getBoundingClientRect().right <= 0;
    };
    new MutationObserver(sync).observe(drawer, { attributes: true, attributeFilter: ['aria-hidden', 'aria-modal', 'class'] });
    sync();
  });

  document.addEventListener('alpine:init', () => {
    const Alpine = window.Alpine;

    Alpine.data('theme', () => ({
      dark: document.documentElement.classList.contains('dark'),
      toggle() {
        this.dark = !this.dark;
        document.documentElement.classList.toggle('dark', this.dark);
        try {
          localStorage.setItem('color-theme', this.dark ? 'dark' : 'light');
        } catch (e) {}
        window.dispatchEvent(new CustomEvent('gf:theme'));
      },
    }));

    Alpine.data('search', () => ({
      shown: false,
      ready: false,
      q: '',
      docs: [],
      async open() {
        this.shown = true;
        this.$nextTick(() => this.$refs.q.focus());
        if (this.ready) return;
        const res = await fetch(`${base()}search_index.${document.documentElement.lang || 'en'}.json`);
        this.docs = await res.json();
        this.ready = true;
      },
      close() {
        this.shown = false;
      },
      get results() {
        const terms = this.q.toLowerCase().split(/\s+/).filter(Boolean);
        if (!terms.length) return [];
        return this.docs
          .map((d) => {
            const title = (d.title || '').toLowerCase();
            const body = `${d.description || ''} ${d.body || ''}`.toLowerCase();
            let score = 0;
            for (const t of terms) {
              if (title.includes(t)) score += 5;
              else if (body.includes(t)) score += 1;
              else return null;
            }
            const text = `${d.description || ''} ${d.body || ''}`;
            const at = Math.max(0, text.toLowerCase().indexOf(terms[0]) - 40);
            return { path: d.path, title: d.title, score, snippet: text.slice(at, at + 140).trim() };
          })
          .filter(Boolean)
          .sort((a, b) => b.score - a.score)
          .slice(0, 20);
      },
    }));

    Alpine.data('repoMap', () => ({
      layouts: ['tree', 'radial', 'treemap'],
      layout: new URLSearchParams(location.hash.slice(1)).get('map') || 'tree',
      chart: null,
      data: null,
      init() {
        if (!this.layouts.includes(this.layout)) this.layout = 'tree';
        const io = new IntersectionObserver((entries) => {
          if (entries.some((e) => e.isIntersecting)) {
            io.disconnect();
            this.load();
          }
        });
        io.observe(this.$refs.chart);
        window.addEventListener('gf:theme', () => this.draw());
        window.addEventListener('resize', () => this.chart && this.chart.resize());
        document.addEventListener('fullscreenchange', () => this.chart && this.chart.resize());
      },
      async load() {
        await script(`${base()}vendor/echarts.min.js`);
        const res = await fetch(`${base()}data/readme-index.json`);
        this.data = await res.json();
        this.chart = window.echarts.init(this.$refs.chart);
        this.chart.on('click', (p) => {
          if (p.data && p.data.dir !== undefined) location.href = folderUrl(p.data.dir);
        });
        this.draw();
      },
      set(l) {
        this.layout = l;
        history.replaceState(null, '', `#map=${l}`);
        this.draw();
      },
      maximize() {
        if (this.$refs.box.requestFullscreen) this.$refs.box.requestFullscreen();
      },
      tree() {
        const byPath = new Map(this.data.folders.map((f) => [f.path, f]));
        const node = (f) => ({
          name: f.path ? f.path.split('/').pop() : f.title,
          dir: f.path,
          value: f.files.length,
          tooltip: f.description,
          children: f.children.map((c) => node(byPath.get(c))),
        });
        return node(byPath.get(''));
      },
      draw() {
        if (!this.chart || !this.data) return;
        const color = getComputedStyle(document.body).color;
        const root = this.tree();
        const tooltip = {
          formatter: (p) => `<b>${p.name}/</b><br>${(p.data.tooltip || '').slice(0, 160)}<br>${p.data.value} file(s)`,
          extraCssText: 'max-width:22rem;white-space:normal',
        };
        const series =
          this.layout === 'treemap'
            ? { type: 'treemap', data: root.children, leafDepth: 2, roam: false, nodeClick: false, breadcrumb: { show: false } }
            : {
                type: 'tree',
                data: [root],
                layout: this.layout === 'radial' ? 'radial' : 'orthogonal',
                orient: 'LR',
                initialTreeDepth: -1,
                symbolSize: 10,
                roam: true,
                expandAndCollapse: false,
                label: { color, position: 'left', verticalAlign: 'middle', align: 'right' },
                leaves: { label: { position: 'right', align: 'left' } },
                lineStyle: { color: '#94a3b8' },
                itemStyle: { color: '#1d4ed8', borderColor: '#1d4ed8' },
              };
        this.chart.setOption({ tooltip, series: [series] }, true);
      },
    }));
  });
})();
