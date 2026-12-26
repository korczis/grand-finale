# Rhai Policy Sandbox: where policies are called, the ctx they get, the limits, and the bounds the host enforces

A plan's `policies` are Rhai sources, compiled by the host in `crates/gf-engine/src/policy.rs`
and called at three points of a cycle: a `branch` route, a `grace` length and a quorum `raise`.
Each call gets a read-only `ctx` map, runs in an engine with no registered host function and
bounded operations and sizes, and returns a proposal the host checks against the plan's bounds.
**A policy proposes; the host enforces.** Any failure is the outcome `unknown`, so a policy
cannot weaken an invariant or reach outside the evaluator.

This follows two principles of [Saltzer and Schroeder, 1975](#ref-saltzer-1975): least privilege, so a policy holds no capability at all, and
fail-safe defaults, so what is not explicitly allowed ends as `unknown`.

> **Source.** The policy host is `crates/gf-engine/src/policy.rs` and the fixture policies are
> `fixtures/policies/*.rhai`. The decision is
> [ADR 0005](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0005-rhai-policies-no-native-libraries.md).
> The reader's version: [Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/) in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| Sandboxed policy host, bounds checks, error normalization | implemented |
| The decisions policies make in the fixtures | simulated |
| Policies from a source other than the authorized plan | proposed (none exists; no native library is ever loaded) |

## Where a policy is called

A plan names a function with `{"policy": "<policy id>", "function": "<name>"}`. Three node fields
take such a call. The host builds `ctx` from validated state: never evidence payloads, keys or
addresses. The host type allows integers, strings, booleans and lists of strings. At the
three call sites below every value is an integer; a connector's rules also get lists.

| Call site | Must return | `ctx` keys | The host accepts |
|---|---|---|---|
| `call` of a `branch` | a string | `cycle`, `missed_cycles`, `channels_healthy`, `channels_total`, `activity`, `rejected` | one of the node's declared `routes` |
| `grace` of an `attestation` | an integer (hours) | `cycle`, `missed_cycles`, `friends`, `default_grace_hours` | `min_grace <= hours <= max_grace` |
| `raise` of a `quorum` | an integer | `cycle`, `friends`, `threshold`, `missed_cycles` | `threshold <= value <= friends` (it may only raise) |

`channels_healthy`, `channels_total`, `activity` and `rejected` describe the window that just
ended: channels verified healthy for the whole window, channels challenged, activity entries
seen and entries rejected. A copy of an entry that an earlier window rejected is rejected again by
each window that reads it; within one window it counts once. `missed_cycles` counts consecutive missed cycles; a confirmed or
stood-down cycle resets it.

Anything else becomes the outcome `unknown`, and unknown pauses: a compile error, a missing
function, a wrong return type, a limit hit, or an answer outside the bounds. The trace records
the rule `rhai.<policy>.<function>` with the decision; for a call that failed the reason is appended to
it (`rhai.<policy>.<function>.<code>`).

## The sandbox

From `policy.rs` and ADR 0005:

- No host function is registered: no file system, network, shell, credentials, clock or
  randomness exist in the engine at all.
- `eval` and module imports are removed; `print` and `debug` do nothing. Rhai is compiled with
  `no_time`, `no_float` and `only_i64`, so there are no timestamps and no floating point.
- Functions are called with `eval_ast(false)`: top-level statements of a module never run, and a
  function sees no global scope. Every call is a pure function of `ctx`.
- Strict variables: an undeclared name is a compile error.
- Rhai is pinned exactly (`=1.27.0`).

| Limit | Value |
|---|---|
| Operations per call | 20,000 |
| Call depth | 16 |
| Expression depth (global / in functions) | 32 / 16 |
| String size | 256 |
| Array and map size | 64 items |
| Modules | 0 |
| Policy source | 16 KiB |

Policy error codes: `compile`, `missing_function`, `operation_limit`, `size_limit`,
`depth_limit`, `module_refused`, `wrong_type`, `runtime`, and `missing_policy` when the plan
names a policy it does not declare.

## The fixture policies

`fixtures/policies/escalate.rhai`, used by the `journalist` plan:

```rhai
// policy.escalate v1: escalate to friends as soon as one window elapses with verified silence.
// Functions only; the host calls them with a ctx map and enforces every answer's bounds.

fn route(ctx) {
    "escalate"
}

// Grace period for friends, in hours (host bounds: the node's min_grace..max_grace).
fn grace_hours(ctx) {
    72
}

// Friends' quorum threshold (the host only lets a policy raise it).
fn threshold(ctx) {
    ctx.threshold
}
```

`fixtures/policies/cautious.rhai`, used by `journalist-cautious`:

```rhai
// policy.cautious v1: wait for a second consecutive missed cycle before escalating, and send any
// contradictory activity to human review instead of escalating.

fn route(ctx) {
    if ctx.activity > 0 {
        return "review";
    }
    if ctx.missed_cycles < 1 {
        return "recheck";
    }
    "escalate"
}

// A longer grace period for friends: five days.
fn grace_hours(ctx) {
    120
}

// Every registered friend must attest.
fn threshold(ctx) {
    ctx.friends
}
```

The scenario `cautious-policy` replays the same verified silence as `silent-release` under the
cautious policy: the first miss only re-checks, the second escalates with a five-day grace and
requires every friend, two of three is not enough, and the plan pauses. No Rust was recompiled.

## Untested recipes

These recipes are examples for this page. They are not fixtures and no test runs them; copy one
into a plan, then validate and simulate the plan before relying on it.

**Review when anything was rejected.** Forged or malformed input during the window is a reason
to stop and look, not to escalate.

```rhai
fn route(ctx) {
    if ctx.rejected > 0 {
        return "review";
    }
    "escalate"
}
```

**Escalate only with full coverage.** Even when the node's `min_healthy_channels` is met,
require every challenged channel to have been verified healthy.

```rhai
fn route(ctx) {
    if ctx.channels_healthy < ctx.channels_total {
        return "review";
    }
    "escalate"
}
```

**A shorter grace after repeated misses.** The answer must still lie within the node's
`min_grace..max_grace`, or the host refuses it.

```rhai
fn grace_hours(ctx) {
    if ctx.missed_cycles > 1 {
        return 48;
    }
    ctx.default_grace_hours
}
```

**Raise the threshold on a later miss.** Returning less than `ctx.threshold` is refused.

```rhai
fn threshold(ctx) {
    if ctx.missed_cycles > 0 {
        return ctx.friends;
    }
    ctx.threshold
}
```

## What a policy cannot do

- Name a route the node does not declare (`policy proposed undeclared route`).
- Lower a quorum, or set a grace period outside the node's bounds.
- Reach an `action` by itself: S1 and R1 still require a verified `elapsed` window and a `met`
  quorum on the path (for a safety notice only the window, S1a), then node agreement and the hold.
- Read evidence, keys, the clock or anything outside `ctx`.

A changed policy changes the plan digest, so it is a new revision the principal must authorize.

## Connector rules

A connector's folder may hold `rules.rhai` with `fn check(c)`. It runs in the same sandbox and gets
the channels, recipients and settings of one binding; it returns a list of refusals, each with a
code and the field it is about. It may only refuse: the contract judges first, and a rule that
fails, or names a refusal its folder does not declare, refuses the binding
([ADR 0026](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0026-a-connector-is-a-folder.md)).
The rules of each built connector are shown on its page, with the cases they are tested with.

## Tests

`crates/gf-engine/tests/semantics.rs`: `policies_only_propose_and_the_host_enforces_bounds`
(an undeclared route, a grace of 9999 hours, a lowered threshold, an endless loop and a missing
function each end as `unknown`) and `two_policies_change_behavior_without_recompiling`. The unit
tests in `policy.rs` cover top-level statements, imports and `eval`, and the operation limit.

## Limits

- **A policy can still be a bad policy.** It may escalate too early or never, within the bounds. The
  host checks the shape and the range of an answer, not its wisdom.
- **The sandbox is as good as its interpreter.** It rests on Rhai at one pinned version; no proof
  covers the interpreter, and no separate process or memory limit stands behind it.
- **The operation limit is not a time limit.** 20,000 operations take a different time on every
  machine.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-saltzer-1975"></a>**Saltzer and Schroeder, 1975.** J. H. Saltzer, M. D. Schroeder. *The protection of information in computer systems*. Proceedings of the IEEE 63(9), 1278-1308, 1975. <https://doi.org/10.1109/PROC.1975.9939>

<!-- gf:references:end -->

## Related

[[Plan Schema]] · [[Cycle Evaluation]] · [[Threat Model]] ·
[The policy proposes, the host enforces](https://ifever.dev/en/rules/policy-proposes-host-enforces/)
