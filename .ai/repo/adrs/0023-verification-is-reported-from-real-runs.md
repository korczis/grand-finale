---
schema: adr/v1
id: adr-0023
kind: adr
title: "Verification is reported from real runs, judged against a declared matrix"
status: accepted
date: 2026-12-19
tags:
  - verification
  - ci
provenance:
  origin: authored
---

# 23. Verification is reported from real runs, judged against a declared matrix

- **Status:** accepted. Decided while implementing I0450 under the owner's mandate of 2026-12-19,
  "Grand Finale — Complete Verification Reporting Implementation". The owner was not asked
  separately.
- **Date:** 2026-12-19
- **Scope:** `crates/gf-verify`, `xtask/src/verify.rs`, `registry/verification.toml`,
  `.config/nextest.toml`, `formal/check.py --json`, `grand-finale check --json`,
  `tests/e2e/playwright.config.mjs` (`GF_REPORT_JSON`), the CI workflows.

## Context

Before this change no Rust coverage, no JUnit, no benchmark and no machine-readable browser report
existed. `formal/check.py` printed text, and every source link on the site pointed at `/blob/main/`.
CI said only green or red. A reviewer could not see which tests failed, what a change covered or
whether a proof was checked. A visitor could not tell a test, a proof and a simulation apart.

## Decision

1. **One contract.** A report is `grand-finale.verification/v1` (`crates/gf-verify/src/model.rs`).
   It holds the tested source (repository, full commit, the pull request, a dirty tree with its
   workspace digest), the execution (local or the CI run, platform, tool versions, times), the
   expected matrix and one run per producer. Its digest is GF-CJ1, gf-model's canonical JSON with
   SHA-256.
2. **Producers' own output, read as untrusted data.** Each producer writes its native format:
   - cargo-nextest writes JUnit and its test list;
   - cargo-llvm-cov writes JSON and LCOV of one instrumented run;
   - Playwright writes its JSON reporter output;
   - `formal/check.py` writes `--json` after `lake build`;
   - `grand-finale check` writes `--json` for scenarios and safety cases.

   A bounded adapter in `gf-verify` reads each of them. No DTD is read and only the five XML
   entities are accepted. Size, depth, case counts and diagnostics are bounded. A path is made
   repository-relative or dropped, and an unknown format version is refused. Fixtures written by
   the real producers on `crates/gf-verify/probe` prove each adapter.
3. **The matrix is declared before any result.** `registry/verification.toml` lists every expected
   producer, its step, its adapter and whether it is mandatory, and pins the cargo tool versions.
   The verdict (`judge`) is:
   - `failed` when anything failed or a producer broke;
   - otherwise `incomplete` when a mandatory producer is missing or partial, or a listed test never
     ran;
   - otherwise `passed`.

   A failure always outranks missing evidence, and an incomplete report is never shown as a pass.
4. **Kinds stay apart.** Tests, coverage, proofs, compile checks, scenarios and benchmarks are
   different kinds of evidence and are never added together. A proof is about the formal model. A
   scenario replays synthetic events with simulated effects. Neither is an observation of a real
   delivery.
5. **Coverage is integer counts.** Every executable line counts once. Lines come from LCOV's
   records, which on this workspace equal the distinct lines of every code region and LLVM's own
   line algorithm over each file's merged segments. llvm-cov's JSON line summary counts a line once
   per function record that spans it (a closure, a file built as a binary and as its test harness),
   so it is larger: 29 343 against 27 255 lines on 2026-12-19. The report names that difference.
   Functions and regions come from the JSON summary. No percentage is stored or averaged. Branches are
   `not_measured`, with the reason, because stable rustc instruments none. Patch coverage counts the
   changed executable lines. The coverage change is computed only against a clean report of the
   exact base commit with the same scope; otherwise it is `unavailable`, with the reason.
6. **One entry point.** `cargo xtask verify run` runs the steps and keeps the raw output under
   `target/verification/raw/<step>/`. It then collects the report, its judgement, digest and
   Markdown summary. CI runs the same command and the same code. `collect`, `validate` and
   `summarize` work on raw output or reports without running anything.
7. **Source links name the tested commit**, built from the validated repository, the full commit
   and a percent-encoded relative path. Every producer text in Markdown or HTML is escaped as text.

## Consequences

- A test that never ran is `not_run`, an ignored one is `skipped`, and a flaky one is listed. Their
  counts come from the producer's inventory, not from the results that arrived.
- No gate gets weaker by moving to these producers. The `ci` nextest profile retries nothing, as
  `cargo test` never did, so a test that fails once still fails the run instead of passing as
  flaky. The tests run on the whole workspace, gf-wasm included. A Playwright retry exists only
  against production, where it existed before.
- `gf-verify` is held at 100 % of its lines under cargo-llvm-cov. Its verdict has property tests:
  the order of runs does not matter, and no failure hides behind a run state.
- The publisher of pull request comments and of the report pages consumes these reports as data,
  from a workflow that never runs the pull request's code with write credentials. Its workflow is
  described where it lands.
