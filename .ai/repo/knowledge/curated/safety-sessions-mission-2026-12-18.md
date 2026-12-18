---
schema: knowledge/v1
id: safety-sessions-mission-2026-12-18
kind: knowledge
class: fact
title: "The owner's Safety Sessions, geofencing and guardianship mission (2026-12-18)"
description: "The owner pasted a mission on 2026-12-18 extending Grand Finale to time-bounded, explicitly authorized safety sessions with guardianship and generic geofencing; P0 is two engine-run synthetic journeys (child walking home, motorcycle ride) with CLI/WASM parity, a MapLibre editor and graph, map and timeline in sync; real background monitoring and delivery are P2 and never shown as operational."
status: verified
epistemics: observed
date: 2026-12-18
tags: [product, safety, geofencing, guardianship, owner]
route: project
provenance:
  origin: authored
---

# Safety Sessions, distilled

Source: "GRAND FINALE - SAFETY, GEOFENCING & GUARDIANSHIP", pasted by the owner into session
73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18, with the addition, verbatim: "nezapomen na
projekt algoglyph (ve smyslu integrace)". Its closing line: "Deliver the working pre-alpha
increment, not a collection of promises."

- **The concept:** a safety session is an explicitly authorized, time-bounded monitoring and
  escalation workflow with a finite lifecycle; session lifecycle, observation status and alert
  delivery are three separate states. A browser tab is never an unattended monitor.
- **One model:** the Rust engine stays the only evaluator; plan/v1 stays compatible; new
  versioned contracts (session, geo evidence, guardian grant, safety alert); unknown fields are
  refused. No JavaScript rules engine, no second graph schema.
- **Guardianship** is first-class and narrow: no covert mode, no unlimited or indefinite
  monitoring, no hidden recipients, no silent observers, no public location links. A signature
  does not prove legal guardianship; that assumption is written down.
- **Geofencing is generic:** circle, polygon with holes, route corridor, origin and destination,
  several named regions; WGS84, GeoJSON [lon, lat] as the projection; accuracy, hysteresis,
  dwell, freshness and implausible jumps decide, and an undecidable crossing is unknown.
- **Evidence kinds stay apart:** a deliberate check-in is the only confirmation; a heartbeat, a
  fix or a page visit never is; an SOS is deliberate; an incident candidate is never a crash.
- **Effect classes:** A safety notification, B location disclosure, C sensitive private release,
  D public disclosure, each with its own invariants; S1 and R1 are unchanged; a missed heartbeat
  never releases documents and an SOS never publishes.
- **P0:** Child Walking Home and Motorcycle Safety Ride run through the engine on synthetic
  evidence with matching CLI and browser traces, a MapLibre editor (no commercial key, an
  offline synthetic demo), graph, map, timeline and alert preview in sync. **P1:** the other
  personas from the same model. **P2:** native adapters, independent observers, real delivery,
  never shown as operational.
- **Split agreed on the mesh (2026-12-18):** the engine peer owns the contracts, ADR 0015
  (decision 8 fixes the shapes: integer e7 positions, geofence and geo-evidence/v1, WASM
  geo_evaluate and the GeoJSON conversions), the geo engine, effect classes, fixtures, scenarios,
  CLI parity and the journey; the site peer owns the MapLibre editor, offline tiles, the
  visual-stack row, graph/map/timeline sync and the player; the copy peer the persona and
  scenario copy; the formal peer the Lean candidates.
- **AlgoGlyph integration:** the geo engine smooths fixes with AlgoGlyph's One Euro filter
  (`algoglyph-kernels`, feature `one-euro`, at the revision the workspace already pins); an
  unavailable, stale or revoked fix resets it, so it never turns unknown into known. The map
  takes its look from AlgoGlyph's tokens like the rest of the site.
