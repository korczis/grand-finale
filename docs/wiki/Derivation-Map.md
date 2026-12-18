# Derivation Map: what a reader sees, where it comes from, and what keeps it true

Steps S01 and S02 of the plan of 2026-12-18 ([M015](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M015.yaml),
issue [I0160](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0160.yaml)).
Taken on trunk commit `8a02b41`; each row was read from the file it names. A row marked
**candidate** is typed by hand while a source of truth exists: the plan's rule 4 makes each one a
step that generates it and adds a drift check. This page is itself typed by hand; it is the
inventory those steps start from, and it shrinks as they land.

## What is derived today

| Artifact | Source of truth | Generator | Drift check |
|---|---|---|---|
| Folder and file signpost tables (every `README.md`, the wiki sidebar's lower half) | git tree, `Cargo.toml` descriptions, `//!` docs, front matter | `scripts/readme-index.mjs` | `readme-index --check` (pre-commit, site build) |
| Node kinds on the site (`how.html`) | `NODE_KINDS` in `crates/gf-model/src/plan.rs` plus `registry/site.toml` | `xtask/src/site.rs` | `cargo xtask gen --check`; a kind without its strings is refused |
| Topics of every page (`extra.tags`) and the pages under `/temata/` and `/en/topics/` | `registry/topics.toml` (which rules and features a topic is about) and the links between pages | `xtask/src/topics.rs` | `gen --check`; a page that inherits no topic and a rule or feature without one are refused; `tests/e2e/topics.spec.mjs` |
| Where every feature can be seen (`extra.presence`, the matrix on the Features page) and `docs/wiki/Features.md` | `registry/features.toml`, the tests its rules name and the recorded runs | `xtask/src/presence.rs` | `gen --check`; a feature that a surface does not show is refused (`project.every-feature-is-present`) |
| Connector status and `site/static/data/connectors.json` | `adapters::REGISTRY` plus `registry/connectors/` | `xtask/src/connectors.rs` | `gen --check`; `the_status_is_derived_never_typed`; `atlas.spec.mjs` |
| Simulation data `site/static/sim/*.json` with their expected digests | `fixtures/` run by the native engine | `xtask/src/site.rs` | `gen --check`; `every_fixture_scenario_meets_its_expectation`; `simulation.spec.mjs` |
| JSON API (`/api/v1/`: documents, indexes, schemas, OpenAPI), the tools of the console, WebMCP and the MCP server | the pages' own records, `registry/tools.toml`, the engine's runs | `xtask/src/api.rs` (`cargo xtask api`, in the site build) | `scripts/api-gate.mjs`; `scripts/tools.test.mjs`; `scripts/mcp-server.test.mjs`; `api.spec.mjs` |
| Site counts, footer build line, social cards | registry, fixtures, git | `xtask`, `scripts/site-build.mjs` | rebuilt on every build |
| Terminal recording pictures | `scripts/terminal-session.json` | `scripts/illustrations.mjs` | `illustrations --check` (picture against JSON only) |

## Candidates: typed by hand while a source exists

Ordered by how stale they already are.

| Artifact | Source of truth | State at `8a02b41` | Plan step |
|---|---|---|---|
| Wiki Roadmap: milestones, issues, "Work in flight" | `.ai/repo/project/milestones/*.yaml`, `issues/*.yaml` | wrong: 2 milestones and 11 issues of 9 and 76; open changes are now a link to the pull requests | S33 |
| "Part / Status" blocks across the wiki, `docs/cs/README.md` status table | plan records, merged pull requests | typed by hand; the notes that called merged changes unmerged are removed (I0203) | S33 |
| Wiki ADR index | `.ai/repo/adrs/` | lists 10 of 14 ADRs | S33 (with the records) |
| Wiki Testing and Reproduction: scenario and test lists | `fixtures/scenarios/` (16), `crates/gf-engine/tests/semantics.rs` | short: misses `family-archive-handover`, says fifteen, omits newer tests | S29, S39 |
| Wiki Threat Model table | `eval.rs` rule ids, `semantics.rs` tests, fixtures | typed; no check that its ids and tests exist | S31 |
| Wiki Adapter Authoring table | `adapters::REGISTRY` (14 entries) | a copy; the page says it is not generated | S24 |
| Node-kind tables in `README.md` and the wiki WASM page | `NODE_KINDS` | typed and reworded; the README's "palette order" points at no palette (the editor is a per-node form, and the wasm `registry` op is never called) | S23 |
| Wiki Plan Schema: validator codes and span bounds | `validate.rs` (51 codes; bounds spread through the file) | in sync today, unchecked | S27, S30 |
| Wiki Rhai sandbox limits, ADR 0005 | `policy::LIMITS` | typed | S25 |
| Rule-id lists in the wiki (Cycle Evaluation, Evidence and Trust, Glossary, Build and Verify) | `eval.rs`: 42 literal ids plus `evidence.rejected.*`, `rhai.*`, `effect.*` | typed | S28 |
| Rule labels `registry/trace.toml` (38) | `eval.rs` ids | partly checked: an unlabelled rule in a fixture trace is refused; a stale label or an id no fixture reaches is not | S28, S29 |
| JSON Schemas | the contract types | **not generated**, though `README.md` and `xtask/src/main.rs` say they are; the wiki Plan Schema page and the Roadmap say correctly that they are not | S26 |
| Invariant counts (`formal/README.md`, `.github/workflows/README.md`, the Lean folder's README) and the invariant table | `formal/invariants.toml` (15 rows) | no page renders the table; `check.py` fixes the count at 15 | S32 |
| README crates table, toolchain line, members | each crate's `Cargo.toml`, `rust-toolchain.toml` | typed | S23 (with the README tables) |
| README "Who it is for", "What a plan can do", "First milestone" | `registry/audiences.toml`, the release families in `connectors.rs`, `M001.yaml` | typed; the audiences are grouped differently from the registry | S43 |
| Status vocabulary: five-plus copies (`connectors.rs`, `check.py` in another order, `rules.toml`'s comment, `status.html`) and typed statuses in `features.toml`, `rules.toml`, `architecture.toml`; wiki Home links `honest-status.v1`, which does not exist | `project.honest-status` v2 | typed; only the label set is validated | S44 |
| Wiki WASM request table, Ecosystem Dependencies | `gf-wasm/src/lib.rs`, `Cargo.toml` | typed | S26 |
| `scripts/terminal-session.json` | the real commands | typed: the `cargo test`, "Compiling" and site-build lines are not real output | S34 |
| README badges and the "scaffold" note, the site's status note | build, plan records | static | S44 |
| Folder descriptions inside signpost regions (`site/README.md` "rendered as one page per folder", `formal/README.md` "INV-001 to INV-015") | the folder's content | typed; `--check` refuses only an empty one | each folder's owner |

## Seams: where the parts meet

| Seam | Where the sides meet | What proves they agree | Gap |
|---|---|---|---|
| Rust and Lean | `formal/invariants.toml` against `formal/GrandFinale/*.lean`, test names in `crates/`, fixtures | `formal/check.py` and `check_test.py` (names only) | the Lean workflow runs only when `formal/` changes, so a renamed Rust test goes unnoticed; nothing shows the Lean fixture matches the Rust trace |
| Rust and browser (ABI) | `crates/gf-wasm/src/lib.rs` against `site/static/js/gf-sim.js` | `gf-wasm` tests `ops` and `simulate_matches_the_native_engine` (one scenario, native build); `simulation.spec.mjs`, `editor.spec.mjs` | the browser never checks the ABI version |
| Fixtures and site | `xtask` writes `site/static/sim/*.json` with `expect.trace_digest`; `gf-sim.js` compares | `gen --check`; `every_fixture_scenario_meets_its_expectation`; `simulation.spec.mjs` | the browser replays the 11 use-case scenarios only: `cancel-after-effect`, `conflicting-attestations`, `forged-attestations`, `malformed-and-duplicates` and `silent-release` never run there |
| CLI and browser digests | `simulation.spec.mjs` with `GF_CLI` | runs in the Pages workflow on the same 11 scenarios | no golden file (S04); no test for an edited plan |
| Registry and pages | `registry/*.toml` into `xtask/src/site.rs` and `connectors.rs` | `gen --check`; `the_registry_is_valid`, `a_connector_is_added_by_data_alone`; `routes.spec.mjs`, `atlas.spec.mjs` | none known |
| Editor round trip | `gf-sim.js` editor through the wasm `validate`, `sign_test` and `simulate` | `editor.spec.mjs`; Rust `export_and_reimport_keep_semantics` | no browser test that export and import keep the plan digest, or that an edited plan gives the CLI's digest (M001, I0011, S36) |
| Terminal recording and real commands | `scripts/terminal-session.json` against the commands it names | none | its closing lines are typed (S34) |
| Wiki and code | `docs/wiki/` against the code | none: `wiki-sync.sh --check` compares the folder with the GitHub wiki only | every candidate above |

## Related

- [Roadmap](Roadmap.md): the first candidate above.
- [Testing and Reproduction](Testing-and-Reproduction.md), [Threat Model](Threat-Model.md),
  [Plan Schema](Plan-Schema.md): pages with candidate tables.
- [`PROGRESS.md`](https://github.com/korczis/grand-finale/blob/main/PROGRESS.md): the step log.
