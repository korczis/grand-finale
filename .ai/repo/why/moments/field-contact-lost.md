---
schema: moment/v1
id: field-contact-lost
kind: moment
title: "Contact is lost during a field assignment"
hook: "the network was down for a week, as it often is"
summary: "Outages are routine in the field; silence on an unhealthy channel is unknown, and unknown pauses."
status: draft
severity: high
frequency: occasional
weight: 200
audiences: [field-workers, trusted-contacts]
areas: [high-risk-environments]
tags: [atlas, use-case]
signals:
  - id: s1
    text: "You work where networks fail often."
  - id: s2
    text: "False alarms would endanger you or others."
examples:
  - id: e1
    audience: field-workers
    title: "A routine blackout"
    before: "A missed check-in triggers alarms that reveal where you are."
    after: "An unverified channel makes the outcome unknown; the plan pauses rather than escalating loudly."
---

Outages are routine in the field; silence on an unhealthy channel is unknown, and unknown pauses. A seeded case of the atlas (rule project.content-is-a-typed-graph): it owes a use-case
page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and
English (milestone M002).
