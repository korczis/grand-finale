---
schema: knowledge/v1
id: pre-alpha-mission-2026-12-18
kind: knowledge
class: fact
title: "The owner's pre-alpha ship mission for Grand Finale (2026-12-18)"
description: "The owner pasted a pre-alpha mission on 2026-12-18: ship one complete local-first journey (choose a template, edit the typed graph, validate and simulate through Rust/WASM, export, import, reproduce in the CLI), productize /architektura/ as an interactive explorer with one real graph per page, Cytoscape.js plus ELK, zero stubs, honest status."
status: verified
epistemics: observed
date: 2026-12-18
tags: [product, pre-alpha, owner]
route: project
provenance:
  origin: authored
---

# The pre-alpha ship mission, distilled

Source: a mission the owner pasted into session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on
2026-12-18 ("GRAND FINALE - PRE-ALPHA SHIP MISSION"). Its closing line: "BUILD THE PRODUCT.
VERIFY THE RESULT. SHIP ONLY WHAT IS REAL."

- **One journey first** (founder or maintainer continuity): choose a template, configure,
  visualize, validate through gf-wasm, simulate, understand, export, import in a fresh browser,
  replay the same trace digest in the CLI, no real effect. A Playwright test of exactly this is
  release-critical.
- **Architecture explorer:** `/architektura/` and `/en/architecture/` with views that exist only
  where data exists (overview, workflow, components, data flow, evidence, trust and security,
  failure and recovery), URL state (`?view=`), and one graph per architecture page from its own
  source (plan model, Rust/Rhai/WASM topology, distributed coordination over engine fixtures,
  threat to control to invariant to test, ecosystem integration from pinned revisions,
  self-hosted CLI workflow); a separate Ghost Mesh explorer with every element's real status.
- **Stack:** Cytoscape.js + ELK in the existing Alpine component layer, per rule
  `project.visual-stack`; no Svelte or React without a comparative spike and an ADR (ADR 0012).
- **Zero stubs** on the shipped path; a legitimate simulation is the engine on synthetic
  evidence. Status uses the seven canonical values (proposed, illustrated, documented, simulated,
  implemented, integration-tested, operationally verified), derived from evidence.
- **Accountless and local-first:** local drafts, export, import, reset, deletion; never real
  keys or sensitive plaintext in localStorage.
- **Out of scope** unless already verified: production Nostr, IPFS, blockchain, threshold
  custody, identity recovery, unattended scheduling, public disclosure, real handovers.
- **Order:** P0-A baseline, P0-B graph engine, P0-C editor, P0-D simulation, P0-E architecture,
  P0-F release gates; small issues, each verified.
