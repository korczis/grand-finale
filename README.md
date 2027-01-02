---
title: "Grand Finale"
description: "Your decisions, even when you can't make them: a programmable, verifiable safeguard for continuity, safety and digital legacy, simulated end to end."
---

<!-- site:skip -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/static/img/banner-dark.svg">
    <img src="site/static/img/banner-light.svg" alt="Grand Finale. Your decisions. Even when you can't make them. A heartbeat of confirmations falls silent, friends attest, a quorum agrees." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://ifever.dev/"><img src="https://img.shields.io/badge/site-ifever.dev-1d4ed8" alt="Site"></a>
  <a href="https://github.com/korczis/grand-finale/actions/workflows/pages.yml"><img src="https://github.com/korczis/grand-finale/actions/workflows/pages.yml/badge.svg" alt="Pages workflow"></a>
  <a href="https://github.com/korczis/grand-finale/wiki"><img src="https://img.shields.io/badge/wiki-generated%20from%20the%20README%20tree-0b1020" alt="Wiki"></a>
  <img src="https://img.shields.io/badge/licence-MIT-047857" alt="MIT licence">
  <img src="https://img.shields.io/badge/supervised%20by-Majordomus-5b8cff" alt="Supervised by Majordomus">
</p>

# Grand Finale
<!-- /site:skip -->

**Your decisions. Even when you can't make them.** Some things are too important to leave
unfinished.

Grand Finale is a programmable safeguard for continuity, safety and digital legacy. A person
decides in advance what should happen if they can no longer decide, communicate or protect their
interests, and the decision is enforced only under the conditions they set. That person need not
have died. They may be missing, detained, in hospital, isolated, under pressure or simply out of
reach. So the first rule is that **a missed confirmation is not a death certificate**: silence on a
channel that is not proven healthy is `unknown`, and unknown pauses.

A **principal** declares a plan:

- **when** it checks: how often they confirm that they are well, and how long each window lasts;
- **who** is asked when they fall silent: family, friends, a lawyer, an editor;
- **how** it is verified: signed replies, signed attestations, independent evidence;
- **what** happens: messages, handing over data, delegating access, publishing, starting another
  workflow;
- **under which conditions**: each effect has its own node agreement and hold. One cycle performs at
  most one effect today; several with different conditions in one handover are a design.

A pure, deterministic engine evaluates the plan against an append-only log of signed evidence. It
produces a trace of what it *would* do, and it executes nothing.

> [!IMPORTANT]
> This release is a scaffold that runs **only simulated carriers**. Every channel is
> `simulated`, every document is synthetic, and every real adapter is registered as inert:
> it declares what it would need and refuses to be constructed.

Site: <https://ifever.dev/> · Wiki: <https://github.com/korczis/grand-finale/wiki>

New here? [About](https://ifever.dev/en/about/) tells the project at five lengths, from one
sentence to [a detailed paper](https://ifever.dev/en/about/paper/)
([česky](https://ifever.dev/o-projektu/)).
The guide gives every [role](https://ifever.dev/en/people/),
[action](https://ifever.dev/en/actions/),
[message](https://ifever.dev/en/feedback/) and
[event](https://ifever.dev/en/activity/) of a plan a page of its own that plays
the moment it happens, from [`registry/catalog/`](registry/catalog/README.md).

## Who it is for

These are not marketing personas. Each one is a different configuration of the same engine.

| Who | What their plan protects |
|---|---|
| **Families and digital legacy** | Memories, photos, letters, documents and practical instructions, each for its own recipients and conditions of release. |
| **Founders, developers and infrastructure owners** | Who takes over servers, repositories, domains and recovery. The plan prepares the handover and performs only the operations it is actually authorized to perform. |
| **Investigative journalists** | If contact is lost, a trusted editor or lawyer is alerted and can take over prepared material. Sources stay protected, and publishing is never the automatic first step. |
| **Whistleblowers and witnesses at risk** | Encrypted evidence is prepared for named recipients and released to a lawyer or a newsroom only under specific verified conditions. Public release can require stricter independent confirmation. |
| **Activists and humanitarian workers** | A loss of contact starts a rescue or communication protocol, without revealing a location, contacts or anything else that could endanger them or others. |

## What a plan can do

Every effect below is **simulated** in this release. A real adapter will promise only what the
service behind it allows: a repository transfer, for example, follows the forge's own rules on
rights, acceptance and successors.

| Area | Example effects |
|---|---|
| Communication | Email, SMS, private messages, alerting trusted people |
| Memories | Handing over photos, videos, voice recordings, personal letters |
| Documents | Releasing a will, instructions, contracts, encrypted archives |
| Digital access | Delegating permissions, issuing limited recovery means |
| Development and open source | Transferring a repository, archiving a project, changing visibility after review |
| Infrastructure | Starting an operational handover, shutting services down safely, starting recovery |
| Investigation | Handing an evidence bundle to a newsroom, a lawyer or an independent custodian |
| Publishing | Publishing a prepared statement, article, web page or archive |
| Organisation | Starting succession, announcing an incident, activating a crisis team |
| Custom integration | Webhook, typed adapter, external workflow, user policy |

## Safety is the product

The worst outcome is not a message that arrives late. The worst outcome is that the plan exposes
a source while the journalist is merely out of signal. So every plan holds to these rules:

- Silence is never equated with death.
- Each effect has its own node agreement and its own hold.
- Documents are synthetic. Encrypting sensitive content to its recipient is a design (ADR 0009).
- Replayed statements, compromised keys and coercion are part of the threat model.
- Evidence, friends' attestations and the consensus of operating nodes are kept independent.
- When evidence is insufficient, the safe default is to perform no irreversible effect.
- Every decision leaves an auditable trace and can be simulated beforehand.

A legal will and a technical executor of instructions are not the same thing. Grand Finale can
keep and release legal documents, but it does not replace them.

**First milestone:** one complete scenario that a person builds in the editor, exports, loads
again and simulates with the same result in the browser and in the CLI, with every effect
simulated.

## See it run

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/static/img/terminal-dark.svg">
    <img src="site/static/img/terminal-light.svg" alt="A terminal session of three commands: every fixture scenario meets its expectation, one scenario runs to its simulated release, and a plan's digest is printed." width="100%">
  </picture>
</p>

The recording is made by [`scripts/terminal-record.mjs`](scripts/terminal-record.mjs), which runs the
three commands in this checkout and keeps what they printed in
[`scripts/terminal-session.json`](scripts/terminal-session.json); where lines are left out, the
picture says how many. CI runs the commands again and refuses a picture that no longer tells the truth.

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
| [`gf-tools`](crates/gf-tools/README.md) | The answers of the public tools that read published data: one implementation for the browser, the MCP server and the command line, with no file, network, key or engine of its own. |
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

## The same data for programs

Every entry the site publishes is also a JSON document under
[`/api/v1/`](https://ifever.dev/api/v1/index.json), in both languages, with JSON
Schemas and an OpenAPI 3.1 file. The tools list, read, search, check a plan, simulate a scenario and
explain a run. [`registry/capabilities/`](registry/capabilities/README.md) declares them once, and
they are offered four ways: as forms on the [API page](https://ifever.dev/en/api/), to browsers with
WebMCP, by a local MCP server over stdio and, for the two the engine answers by itself, by
`grand-finale tool`. No tool releases, signs, sends or reads a key.

## Commands

```sh
cargo test                                   # default members: gf-model, gf-engine, gf-cli, xtask
cargo test -p gf-engine                      # one crate
cargo test -p gf-engine policy::tests        # one module (or a full test path)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo xtask gen                              # regenerate fixtures, schemas and derived docs
cargo xtask gen --check                      # write nothing, fail on drift
cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown

node scripts/readme-index.mjs                # refresh every folder's README.md signpost
node scripts/readme-index.mjs --check        # fail on a missing, stale or undescribed one
npm ci && node scripts/site-build.mjs        # the site exactly as CI builds it (site/public)
node scripts/site-build.mjs --serve          # zola serve with the same inputs
node scripts/mcp-server.mjs --lang en        # the tools over MCP (stdio), from the built site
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
| [.config/](.config/README.md) | Tool configuration read from the repository root: the cargo-nextest profiles, with the ci profile that writes the JUnit report the verification contract reads. |
| [.githooks/](.githooks/README.md) | Git hooks of the repository (git config core.hooksPath .githooks): the gates policy.yaml enforcement wires to pre-commit and pre-push. |
| [.github/](.github) | GitHub configuration: the Actions workflows and the issue forms. |
| [assets/](assets/README.md) | Source files the site is built from but never serves: the masters of the editorial photographs. |
| [crates/](crates/README.md) | The Rust crates of the engine: contracts, runtime, the command line and the browser build. |
| [docs/](docs/README.md) | Project documentation: architecture decision records and the wiki source. |
| [fixtures/](fixtures/README.md) | Synthetic inputs the tests, the simulator and the site share: plans, connector bindings, Rhai policies and scenarios. |
| [formal/](formal/README.md) | A Lean 4 model of the engine: 19 of the 19 safety invariants INV-001 to INV-019 carry a theorem the CI builds; 15 exercised by the engine's Rust tests and scenarios, 4 with a recorded gap (INV-006, INV-008, INV-010, INV-015) that no test exercises or the engine does not implement. |
| [modules/](modules/README.md) | The modules of the product: one folder per module, found by walking the folders and never listed by hand (ADR 0001). |
| [registry/](registry/README.md) | The site's registry: audiences, use cases, features, rules, architecture pages, site settings and the connector atlas; cargo xtask gen generates the bilingual pages from it. |
| [scripts/](scripts/README.md) | Repository scripts: the README signpost generator, the site build and vendored tools. |
| [site/](site/README.md) | The Zola site: the README tree rendered as one page per folder, Flowbite 4, Alpine.js and ECharts, built by scripts/site-build.mjs. |
| [tests/](tests/README.md) | Tests beyond the Rust crates: the Playwright suite of the built site. |
| [xtask/](xtask/README.md) | Generation, drift checks, link checks, wasm build and publish previews. |
| [.ai/](.ai/README.md) | Exempt: Majordomus owns the .ai/ layer: each directory carries a context/v1 README.md contract (schema/id/kind front matter) that `majordomus doctor` validates. |

| File | What it is |
|---|---|
| [.gitignore](.gitignore) | — |
| [.zola-version](.zola-version) | — |
| [AGENTS.md](AGENTS.md) | AGENTS.md |
| [CLAUDE.md](CLAUDE.md) | CLAUDE.md |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to build, test and propose a change to Grand Finale: the site build, the README signposts, the hooks, the Majordomus task lifecycle, the commit format and the engine's Rust commands. |
| [Cargo.lock](Cargo.lock) | Lockfile, written by its package manager. |
| [Cargo.toml](Cargo.toml) | Cargo workspace manifest: crates/gf-model, crates/gf-engine, crates/gf-connect, crates/gf-tools, crates/gf-verify, crates/gf-cli, crates/gf-wasm, xtask. |
| [GEMINI.md](GEMINI.md) | GEMINI.md |
| [LICENSE](LICENSE) | — |
| [PROGRESS.md](PROGRESS.md) | Progress of the next clean push (M015) |
| [SECURITY.md](SECURITY.md) | What a security report about Grand Finale covers while every effect is simulated, what counts as a vulnerability, how to report one privately and which versions are supported. |
| [package-lock.json](package-lock.json) | — |
| [package.json](package.json) | The Grand Finale documentation site: the README tree rendered by Zola with Flowbite 4, Alpine.js and ECharts. |
| [rust-toolchain.toml](rust-toolchain.toml) | The one toolchain pin: CI, the wasm build and local checks read it (tested build = deployed build). |

<!-- readme-index:end -->
