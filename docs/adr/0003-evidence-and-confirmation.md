---
title: "ADR 0003: Evidence binding, deliberate confirmation and the stand-down"
description: "What counts as confirmation, how statements are bound and verified, and how a stand-down orders against an effect."
---

# ADR 0003: Evidence binding, deliberate confirmation and the stand-down

- **Status:** accepted
- **Date:** 2026-12-17
- **Scope:** `crates/gf-model/src/evidence.rs`, `crates/gf-engine/src/eval.rs`

## Context

A missed check-in is a workflow state, never a conclusion about a person. Every way the system could mistake noise for
a decision must be closed. Noise includes:

- automated activity, a mail scanner fetching a link, a reply from an earlier cycle;
- a forged or replayed signature;
- a friend outside the plan;
- a duplicate delivery.

## Decision

- **Deliberate confirmation only.** A reply counts when it answers a fresh challenge of this plan, cycle and purpose,
  on a challenged channel, before the expiry, from the principal. On code channels (e-mail, SMS) it carries the code
  derived from the canonical statement. On signature channels it carries an Ed25519 signature of the registered key.
- **Never confirmation:**
  - activity (recorded and ignored);
  - a link fetch (rejected);
  - malformed input (rejected);
  - a duplicate (counted once at ingestion).
- **Binding.** Every statement names the plan digest, cycle, nonce, purpose and expiry. Each kind has a domain tag:
  `gf.confirm/v1`, `gf.attest/v1`, `gf.ack/v1` and `gf.cancel/v1`. Verification is strict.
- **Host time.** The host assigns position and receive time. A sender's claimed time never places evidence in a
  window. Receive times are monotonic. An entry from the future does not exist yet.
- **Friends attest under their own identity**, separately from node agreement. Only a digest of their basis is
  stored. Conflicting attestations by one friend count as an abstention and a flag.
- **Stand-down.** A signed cancel, or a valid late reply to this cycle's challenge, received at or before the end of the
  hold wins. A tie goes to the stand-down. After the effect it is recorded (`cancel.after_effect`) and undoes nothing.

## Consequences

- Silence alone never confirms anything, and noise never releases anything. The proptest `no_release_without_the_full_path` exercises random noise.
- A principal can always stop a cycle until the hold ends, including with a late reply.

## Evidence

- Fixtures: `forged-and-replayed`, `automated-activity`, `malformed-and-duplicates`, `late-confirmation`,
  `cancel-during-hold`, `cancel-after-effect`, `conflicting-attestations`, `forged-attestations`.
- `crates/gf-engine/tests/semantics.rs`: `cancellation_versus_decision_ordering`.
