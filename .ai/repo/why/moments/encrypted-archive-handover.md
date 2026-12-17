---
schema: moment/v1
id: encrypted-archive-handover
kind: moment
title: "An encrypted archive that must reach one person and nobody else"
hook: "the archive was encrypted so well nobody could ever open it"
summary: "Conditional delivery of encrypted material binds the key release to the plan, not to a password note."
status: draft
severity: high
frequency: occasional
weight: 80
audiences: [families, editors-counsel]
areas: [digital-estate]
tags: [atlas, use-case]
signals:
  - id: s1
    text: "You keep material that only one person should ever receive."
  - id: s2
    text: "The key is currently known to you alone."
examples:
  - id: e1
    audience: editors-counsel
    title: "The sealed archive"
    before: "The archive is either unreadable forever or readable too early."
    after: "The archive is delivered to its recipient and the key is released only after the effect's own conditions are met."
---

Conditional delivery of encrypted material binds the key release to the plan, not to a password note. A seeded case of the atlas (rule project.content-is-a-typed-graph): it owes a use-case
page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and
English (milestone M002).
