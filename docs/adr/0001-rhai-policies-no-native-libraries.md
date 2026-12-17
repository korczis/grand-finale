---
title: "ADR 0001: Rhai for changeable policy, no native dynamic libraries"
description: "Changeable decisions run as sandboxed Rhai pinned by the plan digest; native dynamic libraries are never loaded."
---

# ADR 0001: Rhai for changeable policy, no native dynamic libraries

- **Status:** accepted
- **Date:** 2026-12-17
- **Scope:** `crates/gf-engine/src/policy.rs`, `crates/gf-model/src/plan.rs` (`policies`, `PolicyCall`)

## Context

A plan needs some decisions to stay changeable without recompiling the runtime. Examples: whether to escalate after a missed
cycle, how long friends get, whether a threshold should rise. Those decisions sit next to evidence that may decide a
release, so the mechanism that changes them must not widen what the runtime can do.

Options considered:

1. **Native dynamic libraries** (`dlopen`, `libloading`, a Rust `cdylib` plug-in ABI). They are fast and expressive.
   They also run with the host's full authority (file system, network, memory) and Rust has no stable ABI. A library
   cannot be pinned to what the principal signed in a way the host can check before running it.
2. **WASM components** behind a versioned interface. Isolated and portable, but they need a component runtime and a
   toolchain for authors. A later option for adapters, not for a policy of ten lines.
3. **A separate process** behind a versioned protocol. Strong isolation, operationally heavy for a policy.
4. **Rhai** (MIT/Apache-2.0, pure Rust): an embedded scripting language with no host function unless one is
   registered, and with limits on operations, depth and sizes.

## Decision

- Changeable decisions are Rhai functions in the plan's `policies`. Each is pinned by the plan digest: changing a
  policy is a new plan revision the principal must authorize.
- The engine registers no host function, removes `eval` and module imports, disables `print` and `debug`, and is
  compiled with `no_time`, `no_float` and `only_i64`. Limits: 20,000 operations, 16 call levels, expression depth
  32/16, strings of 256 characters, arrays and maps of 64 items, no modules.
- Functions are called with `eval_ast(false)`, so the script's top-level statements never run.
- The host validates every answer: a route must be one the node declares, a grace period must lie within the node's
  bounds, a threshold may only rise. Any error, limit hit or out-of-bounds answer becomes the outcome `unknown`, and
  `unknown` pauses.
- **No native dynamic library is ever loaded.** Static linking is the default. A future extension point uses a
  versioned WASM or subprocess boundary and gets its own ADR.

## Consequences

- A policy can make a plan more cautious, but it cannot reach outside the evaluator or weaken an invariant. S1, R1,
  evidence verification and the coordination rules live in Rust.
- Policy authors get a small language with explicit inputs (`ctx`): no clock, no I/O, no randomness, so evaluation
  stays deterministic and replayable.
- Rhai is pinned exactly (`=1.27.0`). An upgrade is a reviewed change with the policy tests.

## Evidence

- `crates/gf-engine/src/policy.rs`: limits and the error normalization, with tests (`top_level_statements_never_run`,
  `imports_and_eval_are_unavailable`, `operation_limit_is_an_error_not_a_hang`).
- `crates/gf-engine/tests/semantics.rs`: `policies_only_propose_and_the_host_enforces_bounds`, `two_policies_change_behavior_without_recompiling`.
- `fixtures/scenarios/cautious-policy.scenario.json`: a policy change alters behavior without a Rust change.
