---
schema: adr/v1
id: adr-0018
kind: adr
title: "Every connector runs through one versioned contract, one registry and one guard"
status: accepted
date: 2026-12-19
tags:
  - engine
  - connectors
provenance:
  origin: authored
---

# 18. Every connector runs through one versioned contract, one registry and one guard

- **Status:** accepted. Decided while implementing I0300 on the owner's order of 2026-12-19
  ("implementuj vsechny connectory, pokryj testy, 100 % coverage"). It sends nothing anywhere: a
  connector that sends runs only in a host the person runs, never in the simulator or the public app
  (ADR 0013).
- **Date:** 2026-12-19
- **Scope:** `crates/gf-connect` (new), `registry/connectors/` (unchanged, now checked against the
  crate), the plan issues I0300 to I0365 of milestone M020.

## Context

The catalog in `registry/connectors/` describes 60 connectors, 21 that bring evidence in and 39
that carry an effect out. The engine knows 14 adapters, and `construct()` refuses every one that is
not synthetic. Nothing said what a connector is, what it may do, how its configuration is checked,
or what happens when a provider answers late, twice or never. Each connector would have answered
these questions again, differently.

## Decision

1. **One crate, a pure core.** `gf-connect` holds the contract and does no I/O and reads no
   clock: the host passes the time, the event and a transport. It builds for the browser as well as
   for a host.
2. **A descriptor per connector, versioned.** Id, aliases (the catalog's Czech and English slugs),
   direction, role, the evidence kinds it reads or the intent kinds it executes, the runtimes it may
   run in, limits (body size, calls per minute, attempts), its settings with which are secret, the
   proof an inbound one reads, how long its provider drops a repeated idempotency key, and whether
   it publishes to everyone. `CONTRACT_VERSION` and
   each `config_version` are checked on every call.
3. **The registry is the catalog.** Every catalog connector is in `registry::ALL`, built or pending.
   A pending one names the issue that builds it and what that issue waits for, and declares no
   capability, so it cannot run. A test reads the catalog and refuses a missing, extra or duplicate
   connector, an alias that two connectors answer to, and a role, direction or blocker that differs
   from the catalog and the issue.
4. **A binding beside the plan, not inside it.** The host's configuration of a connector (channels
   or recipients, settings) is a `grand-finale.binding/v1` document pinned to the plan's digest.
   Addresses and credentials appear only as `secret:<name>` references the host resolves, so no
   binding, command, journal or log holds one. The plan format is unchanged, and older plans stay
   valid.
5. **One guard for every entry point.** `Gateway` is the only way to a connector. An adapter sends
   only with a `Grant`, which only the gateway can make (a sealed type: code outside the crate
   cannot build one, proven by a `compile_fail` test). The CLI, API, MCP and WebMCP surfaces are
   to be built on it; none exists yet. It refuses an invalid plan, an unknown or pending connector, a
   runtime the connector does not declare, a binding for another plan revision, and a connector
   over its own rate limit. A flood on one connector leaves the others their share.
6. **Inbound: the host's time, once, and only what is declared.** The receive time is the host's.
   An event earlier than the log's last entry is refused. A second delivery of an event id is
   dropped, and the same id with other content is refused. An adapter that reads a kind it did not
   declare is refused. A body that is not an answer is recorded as `malformed`, never read. The
   evaluator, not the connector, decides whether a reply confirms: a replay, another cycle or
   purpose, or a late reply does not. The journal records the digest of the evidence each event was
   read into. A redelivery whose entry the host's log lacks (the host stopped between the journal
   and its log) returns the entry again, and is a duplicate only once the log holds it. An event's
   origin is verified before it counts against the connector's limit, so forged events cannot
   spend the genuine ones' share. A mail's sender is proven by the provider's DMARC verdict, never
   by its `From` alone.
7. **Outbound: decided again at the decisive moment, intended before it is sent.** The plan is
   evaluated again when an effect is executed, over a log that must hold the evidence of every
   event this gateway admitted (a caller cannot drop a stand-down), and at a moment no earlier than
   the journal's last entry. An effect a stand-down cancelled, or one the plan
   does not authorize at that moment, is refused. Each recipient is its own part. Its intent goes to
   the journal before the request leaves, and its outcome after. A part whose outcome is unknown (a
   lost answer, a 5xx, or a host that stopped after the request may have left) is held until a
   person resolves it. It is never sent again blindly. It is repeated only inside the window in
   which its provider drops a repeated idempotency key: an hour for a Mastodon post, no end for a
   PUT of the same content or a release tag that already exists, none at all for e-mail, SMS, a
   messenger or a webhook. The window runs from the first attempt. A part is keyed by its
   operation (plan, cycle, node, kind and recipient), which a new plan revision keeps, so a
   revision does not repeat what an earlier one sent. Its digest covers the method, the target and
   the body, so a retry to another address, or with other content, needs a new approval. A part
   another worker is sending is left alone for its lease. Every append to the journal is
   conditional on the position its writer has seen, so two hosts over one store cannot both send.
   A provider that only took a request (202) is recorded as `accepted`: not sent again, and not
   reported as delivered.
8. **What a reader may know, and secrets compared but never held.** An inbound connector reads
   one event with a context: its binding, the plan and its digest, the channel, and every
   challenge sent up to the receive time (expired ones included, so a late reply is judged late).
   A code reply is matched against those challenges and never against anything the sender says.
   A provider's request signature (HMAC-SHA256 through RustCrypto's `hmac`) and the registered
   sender are checked against values the host resolves from `secret:` references. The comparison
   takes constant time, and nothing resolved is returned, logged or stored. A host that cannot
   resolve one refuses the event as `unavailable`. A connector that carries attestations,
   acknowledgments or activity names no channel.
9. **A private message, the friends' question and a publication are separate effects.** A
   connector executes only the intent kinds it declares, so no messenger can publish and no
   publisher can message. A publishing connector's binding names no recipients, only a `target`;
   a messaging one names its recipients, and the friends' escalation may name the plan's friends.
   It prepares from the trace that authorized it, so the friends are asked with the escalation's
   nonce and the plan's digest, and a safety notice carries only the words the engine derives
   (ADR 0015). A text the provider would cut is refused, never cut. A signature the host owes a
   receiving workflow is computed from a `secret:` reference, and the key never leaves the host.
10. **One error taxonomy.** validation, denied, transient, permanent, unavailable, rate_limited,
   timed_out and unknown_outcome, each with whether it may be retried unchanged. An HTTP answer maps
   to exactly one outcome.

## Alternatives rejected

- **Connector configuration inside the plan.** Every plan would change format and digest with a
  host's address book, and a public plan would carry it.
- **A connector deciding whether evidence counts.** The evaluator's rules (ADR 0007) and their Lean
  model would then have one copy per connector.
- **Retrying an unknown outcome after a timeout.** The provider may have acted. For a provider
  without idempotency keys, a retry tells a recipient twice.
- **Reusing a contract from elsewhere.** AlgoGlyph (`topo_order`, one-euro) has no connector model.
  Majordomus is the development process, not a runtime. Prismatic has no reusable contract (ADR
  0010).

## Consequences

- Thirty-one connectors are built through it. Sixteen are inbound: e-mail, SMS, phone, Telegram,
  Matrix and team-chat check-ins, a signed webhook, a signed git commit, an event webhook, a
  scheduled heartbeat, two channel-health observers, the coordinators' acknowledgments, and the
  attestations of friends, an emergency contact and an independent witness. Fifteen are
  outbound: a team's notification and escalation, an e-mail, an SMS, a secure messenger, an
  outside workflow, the friends' emergency escalation, and eight publications (a release, Pages, a
  static website, a blog, a social post, a public document, an evidence archive and
  content-addressed storage). The other 29 were pending. Twenty-seven waited for an issue that adds
  what they need to the core: another response proof (I0301), effects for delegation and state
  changes (I0302), or the encrypted bundle and its delivery (I0098, I0303). Two are declined by the
  owner: an outside document is never evidence (ADR 0024, I0304).
- I0302 added the effects for delegation and state change (`Effect::GrantAccess`,
  `TransferOwnership`, `ChangeState`): class C or D by their type, guarded like a release,
  unreachable from a safety trigger, each with its recipients, purpose and reversibility, and
  modelled in Lean (`formal/GrandFinale/GrandFinale/Effects.lean`). Seven connectors of the code
  and secrets groups are built on them: a repository made public, a repository and a domain handed
  to a successor, a collaborator's access, an API token, an SSH key's access and a password
  manager's emergency access. Their safety depends on **signed bindings**, which stay open (below):
  until then the host's unsigned configuration alone says which account receives an access or an
  ownership. So each declares `awaits: [signed-bindings]`, runs only in the simulator against its
  provider's emulator, and its status says `host_accepts: false`; the gateway refuses it on a host.
  `operational` is a stronger word and is false for every connector: it needs a recorded run against
  the real provider (`verified_live`), and none exists. Emulator tests are not such a record.
  That makes 38 built and 22 not built: 20 pending and the 2 declined.
- Every connector has one benchmark, `connector/<id>`, derived from `registry::ALL`
  (`cargo xtask bench`): a built inbound connector reads an event that is not an answer through
  the gateway, a built outbound one executes the effect a fixture plan authorizes against its
  emulator, and a pending one is listed without a figure. CI runs it once per connector and keeps
  the raw samples as the `connector-bench` artifact; a built connector whose benchmark cannot run
  fails the run.
- Tests run every line, region and function of `gf-connect` (`cargo llvm-cov -p gf-connect`). They
  include a property test over any order of provider faults, repeated calls and host restarts. It
  shows that a recipient is never told twice by a provider without idempotency keys, and it fails
  when the hold on a stale send is removed. Another test fails when a lost answer is repeated
  outside its provider's idempotency window.
- What the contract decides is verified at the **emulator** level: `emulator::Emulator` replays
  every answer and fault a provider can give. No connector is verified against a sandbox or a live
  provider, and none is authorized to be.
- An independent review (2026-12-19, PR #144) found what the guards above now close, each with a
  test in `tests/guards.rs` that fails on the code before it. It also found what stays open:
  - **Branch coverage** is not measured: stable Rust does not count branches, and no nightly is
    pinned (taken by the crypto-proofs work).
  - **Signed bindings.** A binding is the host's own configuration and is not signed; a change to
    a target is caught only once a part was intended.
  - **Readiness, timeouts, scopes, cursors, reconciliation, cancellation and shutdown** are not in
    the contract, and an optional operation has no typed "unsupported" answer.
  - **Who may resolve** an unknown part is not checked: `resolve` takes a name, and an answer that
    the provider did not act arms another send.
  - **The response code is not a secret** (ADR 0011): its nonce is derived, so a code proves that
    a challenge was read only together with the channel's own origin check.
  - **Delivery states** are confirmed, accepted, failed and unknown. Rejected is a failure,
    prepared is a command, pending is an intent in flight, and cancelled is a refusal before the
    send; none of these has a state of its own.
