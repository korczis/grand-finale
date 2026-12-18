---
schema: adr/v1
id: adr-0012
kind: adr
title: "Node graphs are one Svelte Flow island laid out by ELK, projected from the plan"
status: accepted
date: 2026-12-18
tags:
  - site
  - visualisation
provenance:
  origin: authored
---

# 12. Node graphs are one Svelte Flow island laid out by ELK, projected from the plan

- **Status:** accepted (the owner's mission of 2026-12-18 chose the stack; knowledge
  `visual-graph-mission-2026-12-18`)
- **Date:** 2026-12-18
- **Amends:** rule `project.visual-stack` (adds Svelte Flow and ELK.js for node graphs)

## Context

The plan is a typed, acyclic graph, but the site shows it as static SVG and the browser editor
edits fields, not the graph. The owner ordered a node-based editor, a simulation player on the
graph and architecture scenes, all derived from authoritative data, with automatic layout.

## Decision

1. **One pipeline:** `grand-finale.plan/v1` (and the trace the engine returns) → a semantic
   projection → ELK Layered (in a Web Worker) → Svelte Flow. The projection never adds a
   transition; positions live in each node's `ui`, which the plan digest already excludes.
2. **One island, compiled at build time:** Svelte 5 and `@xyflow/svelte` are compiled by the site
   build into static assets under `site/static/graph/`, loaded only on pages that mount a graph.
   No production server, no second app shell; Flowbite, Alpine and Zola stay the shell.
3. **The engine stays the authority:** validation and simulation call gf-wasm; the island never
   evaluates a plan in JavaScript.
4. **Pinned versions** (2026-12-18, npm, public registry): `@xyflow/svelte` 2.1.0 (MIT),
   `svelte` 5.61.1 (MIT), `elkjs` 0.12.2 (EPL-2.0 or GPL-3.0-or-later). ELK.js is used
   unmodified; the built bundle carries its licence notice and a link to its source.
5. **Fallback:** Cytoscape.js with its ELK extension is the documented alternative if a
   reproducible blocker appears; switching needs a new ADR with the evidence.

## Consequences

- The site build gains a compile step; its output is covered by the same Playwright coverage gate.
- Every graph declares its layout modes and source in a registry; static SVG for README, wiki and
  no-JavaScript readers is produced from the same projection and checked for drift.
- Plan: milestone M010, issues I0059-I0065.
