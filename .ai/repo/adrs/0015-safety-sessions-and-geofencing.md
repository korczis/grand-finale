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
  SESSIONS & GEOFENCING", with a Czech product brief). The owner first chose to record it and
  build it after the pre-alpha gate, then ordered the build to start the same day through
  `/orchestrate` (both in `owner-answers-2026-12-18.md`).
- **Date:** 2026-12-18
- **Measured at:** `8796ed3` (main). `Role` has only `principal`, `friend` and `coordinator`
  (`crates/gf-model/src/plan.rs`). The contracts are `plan/v0`, `plan/v1`, `evidence/v1`,
  `scenario/v1`, `trace/v1`, `connectors/v1`, `academy/v1` and `site-sim/v1`. No geometry,
  location or guardian concept exists in the crates, registries or fixtures.

## Context

Grand Finale handles long loss of contact. The owner wants the same engine to cover short,
bounded safety: a child walking home, a motorcycle ride, a hike, a solo worker. The new area is
**Grand Finale Safety Sessions**. Its principles, as given:

- A missed check-in is not proof of an accident, disappearance, incapacity or death.
- An incident candidate is not a confirmed crash.
- An unavailable GPS signal is not proof that someone left a geofence.
- An alert may go out under an explicitly authorized, limited safety policy. It must state what
  is known and what is not.
- Existing disclosure and custody protections are not weakened.

## Decision

1. **One engine, one session.** A safety session is one activated, time-bounded session that
   references a plan by its digest and revision. It is not a permanent monitoring relationship.
   It declares:
   - its id, subject and organizer, and the authorizing principals;
   - its start, expiry and maximum duration;
   - optional geographic constraints;
   - the check-in cadence, the accepted confirmation evidence, and the reminder and escalation
     deadlines;
   - the recipients and the permitted location disclosure;
   - expiry and retention;
   - cancellation and emergency-stop behaviour.

   The session pins its policy and authorization. Changing recipients, tracking scope or
   duration is a material change and needs a new authorization. Every statement binds the
   session id and a nonce, so evidence cannot be replayed into another session. Existing
   `plan/v1` scenarios keep their meaning and their digests.
2. **Roles.**
   - The new roles are subject, organizer, guardian, observer and recipient. One person may
     hold several of them.
   - A guardian's authority comes from a scoped, versioned, time-limited grant. The subject can
     see the grant.
   - A guardian cannot widen recipients, precision or duration beyond what was signed.
   - There is no covert mode, no secret contact and no indefinite tracking.
3. **Geography as evidence, in Rust only.**
   - Geometries: circle, polygon, route corridor, and start and destination zones, in GeoJSON.
   - Each sample carries provenance, a timestamp, accuracy, a session binding and freshness.
   - The engine derives enter, exit, dwell, arrival, route deviation, stale location, GPS
     unavailable, permission revoked and implausible jump.
   - It uses coordinate validation, spherical distance, polygon containment, corridor
     proximity, accuracy uncertainty, hysteresis, minimum dwell, stale rejection and
     deterministic ordering.
   - A missing, stale or inaccurate fix is `unknown`, never an exit.
   - Rhai only selects among normalized outcomes. JavaScript never re-implements these
     semantics.
4. **Four authorization classes, enforced separately.**
   - The classes are (a) a time-bounded private safety notice, (b) private location disclosure,
     (c) the existing sensitive document release and (d) the existing public disclosure.
   - A verified SOS may raise (a) without a friend quorum.
   - A missed scheduled check-in may raise a bounded "unable to establish contact" notice.
   - Neither may authorize (c) or (d).
   - S1 and R1 stay unchanged for (c) and (d). The engine refuses any path from a class (a) or
     (b) trigger to a (c) or (d) effect, and tests prove the refusal.
   - A device heartbeat is a separate signal from deliberate confirmation that the person is
     safe.
5. **Truthful alerts.**
   - An alert's text is derived from the evidence and states what is known and what is not
     (for example: "contact lost, the last position is 12 minutes old, the cause is unknown").
   - An incident candidate is always called a candidate.
   - Location goes out only when the plan authorizes it, at the authorized precision, and only
     for alerts by default.
   - Every simulated alert is labelled SIMULATED. A delivery is never claimed without evidence.
6. **The limits stated in the product.**
   - A static Pages app is not an always-on observer.
   - A browser can demonstrate foreground geolocation only after explicit permission. It cannot
     promise unattended geofencing while it is suspended.
   - Unattended alerting needs an independent observer that knows the signed session, the
     heartbeat schedule, the window, the policy and the recipients, plus a working delivery
     channel. Both the docs and the UX say so.
   - Native adapters (iOS Core Location, Android Geofencing, wearable incident evidence,
     independent delivery) are versioned and inert until they are tested on real devices.
   - No cross-platform crash-detection API is invented. Wearable fall detection is promised
     only after its platform's entitlement terms are verified.
7. **The map.**
   - MapLibre GL JS is proposed as the geofence editor and renderer. It is never the
     authorization boundary.
   - It is not in `visual-stack.v1`. Adopting it means amending that rule, vetting the tile
     source's licence, request privacy and caching, and shipping an offline synthetic map
     fixture so the demo and the tests need no third-party tile host.
   - No real coordinates appear in a public artifact, a shared URL or a log.

8. **Numbers and shapes.** GF-CJ1 refuses fractions (`crates/gf-model/src/canonical.rs`), so the
   signed contracts carry integers only. A position is `{lat_e7, lon_e7}` (degrees times 10^7,
   about 1 cm). Distances are whole metres and times whole seconds.
   - A geofence is `{id, kind, role, label, node?, hysteresis_m, min_dwell_s}` plus its shape:
     - `circle`: `center` and `radius_m`;
     - `polygon`: `rings`, the first ring the outline and any later rings holes;
     - `corridor`: `path` (two or more points) and `half_width_m`.
   - `role` is one of `zone`, `start`, `destination` or `route`.
   - v1 refuses a shape that spans the antimeridian or a pole. This is a stated limit, not a
     silent error.
   - v1 refuses a polygon whose rings touch or cross, themselves or each other (I0502). Inside is
     read from how often the outline goes round a place, so the middle of a star drawn in one
     stroke would be outside.
   - GeoJSON (RFC 7946, `[lon, lat]` in WGS84) is the import and export projection: a Feature
     with Point, Polygon or LineString geometry. Its `properties` carry the same keys. The
     conversion lives in Rust, is served through WASM and round-trips exactly at 7 decimals.
   - A geo observation (`grand-finale.geo-evidence/v1`) is
     `{session, plan_digest, observer, nonce, seq, kind, position?, accuracy_m?, provenance,
     sensor_time}`, signed like every statement.
     - `kind` is `fix`, `unavailable` or `permission_revoked`.
     - `provenance` is `gnss`, `network`, `manual` or `synthetic`.
     - The host assigns the receive time and the log position. `sensor_time` is a claim and
       never places an observation in a window.
   - The geometry runs on f64, using only IEEE basic operations, `sqrt` and the engine's own
     trigonometry written in Rust, with no platform libm. The same input therefore gives the
     same bits in native code and in WASM.
   - The trace records decisions and whole-metre distances, never raw floats.
   - **AlgoGlyph integration.** Fixes are smoothed over time with AlgoGlyph's One Euro filter
     (`algoglyph-kernels`, feature `one-euro`, at the revision already pinned for Kahn's order),
     in local metres, before an enter, exit or deviation is decided.
     - The filter uses only basic IEEE operations, so native code and WASM agree.
     - Its parameters are scaled integers in the contract.
     - An unavailable, stale or revoked observation resets it, so smoothing never turns
       `unknown` into a position.
     - The site explains the smoothing by linking AlgoGlyph's One Euro page.

## Consequences

- Milestone M014 delivers in the order of the brief: the contract, geo evidence, the
  authorization classes, the child walking home scenario, the motorcycle ride scenario, the map
  editor, the workflow and trace sync, the persona pages, browser/CLI equivalence, the security,
  privacy and accessibility evidence, then the release candidate. Native contracts and the
  independent witness are their own slices.
- The two reference scenarios are complete before the catalogue grows to the other seven
  personas.
- The build runs beside the pre-alpha queue, one slice per pull request. Real device
  monitoring and real notifications stay outside pre-alpha unless they are separately verified
  and authorized.
