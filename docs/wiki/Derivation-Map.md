# Derivation Map: what a reader sees, where it comes from, and what keeps it true

Steps S01 and S02 of the plan of 2026-12-18 ([M015](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M015.yaml),
issue [I0160](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0160.yaml)).
Taken on trunk commit `8a02b41`; each row was read from the file it names. A row marked
**candidate** is typed by hand while a source of truth exists: the plan's rule 4 makes each one a
step that generates it and adds a drift check. This page is itself typed by hand. It is the
inventory those steps start from, so its counts are those of `8a02b41` and not today's; a row leaves
the list when its step lands.

## What is derived today

| Artifact | Source of truth | Generator | Drift check |
|---|---|---|---|
| Folder and file signpost tables (every `README.md`, the wiki sidebar's lower half) | git tree, `Cargo.toml` descriptions, `//!` docs, front matter | `scripts/readme-index.mjs` | `readme-index --check` (pre-commit, site build) |
| Node kinds on the site (`how.html`) | `NODE_KINDS` in `crates/gf-model/src/plan.rs` plus `registry/site.toml` | `xtask/src/site.rs` | `cargo xtask gen --check`; a kind without its strings is refused |
| Sidebar, catalogue trees, search index, visitor questions, links to a simulation step, the diagrams of features, rules, connectors and guide pages (`site/static/gen/nav/`, `gen/graph/{feature,rule,connector,guide}-*.json`) | `registry/navigation.toml`, `registry/diagrams.toml`, the entities' registries, the engine's traces | `cargo xtask gen` (`xtask/src/nav.rs`) | `gen --check`, `cargo test -p xtask`, `tests/e2e/nav.spec.mjs` |
| The flowchart of every simulation, scenario, lesson and guide player (`gen/graph/run-*.json`) and the place of each step on it | the engine's trace of the run, words from `registry/site.toml` and `registry/trace.toml` | `cargo xtask gen` (`xtask/src/runs.rs`) | two runs with one picture, a diagram two pages share and a plan graph outside the pages about the plan are refused; `tests/e2e/runs.spec.mjs` |
| Connector status and `site/static/data/connectors.json` | `adapters::REGISTRY` plus `modules/connectors/*/module.toml` | `xtask/src/connectors.rs` | `gen --check`; `the_status_is_derived_never_typed`; `atlas.spec.mjs` |
| Simulation data `site/static/sim/*.json` with their expected digests | `fixtures/` run by the native engine | `xtask/src/site.rs` | `gen --check`; `every_fixture_scenario_meets_its_expectation`; `simulation.spec.mjs` |
| Site counts, footer build line, social cards | registry, fixtures, git | `xtask`, `scripts/site-build.mjs` | rebuilt on every build |
| In the technical documents: the references, the steps of CI, the scenarios, the decision records, the milestones, the adapters, the node kinds and the usage of the command line | `registry/references.toml`, `ci.yml`, `fixtures/scenarios/`, `.ai/repo/`, `adapters::REGISTRY`, `NODE_KINDS`, `gf-cli` | `xtask/src/papers.rs` | `gen --check`; a name in code type the repository lacks, a validator code or a WASM operation left out are refused |
| The chapters of the documentation, their index, and the wiki page a chapter took over | `docs/chapters/`, `registry/documentation.toml`, `registry/references.toml` | `xtask/src/docs.rs` | `gen --check`; a chapter in one language, or two that differ in sections, tokens or names, is refused |
| The figures of the benchmarks page | the report of `cargo bench` with `GF_BENCH_REPORT` | `cargo xtask benchmarks` (`xtask/src/benchmarks.rs`) | a report of another commit, of changed files or older than `bench_max_age_hours` is refused, and the page gives the reason; a missing one is said too, and neither stops the build. A benchmark `gf_bench::METHODS` does not have is refused by `gen --check` |
| Terminal recording pictures | `scripts/terminal-session.json` | `scripts/illustrations.mjs` | `illustrations --check` (picture against JSON only) |

## Candidates: typed by hand while a source exists

Ordered by how stale they already are.

| Artifact | Source of truth | State at `8a02b41` | Plan step |
|---|---|---|---|
| "Part / Status" blocks across the wiki, `docs/cs/README.md` status table | plan records, merged pull requests | typed by hand; the notes that called merged changes unmerged are removed (I0203) | S33 |
| Wiki Testing and Reproduction: the selection of tests | `crates/gf-engine/tests/` | typed; that each named test exists is checked | S39 |
| Wiki Threat Model table | `formal/threats.toml` | typed; that its ids and tests exist is checked | S31 |
| Node-kind table in `README.md` | `NODE_KINDS` | typed and reworded; the README's "palette order" points at no palette (the editor is a per-node form, and the wasm `registry` op is never called) | S23 |
| Wiki Plan Schema: span bounds | `validate.rs` | typed; that every validator code is named is checked | S27, S30 |
| Wiki Rhai sandbox limits, ADR 0005 | `policy::LIMITS` | typed | S25 |
| Rule-id lists in the wiki (Cycle Evaluation, Evidence and Trust, Glossary, Build and Verify) | `eval.rs`: 42 literal ids plus `evidence.rejected.*`, `rhai.*`, `effect.*` | typed | S28 |
| Rule labels `registry/trace.toml` (38) | `eval.rs` ids | partly checked: an unlabelled rule in a fixture trace is refused; a stale label or an id no fixture reaches is not | S28, S29 |
| JSON Schemas | the contract types | **not generated**, though `README.md` and `xtask/src/main.rs` say they are; the wiki Plan Schema page and the Roadmap say correctly that they are not | S26 |
| Invariant counts (`formal/README.md`, `.github/workflows/README.md`, the Lean folder's README) and the invariant table | `formal/invariants.toml` (15 rows) | no page renders the table; `cargo xtask formal` fixes the count at 15 | S32 |
| README crates table, toolchain line, members | each crate's `Cargo.toml`, `rust-toolchain.toml` | typed | S23 (with the README tables) |
| README "Who it is for", "What a plan can do", "First milestone" | `registry/audiences.toml`, the release families in `connectors.rs`, `M001.yaml` | typed; the audiences are grouped differently from the registry | S43 |
| Status vocabulary: five-plus copies (`connectors.rs`, `formal.rs` in another order, `rules.toml`'s comment, `status.html`) and typed statuses in `features.toml`, `rules.toml`, `architecture.toml` | `project.honest-status` v2 | typed; only the label set is validated | S44 |
| Wiki WASM request table, Ecosystem Dependencies | `gf-wasm/src/lib.rs`, `Cargo.toml` | typed | S26 |
| `scripts/terminal-session.json` | the real commands | typed: the `cargo test`, "Compiling" and site-build lines are not real output | S34 |
| README badges and the "scaffold" note, the site's status note | build, plan records | static | S44 |
| Folder descriptions inside signpost regions (`site/README.md` "rendered as one page per folder", `formal/README.md` "INV-001 to INV-017") | the folder's content | typed; `--check` refuses only an empty one | each folder's owner |

## Seams: where the parts meet

| Seam | Where the sides meet | What proves they agree | Gap |
|---|---|---|---|
| Rust and Lean | `formal/invariants.toml` against `formal/GrandFinale/*.lean`, test names in `crates/`, fixtures | `cargo xtask gen --check` (names only) | nothing shows the Lean fixture matches the Rust trace |
| Rust and browser (ABI) | `crates/gf-wasm/src/lib.rs` against `site/static/js/gf-sim.js` | `gf-wasm` tests `ops` and `simulate_matches_the_native_engine` (one scenario, native build); `simulation.spec.mjs`, `editor.spec.mjs` | the browser never checks the ABI version |
| Fixtures and site | `xtask` writes `site/static/sim/*.json` with `expect.trace_digest`; `gf-sim.js` compares | `gen --check`; `every_fixture_scenario_meets_its_expectation`; `simulation.spec.mjs` | the browser replays the 11 use-case scenarios only: `cancel-after-effect`, `conflicting-attestations`, `forged-attestations`, `malformed-and-duplicates` and `silent-release` never run there |
| CLI and browser digests | `simulation.spec.mjs` with `GF_CLI` | runs in the Pages workflow on the same 11 scenarios | no golden file (S04); no test for an edited plan |
| Registry and pages | `registry/*.toml` into `xtask/src/site.rs` and `connectors.rs` | `gen --check`; `the_registry_is_valid`, `a_connector_is_added_by_data_alone`; `routes.spec.mjs`, `atlas.spec.mjs` | none known |
| Editor round trip | `gf-sim.js` editor through the wasm `validate`, `sign_test` and `simulate` | `editor.spec.mjs`; Rust `export_and_reimport_keep_semantics` | no browser test that export and import keep the plan digest, or that an edited plan gives the CLI's digest (M001, I0011, S36) |
| Terminal recording and real commands | `scripts/terminal-session.json` against the commands it names | none | its closing lines are typed (S34) |
| Wiki and code | `docs/wiki/` against the code | `cargo xtask gen --check` (`xtask/src/papers.rs`): lists are generated and names exist; `wiki-sync.sh --check` compares the folder with the GitHub wiki | the sentences themselves: a reviewer reads them against the code |

## Related

- [Roadmap](Roadmap): the milestones, generated from their records.
- [Testing and Reproduction](Testing-and-Reproduction), [Threat Model](Threat-Model),
  [Plan Schema](Plan-Schema): pages with candidate tables.
- [`PROGRESS.md`](https://github.com/korczis/grand-finale/blob/main/PROGRESS.md): the step log.
