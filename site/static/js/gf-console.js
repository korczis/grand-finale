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

  // Under a checked plan: the same questions put to AlgoGlyph's server, when the reader asks. A new
  // result forgets the old opinion, and an answer that comes late for an old result is dropped.
  window.Alpine.data('gfOpinion', () => ({
    rows: null,
    asking: false,
    problem: '',
    init() {
      this.$watch('result', () => { this.rows = null; this.problem = ''; });
    },
    get askable() {
      return Boolean(this.result?.routes?.effects.length || this.result?.soonest?.length);
    },
    get verdict() {
      return this.rows && (this.rows.every((r) => r.agrees) ? 'agrees' : 'disagrees');
    },
    async ask() {
      const report = this.result;
      this.asking = true;
      this.problem = '';
      let rows = null;
      let problem = '';
      try {
        rows = await (await load()).secondOpinion(JSON.parse(JSON.stringify(report)));
      } catch (e) {
        problem = e.message;
      }
      if (this.result === report) Object.assign(this, { rows, problem });
      this.asking = false;
    },
  }));

  window.Alpine.data('gfTool', (name, types, example) => ({
    name,
    values: {},
    busy: false,
    error: '',
    result: null,
    init() {
      const asked = new URLSearchParams(window.location.search);
      const mine = asked.get('tool') === name;
      const shared = mine && !('plan' in types);
      for (const key of Object.keys(types)) {
        this.values[key] = String((shared ? asked.get(key) : example[key]) ?? '');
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
    get items() {
      const r = this.result ?? {};
      return (r.items ?? r.links ?? []).map((i) => ({ key: `${i.kind}/${i.id}`, title: i.title, text: i.description ?? i.kind, url: i.url }));
    },
    get issues() {
      const r = this.result ?? {};
      return [...(r.errors ?? []), ...(r.warnings ?? [])];
    },
    get digest() {
      if (this.result?.as_published === undefined) return '';
      return { true: 'same', false: 'differs', null: 'partial' }[this.result.as_published];
    },
    async insertSample() {
      await this.attempt(async () => {
        this.values.plan = JSON.stringify(await (await load()).sample(), null, 2);
      });
    },
    async run() {
      // A plan may be private and is long: it never goes into the address.
      const { plan: _, ...shared } = this.args;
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
      this.result = null;
      try {
        await what();
      } catch (e) {
        this.error = e.message;
      }
      this.busy = false;
    },
  }));
});
