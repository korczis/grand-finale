// The console of the API page: one form per tool, generated from the same registry, calling exactly
// what an assistant calls. The last call stays in the address, so it can be shared. The tools, the
// data and the engine are fetched when a tool is first run.
const load = () => import('./gf-webmcp.js');

document.addEventListener('alpine:init', () => {
  // Whether this browser has WebMCP and took the tools.
  window.Alpine.data('gfOffer', () => ({
    state: 'webmcp_off',
    detail: '',
    async init() {
      if (!('toolManager' in window)) return;
      try {
        this.detail = String(await (await load()).offer());
        this.state = 'webmcp_on';
      } catch (e) {
        this.detail = e.message;
        this.state = 'webmcp_failed';
      }
    },
  }));

  // Swagger UI, fetched by the reader's click and not before.
  window.Alpine.data('gfExplorer', () => ({
    state: 'closed',
    error: '',
    async open() {
      this.state = 'loading';
      try {
        await (await import('./gf-explorer.js')).open(this.$refs.ui, this.$root.dataset);
        this.state = 'open';
        this.$refs.ui.focus();
      } catch (e) {
        this.error = e.message;
        this.state = 'failed';
      }
    },
  }));

  // Under a checked plan: the same questions put to AlgoGlyph's server, when the reader asks. A new
  // result forgets the old opinion, and an answer that comes late for an old result is dropped.
  window.Alpine.data('gfOpinion', () => ({
    rows: null,
    verdict: null,
    asking: false,
    problem: '',
    init() {
      this.$watch('result', () => { Object.assign(this, { rows: null, verdict: null, problem: '' }); });
    },
    get askable() {
      return Boolean(this.result?.routes?.effects.length);
    },
    async ask() {
      const report = this.result;
      this.asking = true;
      this.problem = '';
      let found = { rows: null, verdict: null };
      let problem = '';
      try {
        found = await (await load()).secondOpinion(JSON.parse(JSON.stringify(report)));
      } catch (e) {
        problem = e.message;
      }
      if (this.result === report) Object.assign(this, { ...found, problem });
      this.asking = false;
    },
  }));

  window.Alpine.data('gfTool', (name, types, example) => {
    // A document may be private and is long: it never goes into the address.
    const documents = Object.keys(types).filter((k) => !['string', 'integer'].includes(types[k]));
    return {
      name,
      values: {},
      busy: false,
      error: '',
      // The registry's code of a failed call; an error without one is a defect.
      code: '',
      result: null,
      init() {
        const asked = new URLSearchParams(window.location.search);
        const mine = asked.get('tool') === name;
        const shared = mine && !documents.length;
        for (const key of Object.keys(types)) {
          const value = (shared ? asked.get(key) : example[key]) ?? '';
          this.values[key] = typeof value === 'object' ? JSON.stringify(value, null, 2) : String(value);
        }
        if (shared) this.run();
      },
      // The arguments as the tool takes them: an empty field is a parameter left out.
      get args() {
        const given = Object.entries(this.values).filter(([, v]) => v !== '');
        return Object.fromEntries(given.map(([k, v]) => [k, types[k] === 'integer' ? Number(v) : v]));
      },
      get call() {
        return JSON.stringify({ name, arguments: this.args }, null, 2);
      },
      // A list of entries, of connectors, an entry's links, or the one page an answer is about;
      // null for an answer that is none of these, such as a drawing or a trace.
      get listed() {
        const r = this.result ?? {};
        return r.items ?? r.connectors ?? r.links ?? (r.url ? [r] : null);
      },
      get items() {
        return (this.listed ?? []).map((i) => ({ key: `${i.kind}/${i.id}`, title: i.title, text: i.description ?? i.kind ?? i.id, url: i.url }));
      },
      get issues() {
        const r = this.result ?? {};
        const problems = (r.problems ?? []).map((p) => ({ code: p.code, path: p.field, message: p.why }));
        return [...(r.errors ?? []), ...(r.warnings ?? []), ...problems];
      },
      get digest() {
        if (this.result?.as_published === undefined) return '';
        return { true: 'same', false: 'differs', null: 'partial' }[this.result.as_published];
      },
      async insertSample() {
        await this.attempt(async () => {
          const { sample } = await load();
          for (const key of documents) this.values[key] = JSON.stringify(await sample(key), null, 2);
        });
      },
      async run() {
        const shared = Object.fromEntries(Object.entries(this.args).filter(([k]) => !documents.includes(k)));
        const url = new URL(window.location.href);
        url.search = new URLSearchParams({ tool: name, ...shared });
        url.hash = `tool-${name}`;
        window.history.replaceState(null, '', url);
        await this.attempt(async () => {
          this.result = await (await (await load()).tools('console')).call(name, this.args);
        });
      },
      async attempt(what) {
        this.busy = true;
        this.error = '';
        this.code = '';
        this.result = null;
        try {
          await what();
        } catch (e) {
          this.error = e.message;
          this.code = e.code ?? 'defect';
        }
        this.busy = false;
      },
    };
  });
});
