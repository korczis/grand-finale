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

## The "next clean push" plan: branches, lanes and merges

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18
at about 02:38Z, because the plan's rule 0.1 asks to stop on a conflict with a repository rule.
The plan is quoted in [next-clean-push-2026-12-18](next-clean-push-2026-12-18.md).

- Question: "The \"next clean push\" plan asks for one branch, push/clean-integration, with one
  draft PR for S00–S50. The repo rule fleet.landed-work-names-its-issue requires one issue per
  branch, with the issue's slug in the branch name. Which should win?"
- Answer: "Small PRs per issue (Recommended)"
- Question: "Three sessions work in the repo (engine/integrator, me on site/docs, the Lean/mesh
  peer). Who takes which parts of the plan?"
- Answer: "By current lanes (Recommended)"
- Question: "The plan says to ask you before every merge or Pages deploy. Today the integrator
  merges the queue and Pages deploys from main on its own. How should merges go for this plan's
  PRs?"
- Answer: "Ask at milestones (Recommended)"
- Consequence: a branch and pull request per plan issue; the engine session takes S04 and
  S06-S22 (S21 with the formal session), the site and docs session S00-S03, the site-side
  derivations of S23-S34 and S35-S50; the owner approves before the safety fixes land and
  before S49. The ADR the plan calls 0011 is 0016 (0011 is taken).

## The "next clean push" plan: S03, the order of the site lane

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18
at about 03:40Z, after a fifteen-point summary of S01-S02 ([Derivation Map](../../../../docs/wiki/Derivation-Map.md)),
as the plan's S03 asks.

- Question: "S03 of the \"next clean push\" plan: do you approve the summary above (15 points)
  and this order for my lane?"
- Answer: "First path, then derivations (Recommended)"
- Consequence: the site lane first delivers the first person's path of the owner's brief of
  2026-12-18 and S35/S36 (M001); then the derivations by staleness: S33 (Roadmap, ADR index,
  status notes), S26a (the false "schemas generated" claim), S23, S24/S25, S27/S30, S28/S29, S32,
  S34, then S37-S48.
