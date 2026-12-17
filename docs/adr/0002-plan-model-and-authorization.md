---
title: "ADR 0002: One plan model, canonical digest and authorized revisions"
description: "A typed acyclic plan per cycle, GF-CJ1 canonical JSON, a digest without layout, static S1 and runtime R1."
---

# ADR 0002: One plan model, canonical digest and authorized revisions

- **Status:** accepted
- **Date:** 2026-12-17
- **Scope:** `crates/gf-model` (`plan.rs`, `canonical.rs`, `validate.rs`, `crypto.rs`)

## Context

The editor, the CLI, the runtime, the schemas and the site must read the same plan. A visual form must never be the
place where authority is decided. A signature must cover what changes behavior, and nothing the user only rearranges.

## Decision

- **One versioned document**, `grand-finale.plan/v1`. Every struct uses `deny_unknown_fields`. A plan is a typed,
  acyclic graph of **one cycle**. Recurrence lives in the `schedule` node, never in an edge.
- **Declared, inferred, derived, enforced.** The principal declares fields. The validator infers the node order (Kahn's
  order through AlgoGlyph's `workflow::planner::topo_order`), required capabilities, implicit pauses and unreachable
  nodes. `cargo xtask gen` derives schemas, fixtures and the site. The runtime enforces invariants, never a form.
- **GF-CJ1** is a canonical JSON profile: RFC 8785 restricted to integers, with sorted keys and minimal escapes. The
  plan digest is `sha256:` over GF-CJ1 of the plan without `authorization` and without each node's `ui`. Moving a box in
  the editor changes no digest.
- **Authorization:** the principal signs the statement `gf.plan/v1` naming the digest with Ed25519. The runtime refuses
  to act on an unauthorized or stale revision and pauses (`plan.unauthorized`).
- **S1 (static):** every path from the schedule to an `action` passes `window` by `elapsed` and `quorum` by `met`, and
  takes no `unknown` edge. **R1 (runtime)** re-checks the path a cycle actually took.

## Consequences

- An unsafe graph is refused before it can run (`unsafe_path`). A bypass of validation is still caught by R1.
- Riskier changes (a shorter window, a lower threshold, an added action or friend, a script change) will need a
  cooling-off period, a second channel and notice before they take effect at the next cycle. This is recorded as
  roadmap work. Today any content change simply invalidates the signature.

## Evidence

- `crates/gf-model/src/validate.rs`, `crates/gf-model/src/canonical.rs`.
- `crates/gf-engine/tests/semantics.rs`: `static_invariant_s1_refuses_unsafe_graphs`,
  `unauthorized_or_stale_revisions_pause`, `runtime_invariant_r1_holds_even_if_validation_is_bypassed`.
