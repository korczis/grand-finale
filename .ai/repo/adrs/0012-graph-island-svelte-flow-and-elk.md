---
schema: adr/v1
id: adr-0012
kind: adr
title: "Node graphs are Cytoscape.js laid out by ELK, projected from the plan, in the existing component layer"
status: accepted
date: 2026-12-18
tags:
  - site
  - visualisation
provenance:
  origin: authored
---

# 12. Node graphs are Cytoscape.js laid out by ELK, projected from the plan

- **Status:** accepted (the owner's pre-alpha mission of 2026-12-18, knowledge
  `pre-alpha-mission-2026-12-18`, supersedes the Svelte Flow choice of the earlier Visual Graph
  mission, knowledge `visual-graph-mission-2026-12-18`)
- **Date:** 2026-12-18
- **Amends:** rule `project.visual-stack` (ELK.js named as the layout engine of Cytoscape.js graphs)

## Context

The plan is a typed, acyclic graph, but the site shows it as static SVG and the browser editor
edits fields, not the graph. The owner's first mission of 2026-12-18 proposed Svelte Flow and
ELK; the later pre-alpha mission names the repository's own blocking rule `project.visual-stack`,
which already lists Cytoscape.js for plan DAGs and trust graphs, and orders "Prefer
Cytoscape.js + ELK. Do not silently add Svelte or React."

## Decision

1. **One pipeline:** `grand-finale.plan/v1` (and the trace the engine returns) → a semantic
   projection derived by `cargo xtask gen` → ELK Layered → Cytoscape.js. The projection never adds
   a transition; positions live in each node's `ui`, which the plan digest already excludes.
2. **The existing component layer:** each graph is an Alpine component registered in
   `site/static/js/site.js`, self-hosted from `node_modules` by the site build and loaded on use;
   no second framework, no production server.
3. **The engine stays the authority:** validation and simulation call gf-wasm; the graph never
   evaluates a plan in JavaScript.
4. **Pinned versions** (2026-12-18, npm, public registry): `cytoscape` 3.35.1 (MIT) and
   `elkjs` 0.12.2 (EPL-2.0 or GPL-3.0-or-later, used unmodified, its notice shipped with the
   built asset). ELK is called directly (`elk-api.js` with `elk-worker.min.js` as a web worker)
   and its positions and port-pinned orthogonal routes are applied as a Cytoscape preset, so
   `cytoscape-elk` is not used: the adapter cannot keep ELK's ports and bend points, which the
   readable routing needs (I0068, 2026-12-18).
6. **One component, enforced:** `gfGraph` in `site/static/js/gf-graph.js`, mounted by
   `site/templates/gf/parts/graph.html` from a `grand-finale.graph/v1` projection that
   `cargo xtask gen` derives (`xtask/src/graph.rs`); rule `project.graphs-are-responsive` and
   `tests/e2e/graph.spec.mjs` keep it fitting every width with no sideways scroll.
5. **Not chosen:** Svelte Flow (`@xyflow/svelte`): a second framework and build step beside
   Alpine for one feature; reopening it needs a comparative spike and a new ADR.

## Consequences

- Every graph declares its layout modes and source in one registry; static SVG for README, wiki
  and no-JavaScript readers comes from the same projection and is drift-checked.
- Plan: milestone M011, issues I0068-I0074.
