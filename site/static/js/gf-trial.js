// A real trial of a connector (parts/connector-trial.html, ADR 0027). The engine makes a fresh
// challenge and later reads the answer with the connector's own code; the message travels in the
// reader's own application. No request, address or storage ever holds the challenge or the answer.
document.addEventListener('alpine:init', () => {
  const hex = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
  const now = () => new Date().toISOString().replace(/\.\d+Z$/, 'Z');

  window.Alpine.data('gfTrial', (words, connector, source) => {
    // The trial's plan is no concern of the page's markup, so it is not made reactive.
    let open = null;
    return {
      words,
      state: 'idle',
      link: '',
      copied: false,
      body: '',
      answer: '',
      verdict: null,
      /** One action: a new challenge, and the reader's application opened with it. */
      async start() {
        this.state = 'loading';
        this.verdict = null;
        this.answer = '';
        try {
          const [engine, plans] = await Promise.all([
            window.gfEngine(),
            fetch(source).then((r) => (r.ok ? r.json() : Promise.reject(new Error(`HTTP ${r.status}`)))),
          ]);
          const reads = (c) => (c.proof || 'code') === 'code';
          const plan = plans.find((p) => p.channels.some(reads));
          open = engine({
            op: 'trial_open', id: connector, plan, channel: plan.channels.find(reads).id,
            random: hex(crypto.getRandomValues(new Uint8Array(16))), now: now(),
          });
          const until = new Date(open.expires_at).toLocaleString(document.documentElement.lang, { dateStyle: 'long', timeStyle: 'short' });
          this.body = words.body.replace('{code}', open.code).replace('{until}', until);
          const parts = { subject: words.subject, body: this.body, page: location.origin + location.pathname };
          this.link = words.link.replace(/\{(\w+)\}/g, (_, k) => encodeURIComponent(parts[k]));
          this.state = 'open';
          await this.$nextTick();
          if (this.link) this.$root.querySelector('[data-trial-link]').click();
          else await this.share();
        } catch {
          this.state = 'failed';
        }
      },
      /** Hand the message to an application the reader picks; where that cannot be, copy it. */
      async share() {
        this.copied = false;
        try {
          await navigator.share({ text: this.body });
        } catch (e) {
          if (e.name === 'AbortError') return; // the reader closed the sheet; the message is still here
          await navigator.clipboard.writeText(this.body).then(() => { this.copied = true; }, () => {});
        }
      },
      async judge() {
        const engine = await window.gfEngine();
        this.verdict = engine({
          op: 'trial_judge', id: connector, plan: open.plan, channel: open.channel, answer: this.answer, now: now(),
        });
      },
    };
  });
});
