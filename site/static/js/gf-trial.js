// A real trial of a connector (parts/connector-trial.html, ADR 0027). The engine makes a fresh
// challenge and later reads the answer with the connector's own code; the message travels in the
// reader's own application. No request, address or storage ever holds the challenge or the answer.
document.addEventListener('alpine:init', () => {
  const hex = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
  /** A plan that hands something over once people agree. One of semantics 2 asks for more than a
   * trial gives: content bound to its digest, several ways to answer, revocation data. */
  const acts = (plans) => plans.find((p) => !p.semantics && p.nodes.some((n) => n.spec.type === 'quorum'));
  const random = () => hex(crypto.getRandomValues(new Uint8Array(16)));
  const now = () => new Date().toISOString().replace(/\.\d+Z$/, 'Z');

  window.Alpine.data('gfTrial', (words, connector, source) => {
    // The trial's plan is no concern of the page's markup, so it is not made reactive.
    let open = null;
    return {
      words,
      state: 'idle',
      opened: false,
      link: '',
      copied: false,
      body: '',
      answer: '',
      verdict: null,
      file: { name: '', digest: '' },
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
          if (words.notice) return void (await (words.file ? this.make(engine, plans) : this.notice(engine, plans)));
          const proof = words.signed ? 'signature' : 'code';
          const reads = (c) => (c.proof || 'code') === proof;
          // An attestation is asked of a friend, on no channel of the person's, by a plan that counts them.
          const plan = words.attests ? acts(plans) : plans.find((p) => p.channels.some(reads));
          const ask = {
            op: 'trial_open', id: connector, plan, channel: words.attests ? '' : plan.channels.find(reads).id,
            random: random(), now: now(),
          };
          await (words.signed ? this.sign(engine, ask) : this.send(engine, ask));
        } catch {
          this.state = 'failed';
        }
      },
      /** The challenge as a message, handed to the reader's own application. */
      async send(engine, ask) {
        open = engine(ask);
        const until = new Date(open.expires_at).toLocaleString(document.documentElement.lang, { dateStyle: 'long', timeStyle: 'short' });
        this.body = words.body.replace('{code}', open.code).replace('{until}', until);
        await this.hand(words.subject);
      },
      /** The message in the reader's own application, or in the share sheet. */
      async hand(subject) {
        const parts = { subject, body: this.body, page: location.origin + location.pathname };
        this.link = words.link.replace(/\{(\w+)\}/g, (_, k) => encodeURIComponent(parts[k]));
        this.show();
        await this.$nextTick();
        if (this.link) this.$root.querySelector('[data-trial-link]').click();
        else await this.share();
      },
      /** The file a publishing connector would hand over, saved on the reader's device. */
      async make(engine, plans) {
        this.file = engine({ op: 'file_open', id: connector, plan: acts(plans), random: random(), now: now() });
        this.body = this.file.body;
        URL.revokeObjectURL(this.link);
        this.link = URL.createObjectURL(new Blob([this.body], { type: this.file.media }));
        this.show();
        await this.$nextTick();
        this.$root.querySelector('[data-trial-link]').click();
      },
      /** The file the reader brought back, by a fingerprint the browser computes itself. */
      async compare(input) {
        const [back] = input.files;
        if (!back) return;
        const digest = hex(new Uint8Array(await crypto.subtle.digest('SHA-256', await back.arrayBuffer())));
        input.value = '';
        this.verdict = digest === this.file.digest ? { outcome: 'confirmed', rule: 'file_whole' } : { outcome: 'refused', rule: 'file_changed' };
      },
      /** The message a sending connector words once a plan that asks people has acted. */
      async notice(engine, plans) {
        const plan = acts(plans);
        const sent = engine({ op: 'notice_open', id: connector, plan, message: words.body, random: random(), now: now() });
        this.body = sent.text;
        await this.hand(sent.subject);
      },
      /** A key made now becomes the person's key in the trial's plan, authorizes that plan and signs
       * its challenge. For an attestation it is a friend's, and signs what the plan asked them. Its
       * private half cannot leave the browser and goes with the page. */
      async sign(engine, ask) {
        let pair;
        try {
          pair = await crypto.subtle.generateKey({ name: 'Ed25519' }, false, ['sign', 'verify']);
        } catch {
          this.state = 'unsupported';
          return;
        }
        const signed = async (text) => hex(new Uint8Array(await crypto.subtle.sign('Ed25519', pair.privateKey, new TextEncoder().encode(text))));
        const key = hex(new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey)));
        open = engine({ ...ask, public_key: key });
        const { plan, channel } = open;
        let { reply } = open;
        let evidence = { type: 'attestation', ...reply, signature: '' };
        if (!reply) {
          const own = engine({ op: 'statement', plan });
          plan.authorization = { verifier: own.signer, digest: own.digest, signature: await signed(own.text) };
          const { cycle, nonce, purpose, expires_at } = engine({ op: 'evaluate', plan, log: [], now: ask.now })
            .requests.find((r) => r.type === 'challenge' && r.channels.includes(channel));
          reply = { cycle, nonce, purpose, verifier: own.signer, expires_at };
          evidence = { type: 'response', channel, ...reply, proof: '' };
        }
        const { text } = engine({ op: 'statement', plan, evidence });
        this.answer = open.carries.replace('{answer}', JSON.stringify({ ...reply, signature: await signed(text) }));
        this.show();
      },
      show() {
        this.opened = true;
        this.state = 'open';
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
        this.verdict = engine(words.notice ? { op: 'notice_judge', sent: this.body, answer: this.answer } : {
          op: 'trial_judge', id: connector, plan: open.plan, channel: open.channel, answer: this.answer, now: now(),
        });
      },
    };
  });
});
