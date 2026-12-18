# Grand Finale technical wiki: the engine, its contracts and how to verify them

Grand Finale runs actions that a person authorized in advance, after contact with that person is
lost. Loss of contact is a workflow condition and never a declaration of death. Every effect in
this release is simulated. The product story, the use cases and the interactive simulations are
on the site: <https://korczis.github.io/grand-finale/en/>. This wiki is the technical home: how
the engine decides, what it accepts as evidence, where the policy boundary is, and how to build
and verify all of it from source.

> **Landing note.** The engine (`crates/`, `fixtures/`, the CLI, Rust CI) lands with PR #1
> (`feat/engine-simulator`). The site, the browser editor, the Playwright suite and
> `docs/adr/0001` to `0006` land with PR #2 (`feat/bilingual-site`). Until they merge, links to
> those paths on `main` answer 404. The reader's version of the mechanisms is
> [Mechanisms and principles](https://korczis.github.io/grand-finale/en/architecture/).

## Technical map

| Area | Source | Page |
|---|---|---|
| Plan model: `grand-finale.plan/v1`, GF-CJ1 digest, validator, S1 | `crates/gf-model` | [[Plan Schema]] |
| Evaluator: `evaluate(plan, log, now) -> Trace`, cycles, windows, escalation, quorum | `crates/gf-engine/src/eval.rs` | [[Cycle Evaluation]] |
| Evidence: log ingestion, statements, Ed25519, rejection codes | `gf-model/src/evidence.rs`, `crypto.rs`, `eval.rs` | [[Evidence and Trust]] |
| Policy sandbox: the Rhai host, `ctx`, limits, bounds | `crates/gf-engine/src/policy.rs` | [[Rhai Policy Sandbox]] |
| Actions: R1, node agreement, hold, stand-down, effect ids, replay recovery | `eval.rs`, `adapters.rs` | [[Actions and Recovery]] |
| Coordination rounds, partitions, what distribution still needs | `eval.rs`, `sim.rs` | [[Coordination and Distribution]] |
| Simulator and WASM: `grand-finale.scenario/v1`, `gf_call` ABI, the browser editor | `sim.rs`, `crates/gf-wasm`, `site/static/js/gf-sim.js` | [[WASM and Browser Editor]] |
| JSON API, the public tools, WebMCP and the MCP server | `registry/tools.toml`, `xtask/src/api.rs`, `scripts/mcp-server.mjs` | [[API and Tools]] |
| Adapter traits and registry | `crates/gf-engine/src/adapters.rs` | [[Adapter Authoring]] |
| CLI: `grand-finale validate, describe, digest, sign, simulate, evaluate, check` | `crates/gf-cli` | [[Build and Verify]] |
| Threats, mitigations, limits, with the rule id and test for each | all of the above | [[Threat Model]] |
| Tests, fixture scenarios, CI, reproducing a trace digest | `crates/gf-engine/tests`, `fixtures/`, `.github/workflows/ci.yml` | [[Testing and Reproduction]] |
| Decision records | `docs/adr/`, `.ai/repo/adrs/` | [[ADR Index]] |
| AlgoGlyph, Majordomus, Prismatic | `Cargo.toml`, `.ai/`, `.githooks/` | [[Ecosystem Dependencies]] |
| Milestones and issues on record | `.ai/repo/project/` | [[Roadmap]] |
| Features, and every place that shows each one | `registry/features.toml`, `xtask/src/presence.rs` | [[Features]] |
| Terms | | [[Glossary]] |
| Repository tree, one page per folder | `README.md` in every folder | sidebar, "Repository tree" |

## Build and verify in one screen

```sh
git fetch origin feat/engine-simulator && git switch feat/engine-simulator   # until PR #1 merges
cargo test --workspace --locked
cargo run --quiet --locked -p gf-cli -- check fixtures/scenarios
cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown --locked
```

The toolchain pin is `rust-toolchain.toml` (1.98.1, MSRV 1.90). The details are in
[[Build and Verify]].

## Component status

This table uses the five labels of
[`project.honest-status`](https://github.com/korczis/grand-finale/blob/main/.ai/repo/rules/project/honest-status.v1.md):
proposed, illustrated, simulated, implemented, operationally verified.

| Component | Status | Where |
|---|---|---|
| Plan model, validator, static invariant S1 | implemented | PR #1 (`gf-model`) |
| Deterministic evaluator, runtime invariant R1 | implemented | PR #1 (`gf-engine`) |
| Sandboxed Rhai policy host | implemented | PR #1 (`gf-engine/src/policy.rs`) |
| Check-ins, escalation, friends' quorum, node agreement, hold | simulated | PR #1 fixtures |
| Release and notification effects | simulated | outbox only |
| `grand-finale` CLI | implemented | PR #1 (`gf-cli`) |
| Engine in WASM, browser editor | implemented | PR #2 |
| Real carriers (e-mail, SMS, Git, social, chain) | proposed | registered inert |
| Network protocol between independent nodes | proposed | [[Coordination and Distribution]] |
| Threshold custody of release material | proposed | ADR 0009 |

Nothing is operationally verified.

## The cycle the engine evaluates

```mermaid
flowchart LR
  S[schedule: due] --> C[challenge: issued]
  C --> W{window}
  W -- confirmed --> OK[complete: confirmed]
  W -- elapsed --> B{branch: Rhai}
  W -- unknown --> P[pause]
  B -- escalate --> F{attestation}
  B -- recheck --> M[complete: missed]
  F -- contact --> OK
  F -- collected --> Q{quorum}
  Q -- met --> A[action: R1, rounds, hold, simulated effect]
  Q -- unmet / unknown --> P
```

This is the fixture `fixtures/plans/journalist.plan.json`, reduced to its main edges. Every
`unknown` outcome leads to a pause, and no path reaches the action without `window -> elapsed` and
`quorum -> met` (S1, checked again at runtime as R1).

## About this wiki

- **Two sources.** The pages listed above are written in the repository under `docs/wiki/` and
  published with `scripts/wiki-sync.sh`. That script shows the diff of every page it would change
  and publishes only the diff that was shown. The folder pages under "Repository tree" are
  generated from each folder's `README.md` by `scripts/readme-index.mjs --wiki`. Edit the
  repository, never the wiki.
- **Diagrams** are Mermaid rendered by GitHub. They are static because a wiki runs no script.
