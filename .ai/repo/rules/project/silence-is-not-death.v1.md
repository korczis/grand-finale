---
id: project.silence-is-not-death
version: 1
kind: rule
title: "A missed check-in is a workflow state, never proof of death"
description: "Six states stay separate in the engine, the editor and every page: a confirmation, a trusted attestation, no valid confirmation observed, observation of unknown completeness, an independently evidenced event, and an effect whose own conditions are met."
statement: "No code path, document or page equates silence with death or with incapacity. Silence on a channel whose health is not verified for the whole window is `unknown`, and unknown pauses. An irreversible effect runs only under its own authorization and evidence policy."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "the engine half is enforced by gf-model S1 and gf-engine R1 and their tests; the prose half (README, site, stories) is judged by a reviewer until a wording lint exists"
---

# Rationale

The owner's vision of 2026-12-17: "potvrzení, že někdo žije, není totéž co nepotvrzení, že
zemřel" (a confirmation that someone is alive is not the same as a missing confirmation that
they died), and the specification: "A missed check-in never proves death." The person may be
missing, detained, in hospital, isolated, under pressure or simply out of reach.

# The six states

1. The principal confirms availability or intent (a signed reply to a fresh challenge).
2. A trusted person provides a valid attestation.
3. No valid confirmation has been observed.
4. The completeness of observation is unknown (a channel was not proven healthy).
5. A separately specified event, such as death, is independently evidenced.
6. One effect's own execution conditions are satisfied.

A plan moves from 3 to escalation, never to 5. State 6 is judged per effect.

# Enforcement

- `gf-model` validator S1: every path to an `action` passes a `window` by `elapsed` and a
  `quorum` by `met`, and takes no `unknown` edge.
- `gf-engine` R1: the path actually taken satisfies the same at runtime.
- S1b and R1b (semantics 2, ADR 0019): a duress reply is a signal the person sent, never a reading of
  silence. It alone stands in for `elapsed`, and only on the way to the effects listed for it.
- Prose: README, site and stories use the six names; a page that says a missed check-in means
  death is a defect.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
