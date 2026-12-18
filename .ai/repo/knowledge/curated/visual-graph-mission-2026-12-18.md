---
schema: knowledge/v1
id: visual-graph-mission-2026-12-18
kind: knowledge
class: fact
title: "The owner's Visual Graph Engine mission for Grand Finale (2026-12-18)"
description: "The owner pasted an implementation mission on 2026-12-18: every workflow, decision, topology and trace as a derived, automatically laid out, interactive graph; Cytoscape.js plus ELK in one static island; the Rust plan as the one source; a visual editor, a simulation player and Ghost Mesh scenes; seven milestones."
status: verified
epistemics: observed
date: 2026-12-18
tags: [visualisation, editor, simulation, owner]
route: project
provenance:
  origin: authored
---

# The Visual Graph Engine mission, distilled

Source: a mission the owner pasted into session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on
2026-12-18 ("Claude Code Mission: Grand Finale Visual Graph Engine"). Its objective, verbatim:
"Every meaningful Grand Finale workflow, decision, system topology, and execution trace must be
visually beautiful, automatically laid out, understandable to nontechnical users, editable where
appropriate, and derived from its authoritative source data." Its closing line: "Beautiful
graphs. Deterministic semantics. No invented capabilities. No central server. One source of
truth."

## What it requires

- **Stack:** `@xyflow/svelte` for the graph UI and `elkjs` (ELK Layered, in a worker) for layout,
  compiled into a self-contained island inside the Zola site; no migration to Svelte, no
  production Node server, pinned versions; Cytoscape.js + ELK or Rete.js + ELK only on a
  documented blocker (ADR 0012).
- **One graph, many projections:** Semantic Graph → Visual Projection → ELK Layout → Cytoscape.js.
  Visual-only state never changes authorization; dragging keeps the plan digest; a semantic edit
  re-validates in Rust/WASM and invalidates a stale authorization.
- **Renderer:** custom node cards per kind (schedule, challenge, window, branch, attestation,
  quorum, action, pause, complete) with icon, title, description, typed ports, status,
  parameters, details and validation; custom labelled edges (confirmed, window elapsed, unknown,
  quorum met or unmet, authorized, cancelled); colour never the only signal; unknown is not
  failure, and a missed confirmation is not proof of death.
- **Layout modes:** horizontal, vertical (phones), compact, detailed, focus, execution; worker
  layout with stale results discarded; auto layout, re-layout, fit, reset, save and restore.
- **Editor:** add and remove registered nodes, connect typed ports, inspector, undo and redo,
  import and export, local save, reset, simulate; validation that says where, what and how to fix.
- **Simulation player:** play, pause, step both ways, speed, timeline synchronised with the graph
  both ways, every simulated release labelled SIMULATED, trace and digest exactly the engine's.
- **Architecture scenes A-G** for the Ghost Mesh proposal (identity, storage, transport and
  observation, coordination, custody, publication boundaries, failure recovery), each showing its
  real status: proposed.
- **Derived everywhere:** one graph registry; interactive, static SVG, README and wiki figures,
  accessible linear text and OG images from the same source, drift-checked by xtask and the site
  build.
- **WebMCP:** read-only tools (`gf.graph.inspect`, `focus`, `layout`, `describe`, `export`,
  `gf.trace.inspect`, `focus`, `gf.plan.validate`, `simulate`) with feature detection; no key,
  share, secret or release execution.
- **Quality:** unit, Rust, property, Playwright and visual regression tests; measured performance
  with a budget; bilingual; keyboard and reduced motion; no fabricated numbers or screenshots.
- **Milestones M1-M7** (spike, projection and layout, renderer, editor, player, architecture and
  documentation projections, WebMCP and finishing), recorded as M011 with I0068-I0074.
- **First deliverable:** a working vertical slice: existing plan JSON → projection → ELK →
  Cytoscape.js → gf-wasm simulation → highlighted trace.
