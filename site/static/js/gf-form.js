// The configuration form of a connector (parts/connector-form.html): one component for every
// connector, driven by the settings its folder declares. The engine itself (`binding_check`, through
// gfEngine in gf-sim.js) judges each change; the plans and the engine load when the form is first
// used. Nothing leaves the browser, and a secret is only ever a name.
document.addEventListener('alpine:init', () => {
  const REF = 'secret:';
  window.Alpine.data('gfForm', (form, source) => ({
    plans: [],
    planId: '',
    planBad: false,
    own: null,
    digests: {},
    channels: [],
    chosen: [],
    addresses: {},
    values: Object.fromEntries(form.settings.map((s) => [s.name, ''])),
    lists: Object.fromEntries(form.settings.filter((s) => s.kind === 'list').map((s) => [s.name, []])),
    state: 'waiting',
    problems: [],
    text: '',
    loading: null,
    init() {
      // The plan list is there by the time the form is read, without loading it on every visit.
      const seen = new IntersectionObserver((entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        seen.disconnect();
        this.start();
      }, { rootMargin: '200px' });
      seen.observe(this.$el);
    },
    /** The example plans, once; a failed load is said and tried again on the next use. */
    start() {
      this.loading ||= fetch(source)
        .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`HTTP ${r.status}`))))
        .then((plans) => {
          this.plans.push(...plans);
          // The first plan this connector has something to do in.
          this.planId ||= (plans.find((p) => this.fits(p)) || plans[0]).id;
          if (this.state === 'failed') this.state = 'waiting';
        })
        .catch(() => {
          this.state = 'failed';
          this.loading = null;
        });
      return this.loading;
    },
    get plan() {
      return this.plans.find((p) => p.id === this.planId);
    },
    /** An example by its name in the page's language, the reader's own plan by the title it has. */
    named(plan) {
      return (plan !== this.own && form.titles[plan.id]) || plan.title;
    },
    fits(plan) {
      if (form.channels) return this.of(plan).length > 0;
      return !form.recipients || plan.recipients?.length > 0;
    },
    /** The channels of a plan whose proof this connector reads. */
    of(plan) {
      return (plan?.channels || []).filter((c) => !form.proof || (c.proof || 'code') === form.proof);
    },
    get readable() {
      return this.of(this.plan);
    },
    /** Who may vouch: every verifier but the person the plan is about. */
    get verifiers() {
      return (this.plan?.verifiers || []).filter((v) => v.role !== 'principal');
    },
    /** Who may be told: the plan's recipients, and the friends an escalation asks. */
    get people() {
      return [...(this.plan?.recipients || []), ...this.verifiers.filter((v) => v.role === 'friend')];
    },
    /** Another plan has other channels and people. */
    choose() {
      this.channels = [];
      this.chosen = [];
      this.addresses = {};
      for (const name of Object.keys(this.lists)) this.lists[name] = [];
      return this.check();
    },
    /** A plan of the reader's own: read here, judged here, kept nowhere. */
    async open(event) {
      const [file] = event.target.files;
      event.target.value = '';
      if (!file) return;
      try {
        const plan = JSON.parse(await file.text());
        const engine = await window.gfEngine();
        if (!engine({ op: 'validate', plan }).ok) throw new Error('invalid');
        await this.start();
        this.plans = [plan, ...this.plans.filter((p) => p.id !== plan.id)];
        this.own = plan;
        delete this.digests[plan.id];
        this.planId = plan.id;
        this.planBad = false;
        await this.choose();
      } catch {
        this.planBad = true;
      }
    },
    /** The binding as the host reads it; what is empty is left out, so `required` can say so. */
    binding(digest) {
      const settings = {};
      for (const s of form.settings) {
        const value = s.kind === 'list' ? this.lists[s.name].join(', ') : this.values[s.name];
        if (value !== '') settings[s.name] = s.kind === 'secret' ? REF + value.trim() : value;
      }
      return {
        schema: form.schema,
        connector: form.connector,
        config_version: form.config_version,
        plan_digest: digest,
        channels: [...this.channels],
        recipients: Object.fromEntries(this.chosen.map((id) => [id, REF + (this.addresses[id] || '').trim()])),
        settings,
      };
    },
    async check() {
      try {
        await this.start();
        const engine = await window.gfEngine();
        const plan = JSON.parse(JSON.stringify(this.plan));
        this.digests[plan.id] ||= engine({ op: 'validate', plan }).digest;
        const binding = this.binding(this.digests[plan.id]);
        const verdict = engine({ op: 'binding_check', plan, binding });
        this.problems = verdict.problems || [];
        this.text = `${JSON.stringify(binding, null, 2)}\n`;
        this.state = verdict.ok ? 'ok' : 'bad';
      } catch {
        this.state = 'failed';
      }
    },
    word(p) {
      return form.problems[p.code] || p.why;
    },
    /** What is wrong with one field, in the reader's language. */
    said(field) {
      const p = this.problems.find((x) => x.field === field);
      return p ? this.word(p) : '';
    },
    /** The label a reader knows a field by. */
    name(field) {
      const id = field.replace(/^recipients\./, '');
      return form.settings.find((s) => s.name === field)?.label || this.people.find((p) => p.id === id)?.label || '';
    },
    /** A configuration that passes, from the settings themselves: each secret under its own name. */
    async fill() {
      await this.start();
      if (!this.plan) return;
      if (form.channels) this.channels = this.readable.slice(0, 1).map((c) => c.id);
      if (form.recipients) {
        this.chosen = this.people.slice(0, form.fill).map((p) => p.id);
        this.addresses = Object.fromEntries(this.chosen.map((id) => [id, `${id}-address`]));
      }
      for (const s of form.settings) {
        if (s.kind === 'list') this.lists[s.name] = this.verifiers.slice(0, 2).map((v) => v.id);
        else this.values[s.name] = s.kind === 'secret' ? `${form.connector}.${s.name}` : s.example || '';
      }
      await this.check();
    },
    async clear() {
      for (const s of form.settings) this.values[s.name] = '';
      await this.choose();
      this.problems = [];
      this.state = 'waiting';
    },
    download() {
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([this.text], { type: 'application/json' }));
      a.download = `${this.planId}.${form.connector}.binding.json`;
      a.click();
      URL.revokeObjectURL(a.href);
    },
  }));
});
