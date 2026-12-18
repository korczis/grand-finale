---
schema: adr/v1
id: adr-0008
kind: adr
title: "Unknown is not silence; coordination rounds and partitions"
status: accepted
date: 2026-12-17
tags:
  - engine
provenance:
  origin: authored
---

# 8. Unknown is not silence; coordination rounds and partitions

- **Status:** accepted for the simulation; the production protocol is a design
- **Date:** 2026-12-17
- **Scope:** `crates/gf-engine/src/eval.rs` (windows, quorum, coordination), `crates/gf-engine/src/sim.rs`

## Context

An outage of an SMS gateway, a mail provider or a whole region looks exactly like silence. Independent nodes may see
different prefixes of the evidence log during a network partition, and late events arrive after recovery.

## Decision

- **Verified silence.** A window counts as `elapsed` only when at least `min_healthy_channels` channels report healthy
  and complete coverage for the whole window, with no outage report. Otherwise the outcome is `unknown`, and `unknown`
  pauses. A provider outage alone never authorizes an effect.
- **Friends' quorum:** at least *k* distinct friends with distinct keys attest `no_contact`. A policy may only raise
  *k*.
- **Node agreement.** An action opens rounds. Each round requires `threshold` signed `proceed` acknowledgments bound to
  six values: the plan digest, cycle, action, round, *evidence position* and deadline. The evidence position is the
  count of log entries received when the round opened. A mismatch or a `hold` vote fails the round. After the last
  failed round the plan pauses.
- **Assumptions:** nodes are unavailable or honest with a stale view. Byzantine nodes are bounded by a threshold above
  half, and the validator warns at a threshold ≤ n/2.
- The effect id is stable across rounds: `fx-` plus 16 hex characters of
  `sha256("gf-effect/v1|digest|cycle|node|kind")`. Execution is idempotent by effect id.

## Consequences

What this leaves open, each for a later milestone:

- **Distribution:** the agreement protocol for independent self-hosted deployments, distributed time, and witness
  storage.
- **Keys:** key custody and rotation of friends and nodes.
- **Privacy:** the metadata (timing patterns) that public coordination reveals.

## Evidence

- Fixtures: `channel-outage`, `partition-recovery`, `no-agreement`, `silent-release`.
- `crates/gf-engine/tests/semantics.rs`: `restart_replays_the_log_and_runs_each_effect_once`, `past_decisions_are_stable_as_time_advances`.
