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
5. **One guard for every entry point.** `Gateway` is the only way to a connector, from the CLI, the
   API, MCP, WebMCP or a library. It refuses an invalid plan, an unknown or pending connector, a
   runtime the connector does not declare, a binding for another plan revision, and a connector
   over its own rate limit. A flood on one connector leaves the others their share.
6. **Inbound: the host's time, once, and only what is declared.** The receive time is the host's.
   An event earlier than the log's last entry is refused. A second delivery of an event id is
   dropped, and the same id with other content is refused. An adapter that reads a kind it did not
   declare is refused. A body that is not an answer is recorded as `malformed`, never read. The
   evaluator, not the connector, decides whether a reply confirms: a replay, another cycle or
   purpose, or a late reply does not.
7. **Outbound: decided again at the decisive moment, intended before it is sent.** The plan is
   evaluated again when an effect is executed. An effect a stand-down cancelled, or one the plan
   does not authorize at that moment, is refused. Each recipient is its own part. Its intent goes to
   the journal before the request leaves, and its outcome after. A part whose outcome is unknown (a
   lost answer, a 5xx, or a host that stopped after the request may have left) is held until a
   person resolves it. It is never sent again blindly. It is repeated only inside the window in
   which its provider drops a repeated idempotency key: an hour for a Mastodon post, no end for a
   PUT of the same content or a release tag that already exists, none at all for e-mail, SMS, a
   messenger or a webhook. A changed effect needs a new approval. A part another worker is sending is
   left alone for its lease.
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
  content-addressed storage). The other 29 are pending. Each waits for an issue that adds what it
  needs to the core: another response proof (I0301), effects for delegation and state changes
  (I0302), the encrypted bundle and its delivery (I0098, I0303), or the owner's decision on outside
  documents (I0304).
- Tests run every line, region and function of `gf-connect` (`cargo llvm-cov -p gf-connect`). They
  include a property test over any order of provider faults, repeated calls and host restarts. It
  shows that a recipient is never told twice by a provider without idempotency keys, and it fails
  when the hold on a stale send is removed. Another test fails when a lost answer is repeated
  outside its provider's idempotency window.
- What the contract decides is verified at the **emulator** level: `emulator::Emulator` replays
  every answer and fault a provider can give. No connector is verified against a sandbox or a live
  provider, and none is authorized to be.
