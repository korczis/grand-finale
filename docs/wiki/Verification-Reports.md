# Verification Reports: what was tested, on which commit, and what it proves

One command runs every producer of evidence, keeps each producer's own output, and judges it against
a matrix declared before any result exists. Continuous integration runs the same command and the same
code. Every product scenario in it is synthetic, and every effect is simulated. Decision record:
[ADR 0023](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0023-verification-is-reported-from-real-runs.md); issue I0450.

## Run it locally

```sh
rustup component add llvm-tools                       # coverage needs the toolchain's LLVM tools
cargo install --locked cargo-nextest@0.9.154 cargo-llvm-cov@0.9.1   # the versions the matrix pins
cargo xtask verify run --step rust,msrv,scenarios,lean # without the browser
node scripts/site-build.mjs && cargo build -p gf-cli   # the browser step tests the built site
GF_CLI="$PWD/target/debug/grand-finale" cargo xtask verify run    # every step
```

`verify run` refuses to start the Rust step when an installed tool differs from
`registry/verification.toml`, and names the command that installs the pinned one. The MSRV step needs
the toolchain named by `rust-version` in `Cargo.toml` (`rustup toolchain install 1.90`). The Lean step
needs `lake` from `formal/GrandFinale/lean-toolchain`.

Everything is written under `target/verification/`:

| Path | What it is |
|---|---|
| `raw/<step>/` | Each producer's own output (JUnit, test list, coverage JSON and LCOV, `check.json`, scenario results, Playwright JSON) and `step.json` with the exit code of every command, the tool versions, the times and the checkout it ran in. |
| `report.json` | The report, contract `grand-finale.verification/v1`. |
| `judgement.json` | The verdict and the ids it rests on. |
| `digest` | The report's GF-CJ1 digest (RFC 8785 canonical JSON, SHA-256). |
| `summary.md` | The Markdown summary that CI shows on the run and on a pull request. |

Other commands work on what is already there and run nothing:

```sh
cargo xtask verify collect                           # rebuild the report from raw/
cargo xtask verify validate target/verification/report.json
cargo xtask verify summarize target/verification/report.json \
  --base base.json --base-sha <sha> --diff changes.diff --url <run url> --out summary.md
```

## The steps

| Step | What runs | Evidence |
|---|---|---|
| `rust` | `cargo nextest list` and `cargo nextest run --profile ci` on the whole workspace, under `cargo llvm-cov show-env`, so one instrumented run gives both the tests and the coverage; then `cargo llvm-cov report --json` and `--lcov` | `rust-tests` (test), `rust-coverage` (coverage) |
| `msrv` | `cargo +<rust-version> check --workspace --exclude gf-wasm --all-targets` | `msrv` (compile check) |
| `scenarios` | `grand-finale check fixtures/scenarios --json` and `grand-finale safety check fixtures/safety --json` | `scenarios` (scenario) |
| `lean` | `lake build`, then `python3 formal/check.py --json` (axiom audit, sources, invariant table) | `proofs` (proof) |
| `browser` | `npm run test:e2e` with `GF_REPORT_JSON` set, so Playwright adds its JSON reporter | `browser` (test) |

The `ci` nextest profile retries nothing, as `cargo test` never did: a test that fails once fails the
run. No doctest exists in the workspace, so none is expected.

## Reading a report

The verdict is one of three, and only one is green:

- **Failed**: a test, scenario or theorem failed, or a producer broke before it tested. A failure
  always outranks missing evidence.
- **Incomplete**: nothing failed, but a mandatory producer is missing, partial, cancelled or timed
  out, a listed test never ran, or a command failed while no test did. This is not a pass.
- **Passed**: every expected producer ran to its end and nothing failed. A flaky test is listed.

The verdict itself is modelled in Lean, in `formal/GrandFinale/GrandFinale/Verdict.lean`. Its theorems
say that a failed test, a refused proof or a broken run is never `passed`, that a mandatory
expectation with no run is never `passed`, and that `passed` has a complete run for every mandatory
expectation. They also say that summed coverage counts never exceed their total. The proofs are about
the model. The Rust `judge` is held to it by its tests, which the module names, not by a proof.

The kinds of evidence are kept apart and never added together. A test is code run against expected
results, coverage is the share of code those tests executed, a proof is a theorem about the formal
model (not about the Rust code), a compile check proves the code builds with the oldest declared
Rust, and a scenario replays synthetic events with simulated effects. None of them is an observation
of a real delivery.

Coverage is integer counts per file. Every executable line counts once, from LCOV's line records
(the distinct lines of every code region); functions and regions come from llvm-cov's JSON
summary. No percentage is stored or averaged; a percentage in the summary is computed from the
counts when it is shown. Branches are *not measured*, because stable rustc instruments none. llvm-cov's
JSON line summary counts a line once per function record that spans it (a closure, a file built as a
binary and as its test harness), so it is larger; the report names that once and counts each line
once.

Patch coverage counts the executable lines a change added or modified, from the change's diff. The
coverage change against the base is computed only from a clean report of the exact base commit with
the same scope; otherwise the summary says it is unavailable, and why.

Every source link names the tested commit (`/blob/<sha>/<path>#L<line>`), never a branch. Every text a
producer wrote (test names, messages, paths) is escaped as text, cut to a bound, and its paths are made
repository-relative or dropped.

## In CI

The `pages` workflow runs once for every pull request and every push to `main`. It calls `ci.yml` (the
`rust`, `scenarios` and `msrv` steps) and `lean.yml` (the `lean` step), and its `site` job runs the
`browser` step. Each job uploads its `raw/` folder as an artifact `verification-raw-<job>`. The
`report` job runs even when another job failed, collects the report, writes the summary into the run's
job summary, and uploads `verification-report`. The deploy waits for it.

The `verification` workflow publishes a pull request's report. It runs from the default branch when a
`pages` run completes, checks out only that branch, and never runs the pull request's code. It reads
the report as data. `cargo xtask verify trust` validates the report and checks that it belongs to the
run and the head commit GitHub names, and that the pull request it names has that head. It then keeps
one comment on the pull request current and adds a check run named `verification report`:
`success` only for a passed report, `failure` for a failed one, `action_required` for an incomplete
one or for no trusted report.

## How long the reporting takes

`cargo xtask verify bench [--iterations <n>]` times each stage of the reporting path on the inputs of
the last local run in `target/verification` (run `cargo xtask verify run` first), plus a synthetic
JUnit file of 50,000 cases. The stages are reading JUnit, coverage and Playwright output, validating,
the canonical digest, the verdict and the summary. It prints a table and writes `bench.json`, with
the inputs' sizes and counts, their combined digest, the platform and the iterations. It is a
diagnostic and never a gate: timings on a shared machine are noise, so nothing fails on a number.
Memory is not measured.

A run on an 18-CPU Apple Silicon laptop under load from other work (20 iterations, medians):

- the real nextest JUnit (455 cases, 80 kB): 0.8 ms;
- the synthetic one (50,000 cases, 6.9 MB): 380 ms;
- coverage (7.8 MB of JSON and LCOV): 230 ms;
- Playwright (2,561 cases, 2.7 MB): 58 ms;
- validate and digest of the 2 MB report: about 100 ms each.

The verdict and the summary take well under a millisecond. Timings from another machine are not
comparable.

## Troubleshooting

| Message | What to do |
|---|---|
| `cargo-nextest is "…", the matrix pins 0.9.154` | Install the pinned version with the command it prints. |
| `step browser did not run` in the summary | The step was not chosen, or ran in no job. Run it after `node scripts/site-build.mjs`. |
| `the browser step tests the built site` | Build the site first. |
| `list exited 2 with no failed test` | A command of the step failed although no test did. Read that command's output in the job log; the run is incomplete until it passes. |
| `llvm-cov's JSON line summary counts some lines more than once` | Expected: the summary counts a line once per function that spans it. The report counts each line once. |
| `missing field root` reading `step.json` | The raw folder was written by an older `verify`; run the step again. |
| `the collected report is not valid` | A producer wrote something the contract refuses; the listed problems name it. |
