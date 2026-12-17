---
schema: moment/v1
id: emergency-escalation
kind: moment
title: "An emergency escalation to trusted contacts"
hook: "the right people heard too late, the wrong people too early"
summary: "Escalation has an order, a timing and a cancellation path, and each step is evidence-bound."
status: draft
severity: high
frequency: occasional
weight: 60
audiences: [trusted-contacts]
areas: [emergencies-incapacity]
tags: [atlas, use-case]
signals:
  - id: s1
    text: "You would want specific people told, in a specific order."
  - id: s2
    text: "A false alarm would be costly or frightening."
examples:
  - id: e1
    audience: trusted-contacts
    title: "A false alarm"
    before: "Everyone is alarmed at once and nobody can stand it down."
    after: "Contacts are asked in the declared order; a signed stand-down before the hold ends wins."
---

Escalation has an order, a timing and a cancellation path, and each step is evidence-bound. A seeded case of the atlas (rule project.content-is-a-typed-graph): it owes a use-case
page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and
English (milestone M002).
