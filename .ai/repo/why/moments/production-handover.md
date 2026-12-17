---
schema: moment/v1
id: production-handover
kind: moment
title: "A production service with no one able to operate it"
hook: "the service went down and the only person with access was unreachable"
summary: "An emergency operational handover gives a trusted operator what they need, and only that."
status: draft
severity: high
frequency: occasional
weight: 110
audiences: [maintainers-founders]
areas: [founders-open-source]
tags: [atlas, use-case]
signals:
  - id: s1
    text: "A production service depends on access only you hold."
  - id: s2
    text: "There is no runbook for someone else."
examples:
  - id: e1
    audience: maintainers-founders
    title: "The outage nobody can fix"
    before: "Customers wait while colleagues search for credentials."
    after: "A trusted operator receives the runbook and scoped recovery means after the plan's conditions hold."
---

An emergency operational handover gives a trusted operator what they need, and only that. A seeded case of the atlas (rule project.content-is-a-typed-graph): it owes a use-case
page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and
English (milestone M002).
