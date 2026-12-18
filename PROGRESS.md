# Progress of the next clean push (M015)

The step log of the owner's plan of 2026-12-18, quoted verbatim in
[`next-clean-push-2026-12-18`](.ai/repo/knowledge/curated/next-clean-push-2026-12-18.md):
safety fixes F1-F6, everything derived, the parts connected, the site verified live. Each step
adds one line when it lands: its id, its result and the commit that carries it. The owner decided
how the steps are split ([owner answers](.ai/repo/knowledge/curated/owner-answers-2026-12-18.md)):
one branch and pull request per plan issue; the engine session takes S04 and S06-S22, the site and
docs session S00-S03, the site-side derivations of S23-S34 and S35-S50; the owner approves before
the safety fixes land and before S49.

## Baseline (S00)

Every gate the plan's S00 names, run once on trunk commit `8a02b41` on 2026-12-18 at about 02:45Z
(macOS, Apple Silicon, Rust 1.98.1 from `rust-toolchain.toml`, Node 24, Lean 4.37.1). Nothing was
fixed.

| Gate | Command | Exit | Result |
|---|---|---|---|
| Format | `cargo fmt --all --check` | 0 | clean |
| Lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | clean |
| Tests | `cargo test --workspace --locked` | 0 | 49 passed, 0 failed, 0 ignored |
| Generated files | `cargo xtask gen --check` | 0 | every generated file is current |
| Signposts | `node scripts/readme-index.mjs --check` | 0 | 47 folders, every README.md current |
| Fixture scenarios | `cargo run -p gf-cli -- check fixtures/scenarios` | 0 | 16 scenarios, 0 failed |
| Browser engine | `cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown --locked` | 0 | built |
| Lean model | `lake build` in `formal/GrandFinale` | 0 | 33 jobs |
| Invariant check | `python3 formal/check.py` | 0 | 15 invariants, 1065 theorems, axioms within the allowed three |
| Invariant check self-test | `python3 formal/check_test.py` | 0 | OK |
| Site | `npm ci && node scripts/site-build.mjs` | 0 | built, link gate passed |

Finding: `formal/check.py` run before `lake build` exits 1 with `unknown module prefix
'GrandFinale'`; it reads the built `.olean` files and neither builds them nor says that it needs
them. The plan's S00 lists it before `lake build`. Recorded as a candidate for the Lean lane.

## Steps

| Step | Result | Commit |
|---|---|---|
| S00 | baseline recorded above; all gates green on `8a02b41` | f5e6890 |
| S01 | [Derivation Map](docs/wiki/Derivation-Map.md): 6 derived artifacts, 20 candidates, ordered by staleness; three already wrong (Roadmap, PR #1 notes, ADR index) and one false claim (JSON Schemas "generated") | this change |
| S02 | the same page's seam table: 8 seams; 2 with no test at all (terminal recording, wiki against code), 5 with a named gap, 1 with none known | this change |
| S03 | the owner approved the summary and the order: the first path and S35/S36 first, then the derivations by staleness ([owner answers](.ai/repo/knowledge/curated/owner-answers-2026-12-18.md)) | this change |
