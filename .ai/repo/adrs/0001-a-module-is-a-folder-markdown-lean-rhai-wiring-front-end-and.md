---
schema: adr/v1
id: adr-0001
kind: adr
title: A module is a folder: Markdown, Lean, Rhai, wiring, front end and meta, discovered by convention
status: proposed
date: 2026-12-17
tags:
  - architecture
  - modules
  - convention
provenance:
  origin: authored
---

# 1. A module is a folder: Markdown, Lean, Rhai, wiring, front end and meta, discovered by convention

## Context

The owner's order of 2026-12-17, verbatim: "mysli na strukturu + majordomus, budeme chtit data
driven, convention over configuration pridavat moduly - slozka - markdown+leand+rhai+napojeni+
front+meta majordomus style + always derived + infered + generic + dynamic always up to date gh
pages" (think about structure and Majordomus: data driven, convention over configuration; adding
a module means adding a folder holding Markdown, Lean, Rhai, wiring, front end and meta, in the
Majordomus style; everything derived, inferred, generic, dynamic, and the GitHub Pages always up
to date). Today a capability of Grand Finale is spread across `crates/`, `fixtures/`,
`registry/*.toml` and `site/`, and adding one means editing several typed lists.

## Decision

A module is one folder under `modules/<id>/`, and the folder is the whole declaration. Nothing
registers it: the engine, the generators, the site and the wiki discover it by walking
`modules/` and reading these conventional files, each optional unless marked:

| File | What it carries | Read by |
|---|---|---|
| `README.md` (required) | Zola front matter (`title`, `description`, `weight`) and the prose: what the module does and why. Its signpost region is generated (project.every-folder-has-a-readme). | readme-index, site, wiki |
| `module.toml` (required) | Meta in the Majordomus style: `id`, `kind` (node, policy, adapter, scenario, visual), `status` (design, simulation, implemented, verified), `depends_on`, `audiences`, `tags`. | xtask gen, site, Majordomus features |
| `*.lean` | The module's invariants as Lean 4 statements and proofs (for a node kind: the S1/R1 obligations it adds). | a Lean CI job; the site renders the statements |
| `*.rhai` | Policy functions the host may call, under the sandbox of gf-engine's policy host. | gf-engine, fixtures |
| `wiring.toml` | How it connects: the node kind or adapter it implements, its outcomes and edges, the evidence it consumes. | gf-model validation, the editor palette |
| `front/` | Its interactive view (an Alpine component plus at most one library of project.visual-stack), loaded on use. | the site |
| `scenarios/*.json` | Scenarios that exercise it, run by the simulator in CI. | gf-engine tests |

Every list a human used to type (the palette, the feature pages, the rules table, the README
tables, the site's navigation, the API index) is derived from the folders at build time; a
generator's `--check` refuses a module whose files disagree (an outcome in `wiring.toml` that no
edge uses, a `depends_on` that names no module, a Lean file that does not check).

## Alternatives rejected

- **Registries of typed TOML lists** (`registry/*.toml` today): one more place to edit per
  capability, and nothing proves the list and the code agree.
- **Rust-only modules** (a trait object per module): no home for the prose, the proofs or the
  view, and a module could not be added without a Rust change.

## Consequences

- `registry/` migrates into `modules/<id>/module.toml`, one module at a time, under a
  `--check` that refuses drift between the two until the registry is gone.
- The site, the wiki and the README signposts become pure projections of `modules/`, so GitHub
  Pages is current whenever main is: the Pages workflow regenerates on every push and refuses a
  stale build (project.every-folder-has-a-readme, project.visual-stack).
- A Lean toolchain joins CI; until it does, `*.lean` files are rendered but not checked, and
  the site says so on each module page.
- Owner of the implementation: the engine session (crates/, xtask/, registry/); this ADR stays
  `proposed` until the owner accepts it.
