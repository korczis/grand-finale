# Adapter Authoring: the Clock, Store and ActionSink traits, the registry, and why real adapters stay inert

Adapters are the typed boundaries between the pure engine and the world: clocks, evidence,
storage, coordination, actions, policy and crypto. The engine itself never touches the world; an
adapter does. **In this release only synthetic adapters run.** Real carriers are registered as
inert: they declare what they would need and refuse to be constructed.

> **Source.** `crates/gf-engine/src/adapters.rs`. That file's registry is the list every generated
> inventory derives from; the table below is a copy of it and is not generated. If the two differ,
> the source wins.
> The reader's version: [Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/) in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| The `Clock`, `Store`, `ActionSink` traits and the synthetic adapters | implemented |
| What the synthetic adapters carry | simulated |
| Real carriers and real actions | proposed (registered inert or planned) |
| A plug-in boundary for third-party adapters | proposed (ADR 0005: a versioned WASM or subprocess boundary, with its own ADR) |

## The traits

| Trait | Contract |
|---|---|
| `Clock` | `now() -> Instant`. The evaluator takes `now` as an argument; this is how a host obtains it. `VirtualClock` is a fixed instant. |
| `Store` | `log()`, `append(entries)` (refuses anything that would rewrite an existing position), `executed()`, `mark_executed(effect_id)`. |
| `ActionSink` | `execute(intent, store) -> bool`: true when executed now, false when the effect id was already executed. Implementations must be idempotent by effect id. |

Helpers: `sync_log(store, log)` brings a store up to a newer log and refuses one whose prefix
differs ("refusing to rewrite history"); `apply_intents(intents, sink, store)` executes every
intent of a trace once per effect id.

## The registry

Each entry has an id, a kind, a `status` field (`synthetic`: runs, no external effect; `inert`:
registered, refuses to run; `planned`), the capabilities it provides and a summary. In the
labels of `project.honest-status`, a `synthetic` adapter is simulated, an `inert` one is documented and
a `planned` one is proposed.

<!-- gf:adapters:begin: written by cargo xtask gen -->

| Id | Kind | `status` field | Provides | Summary |
|---|---|---|---|---|
| `clock.virtual` | clock | synthetic | `clock.virtual` | Virtual time passed in by the caller; no wall clock. |
| `evidence.simulator` | evidence | synthetic | `channel.email.simulated`, `channel.sms.simulated`, `channel.git.simulated`, `channel.social.simulated`, `channel.chain.simulated`, `channel.page.simulated`, `attestation.friends` | Plays principal, friends and monitors from a scenario; signs with published test keys. |
| `crypto.ed25519` | crypto | synthetic | `crypto.ed25519.verify` | Ed25519 strict verification (ed25519-dalek) over GF-CJ1 statements. |
| `crypto.webauthn` | crypto | synthetic | `crypto.webauthn.verify` | Passkey assertions (W3C WebAuthn, ES256 with p256 or EdDSA): challenge, origin, RP ID, user presence and verification, over the statement's digest. |
| `crypto.eip191` | crypto | synthetic | `crypto.eip191.verify` | Ethereum personal_sign (EIP-191): the address recovered with k256 and Keccak-256, a low s only (EIP-2); no chain is read. |
| `crypto.sshsig` | crypto | synthetic | `crypto.sshsig.verify` | SSH-signed git commits: SSHSIG in the git namespace (ssh-key) over the payload git signs, the statement's digest in a trailer. |
| `policy.rhai` | policy | synthetic | `rhai.policy` | Sandboxed Rhai: no imports, eval, clock, I/O; bounded operations and sizes. |
| `coordination.simulated` | coordination | synthetic | `coordination.simulated` | Simulated independent nodes: delays, partitions, stale views, hold votes. |
| `store.memory` | store | synthetic | `store.effect_ledger` | Append-only log and effect ledger in memory (browser, tests). |
| `store.files` | store | synthetic | `store.effect_ledger` | Append-only JSONL log, trace and effect ledger in a local directory (CLI). |
| `action.outbox` | action | synthetic | `effect.simulated_release`, `effect.simulated_notify`, `effect.simulated_publish`, `effect.simulated_safety_notice`, `effect.simulated_grant_access`, `effect.simulated_transfer_ownership`, `effect.simulated_state_change` | Writes simulated effects to a local outbox, once per effect id. |
| `channel.email.smtp` | evidence | inert | none | Real e-mail challenges and replies. Inert: needs carrier health attestation design. |
| `channel.sms.gateway` | evidence | inert | none | Real SMS. Inert: delivery receipts are not yet a verified observation. |
| `channel.git.signed` | evidence | inert | none | Signed responses on a Git host. Inert: key custody and host attestation pending. |
| `channel.social` | evidence | inert | none | Social carriers may carry a signed response; activity never counts. |
| `channel.chain` | evidence | inert | none | A chain may carry a signed response; public metadata leaks timing. |
| `action.encrypted_bundle` | action | planned | none | Recipient-scoped encrypted bundles with threshold key release (ADR 0009). |

<!-- gf:adapters:end -->

`construct(id)` returns the entry only for a synthetic adapter; for any other it fails with
"adapter '<id>' is <status>: it cannot run in this release".

## A connector's own folder

What a connector is, what can be set in it and what its rules refuse stands in
`modules/connectors/<id>/`, not beside the adapter's code. An adapter in `crates/gf-connect` takes
its settings from the constants generated there. How to add or build one is in that folder's
README.

## A connector's trial

A built connector is tried for real in the reader's browser, or its page says why it cannot be
([ADR 0027](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0027-a-connector-is-tried-in-the-readers-browser.md)).
Its own code declares which:

| The connector | Declares | Tried by |
|---|---|---|
| reads an answer to a challenge | `Trial` (`crates/gf-connect/src/trial.rs`) | a message in the reader's own application, or a signature by a key made in the browser |
| sends a notice | `Notice` with the means `message` (`notice.rs`) | the connector's own message, sent by the reader to themselves |
| publishes | `Notice` with the means `file` | the file the connector would publish, saved and compared by its SHA-256 |
| can do none of these in a browser | `untried` in its `module.toml`, in Czech and English | nothing; its page gives the reason |

Every declaration lists what the browser had to skip, and the page shows that list with the verdict.
`cargo xtask gen` refuses a built connector with neither a trial nor a reason, and one with both. A
trial never yields evidence for a journal, and does not make a connector verified against its
provider.

## Capabilities: how a plan meets the registry

The validator infers the capabilities a plan needs from its nodes and channels
(`inferred.capabilities`): `clock.virtual`, `channel.<kind>.simulated` per channel,
`crypto.ed25519.verify` for signature channels and attestations, `crypto.webauthn.verify`,
`crypto.eip191.verify` or `crypto.sshsig.verify` for a channel answered with a response key, `rhai.policy` for any policy
call, `attestation.friends`, `effect.simulated_notify` for an escalation, `coordination.simulated`,
`store.effect_ledger`, and per action the capability of its effect
(`effect.simulated_release`, `effect.simulated_notify`, `effect.simulated_publish` or
`effect.simulated_safety_notice`).
`missing_capabilities(required)` lists those no synthetic adapter provides, so a plan that needs
a real carrier is visibly unrunnable.

## Writing an adapter today

What can be added now is another **synthetic** adapter, for example a different store:

1. Implement the trait (`Store` or `ActionSink`) with no external effect. An `ActionSink` must
   check the effect ledger before executing and record the effect id after.
2. Add a registry entry with status `synthetic`, its kind, the capabilities it provides and a
   one-line summary.
3. Test it: append-only behaviour, idempotency by effect id, refusal to rewrite history (see the
   tests at the end of `adapters.rs`).
4. Keep the engine pure: an adapter is called by a host around `evaluate`, never from inside it,
   and never from a Rhai policy.

A **real** adapter is out of scope for this release. Before one can exist, its inert entry names
what is missing (carrier health attestation, verified delivery receipts, key custody, host
attestation), and each needs its own decision record. ADR 0005 rules out loading native dynamic
libraries at any time; a future extension point uses a versioned WASM or subprocess boundary.
A real adapter will promise only what the service behind it allows.

## Related

[[Coordination and Distribution]] · [[Actions and Recovery]] · [[ADR Index]] ·
[Rust, Rhai and WASM in Mechanisms and principles](https://ifever.dev/en/architecture/rust-rhai-wasm/)
