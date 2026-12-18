// "Try it with your own keys" (I0097, ADR 0013): the one path of a plan run with Ed25519 keys this
// browser makes. The browser signs; the Rust engine (window.gfEngine, the same WASM build as every
// simulation) says what is to be signed, verifies it and decides. The private keys cannot be
// exported, live in this page only and go with it. Nothing is sent: time is virtual, the health of
// the channels is a synthetic input and the release stays simulated.
(() => {
  const MINUTE = 60000;
  const hex = (bytes) => [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, '0')).join('');
  const instant = (ms) => new Date(ms).toISOString().replace('.000Z', 'Z');
  const newKey = () => crypto.subtle.generateKey({ name: 'Ed25519' }, false, ['sign', 'verify']);

  function save(name, text, type) {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type }));
    a.download = name;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  document.addEventListener('alpine:init', () => {
    window.Alpine.data('gfKeys', (src) => ({
      // `idle`, `busy`, `ready`, `unsupported` (this browser has no Ed25519) or `error`.
      state: 'idle',
      error: '',
      plan: null,
      // The key pairs, by verifier; kept out of Alpine's reactivity, which cannot hold a CryptoKey.
      keys: null,
      log: [],
      now: '',
      trace: null,
      call: null,

      /** A key for everyone in the plan, the plan signed with the principal's, and the first
       * cycle opened. Asked again, it starts over: the earlier keys are gone. */
      async start() {
        this.state = 'busy';
        this.error = '';
        try {
          await newKey();
        } catch (e) {
          this.state = 'unsupported';
          return;
        }
        try {
          this.call = await window.gfEngine();
          const res = await fetch(src);
          if (!res.ok) throw new Error(`${src}: HTTP ${res.status}`);
          const { plan } = await res.json();
          const keys = { __v_skip: true };
          for (const v of plan.verifiers) {
            keys[v.id] = await newKey();
            v.public_key = hex(await crypto.subtle.exportKey('raw', keys[v.id].publicKey));
          }
          delete plan.authorization;
          const { signer, digest, text } = this.call({ op: 'statement', plan });
          plan.authorization = { verifier: signer, digest, signature: await this.sign(keys[signer], text) };
          Object.assign(this, { plan, keys, log: [], now: plan.nodes.find((n) => n.spec.type === 'schedule').spec.first });
          this.judge();
        } catch (e) {
          this.fail(e);
        }
      },
      fail(e) {
        this.state = 'error';
        this.error = String(e.message || e);
      },
      async sign(pair, text) {
        return hex(await crypto.subtle.sign('Ed25519', pair.privateKey, new TextEncoder().encode(text)));
      },
      receive(source, evidence) {
        this.log.push({ seq: this.log.length, at: this.now, source, evidence });
      },
      /** The engine's decision over everything received so far; the graph shows its path and the
       * step the cycle waits at, or the one it ended in. */
      judge() {
        this.trace = this.call({ op: 'evaluate', plan: this.plan, log: this.log, now: this.now });
        this.state = 'ready';
        this.error = '';
        window.dispatchEvent(new CustomEvent('gf:trace', { detail: this.trace }));
        const { path, result } = this.trace.cycles[0];
        const last = path.at(-1);
        const step = result === 'pending'
          ? { node: this.trace.status.node, edge: `${last.node}:${last.outcome}` } : { node: last.node };
        window.dispatchEvent(new CustomEvent('gf:step', { detail: step }));
      },
      /** The last thing of a kind the engine asked the parties for: challenge, escalation, round. */
      request(type) {
        return this.trace.requests.filter((r) => r.type === type && r.cycle === 0).at(-1);
      },
      /** Where the cycle stands, in the engine's words: what is being waited for, or its end. */
      stage() {
        if (!this.trace) return '';
        const { result } = this.trace.cycles[0];
        if (result === 'paused' && this.trace.events.some((e) => e.rule === 'quorum.conflict')) return 'conflict';
        if (result !== 'pending') return result;
        const kind = this.plan.nodes.find((n) => n.id === this.trace.status.node).spec.type;
        if (kind !== 'action') return kind;
        return this.trace.events.some((e) => e.rule === 'coordination.agreed') ? 'hold' : 'round';
      },
      /** Send evidence ten virtual minutes later, signed by the key it is due from or, when
       * `forged`, by a key made for the attempt. */
      async send(evidence, field, forged = false) {
        try {
          const { signer, text } = this.call({ op: 'statement', plan: this.plan, evidence: { ...evidence, [field]: '' } });
          const pair = forged ? await newKey() : this.keys[signer];
          const signed = { ...evidence, [field]: await this.sign(pair, text) };
          this.now = instant(Date.parse(this.now) + 10 * MINUTE);
          this.receive('browser', signed);
          this.judge();
        } catch (e) {
          this.fail(e);
        }
      },
      /** The principal answers the challenge on the channel that carries a signature. */
      confirm() {
        const { cycle, nonce, purpose, channels, expires_at } = this.request('challenge');
        const channel = channels.find((id) => this.plan.channels.find((c) => c.id === id).proof === 'signature');
        return this.send({ type: 'response', channel, cycle, nonce, purpose, verifier: this.plan.principal.verifier, expires_at }, 'proof');
      },
      async attest(friend, observation, forged = false) {
        const { cycle, nonce, expires_at } = this.request('escalation');
        const basis = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`synthetic basis of observation by ${friend}`));
        await this.send({
          type: 'attestation', friend, cycle, nonce, observation, basis_digest: `sha256:${hex(basis)}`, expires_at,
        }, 'signature', forged);
      },
      /** Every coordinating node signs that it saw the same evidence. */
      async agree() {
        const { cycle, action, round, evidence_position, deadline } = this.request('round');
        const { coordinators } = this.plan.nodes.find((n) => n.id === action).spec.coordination;
        for (const coordinator of coordinators) {
          await this.send({
            type: 'ack', coordinator, cycle, action, round, evidence_position, deadline, vote: 'proceed',
          }, 'signature');
        }
      },
      standDown() {
        return this.send({ type: 'cancel', cycle: 0 }, 'signature');
      },
      /** Nobody does anything until the next deadline the engine is waiting for. */
      wait() {
        this.now = this.trace.status.next_deadline;
        // Silence counts only on channels known to be healthy; here that is a given input. A monitor
        // can report on a window only once it has ended.
        const asked = this.request('challenge');
        if (this.now === asked.expires_at) {
          for (const channel of asked.channels) {
            this.receive('simulator', {
              type: 'channel_health', channel, from: asked.opened_at, to: asked.expires_at, status: 'healthy', complete: true,
            });
          }
        }
        this.judge();
      },
      friends() {
        return this.trace ? this.plan.nodes.find((n) => n.spec.type === 'attestation').spec.friends : [];
      },
      name(id) {
        return this.plan.verifiers.find((v) => v.id === id).label;
      },
      /** What the engine recorded about a friend: that their answers contradict each other, which
       * no later one repairs, else how it took the last one; null before the first. */
      heard(friend) {
        const own = this.log.filter((e) => e.evidence.friend === friend).map((e) => e.seq);
        const events = this.trace.events.filter((e) => own.includes(e.evidence));
        const conflict = events.find((e) => e.rule === 'attestation.conflicting');
        if (conflict) return { rule: conflict.rule, kind: 'conflicting' };
        const last = events.at(-1) || null;
        // A refused message takes nothing from the one accepted before it.
        if (last?.kind === 'rejected' && events.some((e) => e.kind === 'accepted')) return { rule: last.rule, kind: 'kept' };
        return last;
      },
      /** The records a reader follows: what was accepted, refused, decided and produced. */
      record() {
        return this.trace ? this.trace.events.filter((e) => e.cycle === 0) : [];
      },
      file() {
        return `${this.plan.id}.plan.json`;
      },
      cli() {
        return this.plan ? `grand-finale evaluate ${this.file()} evidence.jsonl ${this.now}` : '';
      },
      savePlan() {
        save(this.file(), `${JSON.stringify(this.plan, null, 2)}\n`, 'application/json');
      },
      saveLog() {
        save('evidence.jsonl', this.log.map((e) => `${JSON.stringify(e)}\n`).join(''), 'application/x-ndjson');
      },
    }));
  });
})();
