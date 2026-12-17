---
schema: moment/v1
id: repository-succession
kind: moment
title: "Repositories nobody else is allowed to maintain"
hook: "the project had users but only one person with admin rights"
summary: "Repository succession needs prepared rights and instructions; a transfer follows the forge's rules on rights, acceptance and successors."
status: draft
severity: high
frequency: occasional
weight: 100
audiences: [maintainers-founders]
areas: [founders-open-source]
tags: [atlas, use-case]
signals:
  - id: s1
    text: "You are the only owner or admin of repositories others depend on."
  - id: s2
    text: "Nobody has documented who should take over."
examples:
  - id: e1
    audience: maintainers-founders
    title: "The sole maintainer"
    before: "Issues pile up, releases stop, and a fork splits the community."
    after: "Trusted collaborators receive prepared instructions and restricted continuity operations; the private account is never exposed."
---

Repository succession needs prepared rights and instructions; a transfer follows the forge's rules on rights, acceptance and successors. A seeded case of the atlas (rule project.content-is-a-typed-graph): it owes a use-case
page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and
English (milestone M002).
