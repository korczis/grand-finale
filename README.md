---
title: "Grand Finale"
description: "A deterministic, verifiable dead man's switch: declared plans, signed evidence, quorum and coordination, simulated end to end."
---

<!-- site:skip -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/static/img/banner-dark.svg">
    <img src="site/static/img/banner-light.svg" alt="Grand Finale: a heartbeat of confirmations falls silent, friends attest, a quorum agrees." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://korczis.github.io/grand-finale/"><img src="https://img.shields.io/badge/site-korczis.github.io%2Fgrand--finale-1d4ed8" alt="Site"></a>
  <a href="https://github.com/korczis/grand-finale/actions/workflows/pages.yml"><img src="https://github.com/korczis/grand-finale/actions/workflows/pages.yml/badge.svg" alt="Pages workflow"></a>
  <a href="https://github.com/korczis/grand-finale/wiki"><img src="https://img.shields.io/badge/wiki-generated%20from%20the%20README%20tree-0b1020" alt="Wiki"></a>
  <img src="https://img.shields.io/badge/licence-MIT-047857" alt="MIT licence">
  <img src="https://img.shields.io/badge/supervised%20by-Majordomus-5b8cff" alt="Supervised by Majordomus">
</p>

# Grand Finale
<!-- /site:skip -->

A dead man's switch you can read, verify and replay. A **principal** declares a plan: how often
they confirm that they are well, who is asked when they fall silent, how many signed
attestations and coordinator acknowledgments an action needs, and what a simulated release
would do. A pure, deterministic engine evaluates the plan against an append-only log of signed
evidence and produces a trace of what it *would* do. It executes nothing.

> [!IMPORTANT]
> This release is a scaffold that runs **only simulated carriers**. Every channel is
> `simulated`, every document is synthetic, and every real adapter is registered as inert:
> it declares what it would need and refuses to be constructed.

Site: <https://korczis.github.io/grand-finale/> · Wiki: <https://github.com/korczis/grand-finale/wiki>

## The cycle in four acts

<table>
  <tr>
    <td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/static/img/cycle-1-confirm-dark.svg"><img src="site/static/img/cycle-1-confirm-light.svg" alt="1. Confirm: each cycle issues a fresh challenge; a signed reply inside the window keeps the plan idle."></picture></td>
    <td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/static/img/cycle-2-escalate-dark.svg"><img src="site/static/img/cycle-2-escalate-light.svg" alt="2. Escalate: silence counts only on healthy channels; then friends are asked to attest."></picture></td>
  </tr>
  <tr>
    <td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/static/img/cycle-3-agree-dark.svg"><img src="site/static/img/cycle-3-agree-light.svg" alt="3. Agree: k distinct no_contact attestations meet the quorum; coordinators acknowledge."></picture></td>
    <td width="50%"><picture><source media="(prefers-color-scheme: dark)" srcset="site/static/img/cycle-4-release-dark.svg"><img src="site/static/img/cycle-4-release-light.svg" alt="4. Release: a hold, then the simulated release; a signed stand-down before the hold ends wins."></picture></td>
  </tr>
</table>

The pictures are generated, not drawn: `node scripts/illustrations.mjs` writes them as seeded SVG
(light and dark), and the site build refuses a stale one.

## How a cycle decides

A plan is a typed, acyclic graph of one cycle; recurrence lives in the schedule node, never in
an edge. The node kinds, in palette order:

| Node | What it does |
|---|---|
| `schedule` | Entry of every cycle: cycle *k* is due at `first + k * every`. |
| `challenge` | Issues a fresh challenge on the listed channels. |
| `window` | Waits for deliberate confirmation; silence counts only when channel health is verified for the whole window, otherwise the outcome is `unknown`, and unknown pauses. |
| `branch` | A Rhai policy chooses one of the declared routes. |
| `attestation` | Escalates to registered friends and collects their signed attestations. |
| `quorum` | *k* distinct friends attested `no_contact`. |
| `action` | A pre-authorized simulated effect, behind coordinator acknowledgments and a hold. |
| `pause` | Stops the plan safely until a new authorized revision. |
| `complete` | Closes the cycle: `confirmed` resets the miss counter, `missed` increments it. |

**Safety invariants.** S1 (static, checked by the validator): every path from the schedule to an
`action` passes a `window` by its `elapsed` edge and a `quorum` by its `met` edge, and takes no
`unknown` edge. R1 (runtime): the path a cycle actually took satisfies the same, then
`threshold` matching coordinator acknowledgments bound to the plan digest, cycle, action, round,
evidence position and deadline, then a hold. A signed stand-down received before the hold ends
wins.

**Evidence.** The host assigns each log entry its position and receive time; a sender's claimed
timestamp never places evidence in a window. Activity, link fetches and malformed input are
never confirmation. Every statement is GF-CJ1 canonical JSON signed with Ed25519 and names the
plan digest, cycle and fresh nonce it answers, so a signature cannot be replayed elsewhere.

## Architecture

| Crate | Role |
|---|---|
| [`gf-model`](crates/gf-model/README.md) | Contracts: `grand-finale.plan/v1`, `grand-finale.evidence/v1`, GF-CJ1 canonical JSON and digests, Ed25519 statements, the validator (S1) and the inferred report. Uses AlgoGlyph's Kahn order for the plan DAG. |
| [`gf-engine`](crates/gf-engine/README.md) | Runtime: `evaluate(plan, log, now) -> Trace` (pure: no clock, randomness or I/O), the sandboxed Rhai policy host, the simulator driven by `grand-finale.scenario/v1`, and the adapter registry. |
| [`gf-cli`](crates/gf-cli/README.md) | The `grand-finale` binary: validate, sign, simulate and replay plans locally. |
| [`gf-wasm`](crates/gf-wasm/README.md) | The engine for the browser: one JSON entry point over a raw C ABI (no wasm-bindgen). |
| [`xtask`](xtask/README.md) | `cargo xtask gen [--check]`: fixture plans, schemas and every other derived file, with a drift check. |

Rules every change keeps:

- **Determinism.** The same plan, log and `now` give a byte-identical trace and trace digest.
  Evaluation replays the log from the start every time, which is how a restart recovers.
- **The digest is what was authorized.** A plan's digest is GF-CJ1 over the plan without
  `authorization` and without each node's `ui` (editor layout). Moving a box changes nothing
  that was signed; changing anything else does.
- **A policy proposes, the host enforces.** Rhai runs with no registered host function (no
  file system, network, shell, clock or randomness), `eval` and imports removed, bounded
  operations and sizes; every failure becomes the explicit outcome `unknown`.
- **Test keys are public on purpose.** Fixtures and the simulator sign with keys derived from
  `SHA-256("grand-finale/test-key/v1:" + verifier_id)`. They are valid against no service; a plan
  meant for real use registers keys its owner generated.
- **Unknown fields are refused** in every contract type (`deny_unknown_fields`).

## Commands

```sh
cargo test                                   # default members: gf-model, gf-engine, gf-cli, xtask
cargo test -p gf-engine                      # one crate
cargo test -p gf-engine policy::tests        # one module (or a full test path)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo xtask gen                              # regenerate fixtures, schemas and derived docs
cargo xtask gen --check                      # write nothing, fail on drift
cargo build -p gf-wasm --release --target wasm32-unknown-unknown

node scripts/readme-index.mjs                # refresh every folder's README.md signpost
node scripts/readme-index.mjs --check        # fail on a missing, stale or undescribed one
npm ci && node scripts/site-build.mjs        # the site exactly as CI builds it (site/public)
node scripts/site-build.mjs --serve          # zola serve with the same inputs
```

The toolchain is pinned in `rust-toolchain.toml` (1.98.1 with the wasm32 target; MSRV 1.90),
Zola in `.zola-version`. Node 24 builds the site; dependencies install from the public npm
registry only.

## Every folder is a signpost

Each folder carries a `README.md` with YAML front matter (`title`, `description`, optional
`weight`, the keys Zola reads) and a generated region listing its subfolders and files with a
summary derived from the sources (a crate's `Cargo.toml` description, a module's `//!` doc, a
file's leading comment). `scripts/readme-index.mjs` maintains them; the same tree becomes the
site (one page per folder) and the wiki. The rule is
[`project.every-folder-has-a-readme`](.ai/repo/rules/project/every-folder-has-a-readme.v1.md).

## Majordomus

This repository is supervised by [Majordomus](https://majordomus.dev): the provider-neutral AI
layer lives in [`.ai/`](.ai/README.md), and `CLAUDE.md`, `AGENTS.md` and `GEMINI.md` are
projections of it.

```sh
majordomus context                           # what a worker needs before starting
majordomus start "<task>" --scope <paths>    # one scoped task per checkout
majordomus check                             # consistent with policy, scope and state?
majordomus finish --outcome completed --verify-command "<cmd>"
```

The project rules are in [`.ai/repo/rules/project/`](.ai/repo/rules/project/README.md); the
vendored Majordomus and fleet rules (done means deployed and verified, Flowbite Pro, every entity
has a page, public surfaces stay modern) apply as well.

## Licence

MIT.

<!-- readme-index:begin: generated by scripts/readme-index.mjs, edit outside -->

| Folder | What it holds |
|---|---|
| [.cargo/](.cargo/README.md) | Cargo configuration of the workspace: the cargo xtask alias. |
| [.githooks/](.githooks/README.md) | Git hooks of the repository (git config core.hooksPath .githooks): the gates policy.yaml enforcement wires to pre-commit and pre-push. |
| [.github/](.github) | GitHub configuration: the Actions workflows. |
| [crates/](crates/README.md) | The Rust crates of the engine: contracts, runtime, the command line and the browser build. |
| [docs/](docs/README.md) | Project documentation: architecture decision records and the wiki source. |
| [fixtures/](fixtures/README.md) | Synthetic inputs the tests, the simulator and the site share: plans, Rhai policies and scenarios. |
| [registry/](registry/README.md) | The site's registry: audiences, use cases, features, rules, architecture pages and site settings, one TOML file each; cargo xtask gen generates the bilingual pages from it. |
| [scripts/](scripts/README.md) | Repository scripts: the README signpost generator, the site build and vendored tools. |
| [site/](site/README.md) | The Zola site: the README tree rendered as one page per folder, Flowbite 4, Alpine.js and ECharts, built by scripts/site-build.mjs. |
| [xtask/](xtask/README.md) | Generation, drift checks, link checks, wasm build and publish previews. |
| [.ai/](.ai/README.md) | Exempt: Majordomus owns the .ai/ layer: each directory carries a context/v1 README.md contract (schema/id/kind front matter) that `majordomus doctor` validates. |

| File | What it is |
|---|---|
| [.gitignore](.gitignore) | — |
| [.zola-version](.zola-version) | — |
| [AGENTS.md](AGENTS.md) | AGENTS.md |
| [CLAUDE.md](CLAUDE.md) | CLAUDE.md |
| [Cargo.lock](Cargo.lock) | Lockfile, written by its package manager. |
| [Cargo.toml](Cargo.toml) | Cargo workspace manifest: crates/gf-model, crates/gf-engine, crates/gf-cli, crates/gf-wasm, xtask. |
| [GEMINI.md](GEMINI.md) | GEMINI.md |
| [package-lock.json](package-lock.json) | — |
| [package.json](package.json) | The Grand Finale documentation site: the README tree rendered by Zola with Flowbite 4, Alpine.js and ECharts. |
| [rust-toolchain.toml](rust-toolchain.toml) | The one toolchain pin: CI, the wasm build and local checks read it (tested build = deployed build). |

<!-- readme-index:end -->
