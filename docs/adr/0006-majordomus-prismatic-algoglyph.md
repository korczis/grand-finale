---
title: "ADR 0006: Ecosystem integration: AlgoGlyph, Majordomus, Prismatic"
description: "What is reused from the owner's ecosystem, at which revision and licence, and what stays a design."
---

# ADR 0006: Ecosystem integration: AlgoGlyph, Majordomus, Prismatic

- **Status:** accepted
- **Date:** 2026-12-17

## Context

The project was asked to reuse the owner's ecosystem where the code and licence allow it, and to state the integration
exactly as it is.

## Decision

| Component | Source, revision, licence | How it is used | State |
|---|---|---|---|
| AlgoGlyph `algoglyph-kernels` (`workflow`) | github.com/korczis/algoglyph, `bc0e3f06808d50fde423e8cbd1f7764503b0ffb8`, MIT | git dependency; `topo_order` checks acyclicity and gives the node order; `INPUT_NODE` (`input`) is a reserved node id | implemented |
| AlgoGlyph WASM pattern | same repository | raw C ABI (`gf_alloc`, `gf_free`, `gf_call`) without wasm-bindgen | implemented (pattern, no code copied) |
| Majordomus | github.com/korczis/prismatic-majordomus, MIT | supervises the repository: `.ai/` layer, rules, task lifecycle, hooks, decision records | implemented (development process) |
| Majordomus as a consumer of Grand Finale traces | — | Grand Finale's trace and evidence log as an evidence source for Majordomus | design |
| Prismatic | no public reusable contract for this domain found | none; no "powered by Prismatic" claim | open issue |

## Consequences

- The lockfile names only crates.io and the pinned AlgoGlyph revision. CI refuses any other source.
- A runtime integration with Majordomus gets its own ADR once a versioned contract exists on both sides.
