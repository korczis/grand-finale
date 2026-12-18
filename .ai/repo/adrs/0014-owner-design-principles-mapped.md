---
schema: adr/v1
id: adr-0014
kind: adr
title: "The owner's succession design principles, mapped onto the invariants"
status: proposed
date: 2026-12-18
tags:
  - engine
  - product
provenance:
  origin: authored
---

# 14. The owner's succession design principles, mapped onto the invariants

- **Status:** proposed; options 2-4 wait for the owner's decision
- **Date:** 2026-12-18

## Context

The owner holds design principles for succession control that predate this repository. They may
inform this product, but several of them contradict invariants Grand Finale already enforces.
None of them enters the model or the copy without a decision recorded here.

## Mapped: principles that already have a counterpart

| Owner's principle | Grand Finale's counterpart |
|---|---|
| A council of trusted people who can act together | the k-of-n friends' quorum with signed attestations |
| Release in stages, each with its own audience | per-effect policies and conditions, one effect at a time |
| Every state change recorded, replayable, never rewritten | the append-only decision log and the deterministic `evaluate(plan, log, now)` |
| Heartbeats of different strength | detection connectors with their own validity rules and derived status |
| No public dump of the vault; no key held by a third party | ADR 0009: per-recipient encryption, the operator holds ciphertext only |

## Decision

Option 1 below, which this record already names the default: the invariants are kept until the
owner decides otherwise, and options 2 to 4 are not adopted.

## Options for the owner (not adopted)

1. **Keep the invariants (default).** A signed stand-down before the hold ends wins; silence is
   `unknown` and never evidence; there is no fixed delay beyond the plan's own windows.
2. **Irreversible once triggered.** Contradicts the hold (R1): rejected unless the owner decides a
   post-hold phase in which no stand-down is accepted.
3. **Weighted indirect signals** (a bounced mail, no social activity) as evidence. Contradicts
   `silence-is-not-death.v1`: such signals may only be shown as observations, never feed a verdict.
4. **A minimum total delay and a single-guardian pause.** New semantics: a plan-level floor on the
   time from the first missed cycle to any irreversible effect, and a pause any one friend can sign.
   Both are compatible with the invariants and can be added as plan options if the owner decides.

## Consequences

Until the owner decides, only option 1 holds, and the copy states these as the owner's design
principles, never as features.
