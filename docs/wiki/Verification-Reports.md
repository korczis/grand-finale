# Verification Reports: what was tested, on which commit, and what it proves

One command runs every producer of evidence, keeps each producer's own output, and judges it against
a matrix declared before any result exists. Continuous integration runs the same command and the same
code. Every product scenario in it is synthetic, and every effect is simulated. Decision record:
[ADR 0023](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0023-verification-is-reported-from-real-runs.md); issue I0450.

## Run it locally

```sh
rustup component add llvm-tools                       # coverage needs the toolchain's LLVM tools
cargo install --locked cargo-nextest@0.9.154 cargo-llvm-cov@0.9.1   # the versions the matrix pins
cargo xtask verify run --step rust,doctests,msrv,scenarios,lean # without the browser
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
| `raw/<step>/` | Each producer's own output (JUnit, test list, coverage JSON and LCOV, `check.json`, scenario results, Playwright JSON) and `step.json` with the commit, the exit code of every command, the tool versions, the times and the checkout it ran in. |
| `report.json` | The report, contract `grand-finale.verification/v1`. |
| `judgement.json` | The verdict and the ids it rests on. |
| `digest` | The report's GF-CJ1 digest (RFC 8785 canonical JSON, SHA-256). |
| `summary.md` | The Markdown summary that CI shows on the run. |

Other commands work on what is already there and run nothing:

```sh
cargo xtask verify collect                           # rebuild the report from raw/
cargo xtask verify validate target/verification/report.json
cargo xtask verify publish site/public               # fill the results into the built site
```

`run` fails when a command of a step fails. `collect`, and a `run` of every step, fail for any report
that did not pass, an incomplete one included. A step that ran on another commit is refused.
`publish` takes only a report that passed, of a clean tree and of the commit the site was built from.

## The steps

| Step | What runs | Evidence |
|---|---|---|
| `rust` | `cargo nextest list` and `cargo nextest run --profile ci` on the whole workspace, under `cargo llvm-cov show-env`, so one instrumented run gives both the tests and the coverage; then `cargo llvm-cov report --json` and `--lcov` | `rust-tests` (test), `rust-coverage` (coverage) |
| `doctests` | `cargo test --workspace --doc`: the examples in the code, among them those that must not compile | `doctests` (compile check) |
| `msrv` | `cargo +<rust-version> check --workspace --exclude gf-wasm --all-targets` | `msrv` (compile check) |
| `scenarios` | `grand-finale check fixtures/scenarios --json` and `grand-finale safety check fixtures/safety --json` | `scenarios` (scenario) |
| `lean` | `lake build`, then `cargo xtask formal --audit --json` (axiom audit, sources, invariant table) | `proofs` (proof) |
| `browser` | `npm run test:e2e` with `GF_REPORT_JSON` set, so Playwright adds its JSON reporter | `browser` (test) |

The `ci` nextest profile retries nothing, as `cargo test` never did: a test that fails once fails the
run. nextest runs no doctest, so the step
`doctests` does.

## Reading a report

The verdict is one of three, and only one is green:

- **Failed**: a test, scenario or theorem failed, or a producer broke before it tested. A failure
  always outranks missing evidence.
- **Incomplete**: nothing failed, but a mandatory producer is missing, partial or reported
  nothing, a listed test never ran, or a command failed while no test did. This is not a pass.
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

Every source link names the tested commit (`/blob/<sha>/<path>#L<line>`), never a branch. Every text a
producer wrote (test names, messages, paths) is escaped as text, cut to a bound, and its paths are made
repository-relative or dropped.

## In CI

Each step runs in the job that always ran those checks: `scenarios` and `doctests` (the job `rust`), `rust` (the job `every-line`) and
`msrv` in `ci.yml`, `lean` in `lean.yml`, `browser` in the job `site` of `pages.yml`. Each job uploads its
`raw/` folder as `verification-raw-<name>`, after a failure too. Format, lint, generated
files, benchmarks and the line gate are checks of their own, outside the report.

On `main` one run holds them all. Its job `report` collects them, writes the summary into the run's job
summary and keeps `verification-report` for 90 days. It fails unless the report passed, and the deploy
waits for it. A pull request gets no report of its own, because its checks are separate runs; its raw
output is kept with each of them.

## The page

<https://ifever.dev/en/verification/> tells how the checks of the served version ended, and
<https://ifever.dev/verification/report.json> holds the same as data. The page cannot be built with its
results, because the browser suite tests the built page and is one of the results. So:

1. The build writes every row, id and link, and each result as the text *not collected yet* in a
   `data-fill` cell. The browser suite walks that site.
2. The job `report` collects. After a pass, `cargo xtask verify publish` replaces those texts on the two
   pages and writes the data file. A cell with no result and a result with no cell are both refused.
3. The job compares the tree with the digest of the one the browser walked, and again after filling: only the two pages, the data file and
   `llms-full.txt` may differ. Then the content policy, the language parity and the page's own browser
   test run on the filled site, and that tree is deployed.

A failed or incomplete report deploys nothing, so the page never shows one. Failed runs and the history are
in the [list of runs](https://github.com/korczis/grand-finale/actions/workflows/pages.yml?query=branch%3Amain).
Each rule page links to the row of its own test and states no result itself.

## Troubleshooting

| Message | What to do |
|---|---|
| `cargo-nextest is "…", the matrix pins 0.9.154` | Install the pinned version with the command it prints. |
| `step browser did not run` in the summary | The step was not chosen, or ran in no job. Run it after `node scripts/site-build.mjs`. |
| `the browser step tests the built site` | Build the site first. |
| `list exited 2 with no failed test` | A command of the step failed although no test did. Read that command's output in the job log; the run is incomplete until it passes. |
| `llvm-cov's JSON line summary counts some lines more than once` | Expected: the summary counts a line once per function that spans it. The report counts each line once. |
| `step … ran on …, not on …: run it again` | The raw folder holds a step of another commit. Run that step again. |
| `the report has no result for this cell`, `the report holds no such test` | A rule or an invariant names a test that did not run under that name. Correct the name in `registry/rules.toml` or `formal/invariants.toml`. |
| `the site is of …, the report of …` | The site was built from another commit. Build it again. |
| `the report is not valid` | A producer wrote something the contract refuses; the listed problems name it. |
