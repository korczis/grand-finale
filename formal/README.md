---
title: "formal"
description: "A Lean 4 model of the engine: 23 of the 23 safety invariants INV-001 to INV-023 carry a theorem the CI builds; 20 exercised by the engine's Rust tests and scenarios, 3 with a recorded gap (INV-008, INV-010, INV-015) that no test exercises or the engine does not implement."
---

# formal

A Lean 4 model of the engine with machine-checked proofs of the safety invariants INV-001 to
INV-023, mapped to the Rust tests and scenarios that exercise them. The proofs are checked by Lean 4
([de Moura and Ullrich, 2021](#ref-moura-2021)); most are safety properties, statements that something bad never happens ([Lamport, 1977](#ref-lamport-1977)).

The model restates the pure engine (`crates/gf-model`, `crates/gf-engine`) as total Lean
functions: host ingest of the evidence log, the per-cycle walk over the plan graph, channel
health, the friends' quorum, coordinator rounds, the hold and its stand-down, and the outbox.
Each theorem's doc comment names the Rust file and function it models. Where the engine has no
notion yet (delivery audience, classification and declassification) the model
adds a minimal type and says so: a **modelled extension**, never a claim about the engine.

A proof is about the model. It shows the rules hold for every plan and log the model accepts; it
does not show that the Rust code matches the model, which is what the mapped tests and
scenarios are for. Cryptography is abstract: signature binding and nonce injectivity are
hypotheses of the theorems that need them, never axioms.

## Limits

- **The model is written by hand.** Nothing extracts it from the Rust code or the code from it; a
  difference between them is found only by the mapped tests, or not at all.
- **The evaluator's model is older than the safety notices.** It walks plans without an SOS edge, a
  `safety_notice` or a `simulated_publish`. What an SOS may lead to is proved apart from it, over the
  scan of one window and the path of one cycle (INV-017, `Sos.lean`). INV-001 is proved for a
  release and a notification only; in the engine a safety notice needs no quorum ([S1a](../docs/wiki/Plan-Schema.md)).
- **The static check is proved over its algorithm, not over the kernel's code.** `Static.lean` proves that
  handing flags on in a topological order finds every route's flags and no other (INV-018). That
  AlgoGlyph's kernel does the same is tested against every route written out one by one, on random graphs.
- **The duress track is proved in parts.** `Duress.lean` states what decides where a duress reply leads,
  what the principal is told of it, which words count and what stops the track, each over a model of its
  own. That they fit together in one run is tested over random logs, not proved.
- **Three invariants have a recorded gap**, listed in `invariants.toml`: a part the engine does not
  implement, or one no test runs.
- **Time is discrete and cryptography is abstract.** The theorems that need it assume that a
  signature fits one statement only. The model does not say who made a signature, so it proves
  nothing about forgery or a stolen key.
- **There is no liveness theorem.** Nothing proves that a plan which should act will act.

## Files

- [`invariants.toml`](invariants.toml): one row per invariant with its theorem, Rust tests,
  scenarios, gap and status, using the seven labels of
  [`project.honest-status`](../.ai/repo/rules/project/README.md). A row with a gap never claims
  more than `documented`, and no row claims `operationally verified`.
- [`xtask/src/formal.rs`](../xtask/src/formal.rs) (`cargo xtask formal`): refuses `sorry`,
  `admit`, `native_decide` and `axiom` in the sources,
  runs the axiom audit, and validates `invariants.toml` against the Lean sources, `crates/` and
  `fixtures/scenarios/`. Its tests prove it refuses each defect.
- [`threats.toml`](threats.toml): the threat model as data. Each threat has a category (one of
  ten: forgery, replay, lost connectivity, compromised key, partition, incomplete observation,
  early disclosure, plaintext exposure, malicious coordinator, metadata leakage), the failure it
  causes, the engine's answer, the rule ids it writes, the invariants, Rust tests and scenarios
  it rests on, an honest status and a gap, each text with its Czech twin (`cs.*`), as every
  invariant has `cs.title` and, with a gap, `cs.gap`; both checks refuse a missing twin.
  The same program refuses a row the code does not back (a test that is no `fn`, a
  rule id that occurs nowhere, a missing scenario or invariant). It also refuses a status above
  `simulated`, an operational status with nothing that runs it, a low status without a gap, and
  a `proposed` control that names tests or rules. It derives
  [`threats.json`](threats.json), the threat, failure, mitigation, invariant, test and status
  graph the architecture page draws, joined with `invariants.toml`. `cargo xtask gen` writes it, and
  `--check` fails on drift. CI runs both in `ci.yml`, on every change, because the tables name code
  outside `formal/`.
- [`GrandFinale/`](GrandFinale/README.md): the Lake project (core Lean only, no Mathlib).

## Commands

```sh
cd formal/GrandFinale
lake build                      # the model, the invariants and their witnesses
lake env lean Audit.lean        # #print axioms for every invariant, then every theorem
cd ../..
cargo xtask formal --audit      # sources, axiom audit and both tables (without --audit: no Lean)
cargo xtask gen                 # derives threats.json (--check: drift)
cargo test -p xtask formal      # the check refuses what it exists for
```

The toolchain is pinned in [`GrandFinale/lean-toolchain`](GrandFinale/lean-toolchain);
[`.github/workflows/lean.yml`](../.github/workflows/lean.yml) runs
`lake build` and `cargo xtask formal --audit` on every change under `formal/`;
[`ci.yml`](../.github/workflows/ci.yml) runs `cargo xtask gen --check` and the workspace's tests on
every change.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-lamport-1977"></a>**Lamport, 1977.** L. Lamport. *Proving the correctness of multiprocess programs*. IEEE Transactions on Software Engineering SE-3(2), 125-143, 1977. <https://doi.org/10.1109/TSE.1977.229904>
- <a id="ref-moura-2021"></a>**de Moura and Ullrich, 2021.** L. de Moura, S. Ullrich. *The Lean 4 theorem prover and programming language*. Automated Deduction (CADE 28), Lecture Notes in Computer Science, 625-635, 2021. <https://doi.org/10.1007/978-3-030-79876-5_37>

<!-- gf:references:end -->

<!-- readme-index:begin: generated by scripts/readme-index.mjs, edit outside -->

**Path:** [Grand Finale](../README.md) / formal

| Folder | What it holds |
|---|---|
| [GrandFinale/](GrandFinale/README.md) | The Lake project of the formal model: core Lean 4 only, with the toolchain pinned and an axiom audit. |

| File | What it is |
|---|---|
| [invariants.toml](invariants.toml) | Grand Finale invariants INV-001 .. |
| [threats.json](threats.json) | — |
| [threats.toml](threats.toml) | Grand Finale threats: each threat, the attack or failure it causes when nothing answers it, the engine's answer, the rule ids that answer leaves in the trace, the invariants it rests on and the Rust tests and scenario fixtures that exercise it. |

<!-- readme-index:end -->
