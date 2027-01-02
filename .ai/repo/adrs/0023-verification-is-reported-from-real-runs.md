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
  `.config/nextest.toml`, `cargo xtask formal --json`, `grand-finale check --json`,
  `tests/e2e/playwright.config.mjs` (`GF_REPORT_JSON`), the CI workflows.

## Context

Before this change no Rust coverage, no JUnit, no benchmark and no machine-readable browser report
existed. The check of the proofs printed text.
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
   - `cargo xtask formal --audit` writes `--json` after `lake build`;
   - `grand-finale check` writes `--json` for scenarios and safety cases.

   A bounded adapter in `gf-verify` reads each of them. No DTD is read and only the five XML
   entities are accepted. Size, depth, case counts and diagnostics are bounded. A path is made
   repository-relative or dropped, and an unknown format version is refused. Fixtures written by
   the real producers on `crates/gf-verify/probe` prove each adapter.
3. **The matrix is declared before any result.** `registry/verification.toml` lists every expected
   producer, its step, its adapter and whether it is mandatory, and pins the cargo tool versions.
   The verdict (`judge`) is:
   - `failed` when anything failed or a producer broke;
   - otherwise `incomplete` when a mandatory producer is missing, partial or reported nothing, or a
     listed test never ran;
   - otherwise `passed`.

   A failure always outranks missing evidence. `verify collect` fails for everything but `passed`,
   and the deploy waits for it.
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
   `not_measured`, with the reason, because stable rustc instruments none. The change against
   a base is not computed: every line must run (rule `project.new-code-is-proven`), so there is no
   share of a change to report.
6. **One entry point.** `cargo xtask verify run` runs the steps and keeps the raw output under
   `target/verification/raw/<step>/`, each with the commit it ran on. `collect` builds the report, its
   judgement, digest and Markdown summary, and refuses a step of another commit. The jobs of CI run
   the same steps, and the job `report` of `pages.yml` collects them on `main`, where one run holds
   them all. A pull request keeps its own jobs and their raw output, and gets no report: nothing that
   ran a pull request's code is published, and no workflow needs the right to write.
7. **Source links name the tested commit**, built from the validated repository, the full commit
   and a percent-encoded relative path. Every producer text in Markdown or HTML is escaped as text.

8. **The page is built open and filled after the tests** (2027-01-01, `xtask/src/checks.rs`,
   `xtask/src/publish.rs`). The browser suite tests the built site and is itself a result, so the results
   cannot be in the site it tests. The build writes every row with its final id and link, and the text
   *not collected yet* where a result will stand. After a pass, `verify publish` replaces only those texts
   on the two pages and writes `verification/report.json`. The job `site` hands over a digest of the whole tree
   (`scripts/tree-digest.mjs`); the job `report` compares it, refuses any other changed file except
   `llms-full.txt`, checks the filled pages again and uploads the tree the deploy takes.
   The link and API gates do not run again: a text that is escaped and bounded (at most five test names a
   cell, each cut to the contract's bound) adds no link, no markup and no meaningful size.
   Generating whole pages after the tests was rejected: it would serve markup no test had seen.
9. **The page shows the served version only.** A report that did not pass deploys nothing, so it has no
   page, and the page says so and links to the list of runs, which is the history. Coverage is shown as
   totals with its counts; the counts per file are in the kept report. The public data file holds the
   producers, the named checks and every skipped or retried test by name. It stands beside `/api/v1/`,
   whose files and OpenAPI description are complete before the results exist. Production must serve the
   exact digest of this run's report.

## Consequences

- A test that never ran is `not_run`, an ignored one is `skipped`, and a flaky one is listed. Their
  counts come from the producer's inventory, not from the results that arrived.
- No gate gets weaker by moving to these producers. The `ci` nextest profile retries nothing, as
  `cargo test` never did, so a test that fails once still fails the run instead of passing as
  flaky. The tests run on the whole workspace, gf-wasm included. A Playwright retry exists only
  against production, where it existed before.
- `gf-verify` is held at 100 % of its lines under cargo-llvm-cov. Its verdict has property tests:
  the order of runs does not matter, and no failure hides behind a run state.
- A rule or an invariant names a test that runs, in one file: `cargo xtask gen --check` refuses another
  name in the pull request, and a name the report does not hold stops the deploy.

## History

Two lines implemented this in parallel in December 2026 (pull requests 155, 160, 166 and 157) and both
called their contract `grand-finale.verification/v1`. This record keeps the one of 157, because its
verdict is decided from a matrix declared beforehand and has a model in Lean. Its publisher for pull
requests, its comparison with a base and its timing command were left out: nothing would have called
them. The pages of 166 are not taken over: they showed one page per run, per test and per file, and a history.
Point 9 says what stands instead (two reviewers agreed on it, 2027-01-01).
