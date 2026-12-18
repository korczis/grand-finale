---
schema: adr/v1
id: adr-0015
kind: adr
title: "Safety Sessions and geofencing: time-bounded monitoring that never reads silence or a lost fix as an incident"
status: proposed
date: 2026-12-18
tags:
  - product
provenance:
  origin: authored
---

# 15. Safety Sessions and geofencing

- **Status:** proposed. Recorded on the owner's order of 2026-12-18 ("GRAND FINALE — SAFETY
  SESSIONS & GEOFENCING"); the owner chose to record it now and build it after the pre-alpha
  gate (answer in `owner-answers-2026-12-18.md`). The mission text arrived cut off after its
  section 1; what follows uses only the part received.
- **Date:** 2026-12-18

## Context

The owner asked for a new product area, **Grand Finale Safety Sessions**: time-bounded personal
safety monitoring, delegated guardian configuration, geofencing, check-ins, incident evidence and
privacy-scoped alerts, with MapLibre GL JS for geospatial editing. Its stated principles: a
missed check-in is not proof of an accident, disappearance, incapacity or death; an incident
candidate is not a confirmed crash; an unavailable GPS signal is not proof that someone left a
geofence; an alert may be issued under an explicitly authorized, limited safety policy and must
say what is known and what is not; existing disclosure and custody protections are not weakened.

## Decision

1. A safety session is a plan with an end: it runs between a declared start and expiry, on the
   same engine, evidence log and invariants as every other plan (`silence-is-not-death`, R1).
2. A missed check-in, a lost or stale position fix and an unhealthy channel evaluate to
   `unknown`, never to an incident; only evidence the policy names can raise an incident
   candidate, and a candidate is labelled as a candidate in every view and alert.
3. An alert is a separate effect with its own policy and authorization; its text is derived from
   the evidence and states the known and the unknown; location precision is limited per
   recipient by the plan, and every carrier stays simulated until a real adapter is separately
   authorized.
4. Location data never enters a public page, static JSON, search index or log of the site; the
   public demo uses synthetic tracks only.
5. MapLibre GL JS is a candidate for geospatial editing. It is not in `visual-stack.v1`, and
   tiles from a third-party CDN would break the rule that every asset is self-hosted; adopting it
   needs this ADR accepted, the rule amended and a self-hosted or offline tile source.

## Consequences

- Milestone M014 records the work as issues; none starts before the pre-alpha journey test
  passes on production.
- Open until the rest of the mission text arrives: the alert recipients' model, retention of
  session evidence, and which incident signals (if any) a policy may name.
