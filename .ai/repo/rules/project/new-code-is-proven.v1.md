---
id: project.new-code-is-proven
version: 1
kind: rule
title: New code comes with full coverage, its benchmark and its Lean theorem
description: Every line of Rust, of the build scripts and of the site's scripts is run by a test. A connector, a rule set or an engine operation that is added also comes with a benchmark with a budget, and a protocol property with its Lean theorem.
statement: Run every line of Rust, of `scripts/*.mjs` and of `site/static/js` in a test. Give a new connector, rule set or engine operation a benchmark with a budget, and a new protocol property a theorem in `formal/` with its row in `formal/invariants.toml`. Keep `cargo xtask covered`, `npm run test:scripts`, `cargo xtask connectors --matrix --check`, the browser coverage gate, `cargo bench` and `cargo xtask formal` green. An exemption carries its reason and leaves when its line runs.
status: active
class: blocking
depends_on: ["project.no-python@1"]
tags: [tests, coverage, benchmark, lean, doctrine]

x-majordomus:
  reviewed_because: the gates refuse a line no test ran, an engine operation without a benchmark and a theorem that does not exist; the matrix of connectors refuses one without its tests, benchmark or theorem; a reviewer judges only whether a new property outside a connector needs a theorem
---

# Rationale

The owner on 2026-12-26, verbatim: "kod musi mit 100 % test coverage, benchmarks, lean4, mandatory
from now on, must be enforced" (code must have 100 % test coverage, benchmarks and Lean 4, mandatory
from now on, and it must be enforced).

Measured that day: one crate of six was held to 100 % (`gf-connect`); `gf-cli` stood at 33 %, the
others between 91 and 96 %. The same day the rest was brought to the bar, so the gate judges every
line and not only the changed ones.

# Required behaviour

1. **Rust.** Each line of code git tracks, or is about to, runs in `cargo test`. A line that only stops
   the program because nothing may reach it (`unreachable!`, `panic!`) asks for no test.
   `gf-connect` keeps 100 % of all its lines, regions and functions.
2. **JavaScript of the site.** Each executable line of every script under `site/static/js` runs in a
   real browser (`tests/e2e/coverage.mjs`). The scripts are found by git, so a new one is judged
   without being listed; one that is not judged is named there with its reason.
3. **Build scripts.** Each line of `scripts/*.mjs` runs in `npm run test:scripts`.
4. **Benchmark.** A new connector, rule set or engine operation has one, with a budget CI holds.
5. **Lean.** A new property of the protocol is a theorem without `sorry`, bound to the code by its
   row. A connector's theorem is generated from its rules, which are a sum of the shared checks; a new
   shared check is modelled in `Rules.lean` and compared with it in `crates/gf-connect/tests/shared_rules.rs`. Where only a general invariant applies, the record says which.

# How it is checked

The job `every-line` of `ci.yml` tests and measures the workspace (`cargo xtask verify run --step rust`) and runs
`cargo xtask covered <lcov>`. The job `site` of `pages.yml` runs `npm run test:scripts`, which judges the
build scripts by the same command. `cargo bench -p gf-wasm --bench operations` measures every operation of
the engine and fails on one nobody wrote a request for; CI also runs both benchmarks with no time
allowed and requires them to fail. `cargo xtask connectors --matrix --check` refuses a connector
without one of its ten parts, unless `registry/connector-gaps.toml` accepts it under an issue; CI
compares that list with the one the change starts from, so it only shrinks. `cargo test -p xtask` runs the gate over a
planted unrun line, an exemption without a reason, one that is no longer needed, and a file the report does not know.

# Failure behaviour

The command exits 1 and names each `<file>:<line>` with its text.
