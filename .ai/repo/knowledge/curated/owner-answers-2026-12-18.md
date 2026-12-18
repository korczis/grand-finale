---
schema: knowledge/v1
id: owner-answers-2026-12-18
kind: knowledge
class: fact
title: "Owner answer of 2026-12-18: the remaining work is split into .ai plan issues"
description: "The owner's answer, verbatim, to how the request to split the work into smaller tasks is meant: each remaining step becomes its own issue in .ai/repo/project, with its own branch, pull request and CI."
status: verified
epistemics: decided
date: 2026-12-18
tags: [planning, decision, owner]
route: project
provenance:
  origin: authored
---

# Owner answer of 2026-12-18

Asked through the question dialog in session 0c79eb9d-1937-449e-be67-a377694e6c2f on
2026-12-18, after the owner had written "rozdel si na mensi ukoly" (split it into smaller
tasks) three times. Question and answer are quoted verbatim.

## Smaller tasks

- Question: "Píšeš „rozděl si na menší úkoly“ už potřetí a moje tabulky kroků to zřejmě
  neřeší. Jak to myslíš?"
- Answer: "Issues v .ai plánu (Recommended)"
- Consequence: milestone M005 and issues I0020-I0028 under `.ai/repo/project/`; each issue
  lands from its own `<type>/<slug>` branch and pull request with its own CI, and is stamped
  done only with its served commit and a real-browser check as evidence.

## Standing order: interlink, derive, enforce, close (chat, same session)

Written by the owner in chat on 2026-12-18, together with the PRE-ALPHA ship mission, quoted
verbatim:

> vsude kudy jdes, tak propojuj linky, pridavej interaktivotu, sjednocuj, unifikuj, uzavirej
> issues, milestones / vse zhutnuj, propojuj, odvozuj, derive, infere, dynamic, generic,
> documentuj v .ai, enforce, updatuj veskre pages, public homepage, hezky to promo, moc moc
> pekny

Applied as a working rule for every change in this repository:

- Every change links what it touches: each mention leads to its page, source or record, and a
  connection inside a page is a link to both ends.
- Whatever data can give is derived through `cargo xtask gen`, never typed, and `gen --check`
  refuses stale output.
- A capability with state to show gets an interactive view on the page that explains it.
- Each landed change stamps its issue done once production serves it and a real browser checked
  it, and the milestone closes with its last issue.
- Pages, the public homepage and its promotion are kept at the owner's bar with each change;
  the mission's own record is `pre-alpha-mission-2026-12-18`.
