---
schema: moment/v1
id: sudden-hospitalization
kind: moment
title: "A sudden hospital stay cuts all communication"
hook: "was in intensive care for nine days and nobody at work knew"
summary: "Incapacity is usually temporary; the plan must notify and coordinate without assuming the worst."
status: draft
severity: high
frequency: occasional
weight: 40
audiences: [trusted-contacts, families]
areas: [emergencies-incapacity]
tags: [atlas, use-case]
signals:
  - id: s1
    text: "You live alone or travel alone."
  - id: s2
    text: "People depend on you answering within days."
examples:
  - id: e1
    audience: trusted-contacts
    title: "Nine days offline"
    before: "Colleagues assume a holiday; obligations lapse."
    after: "Missed check-ins escalate to named contacts, who attest; nothing irreversible runs, and a confirmation after recovery stands everything down."
---

Incapacity is usually temporary; the plan must notify and coordinate without assuming the worst. A seeded case of the atlas (rule project.content-is-a-typed-graph): it owes a use-case
page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and
English (milestone M002).
