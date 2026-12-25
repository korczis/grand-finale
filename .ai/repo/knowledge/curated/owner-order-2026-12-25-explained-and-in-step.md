---
schema: knowledge/v1
id: owner-order-2026-12-25-explained-and-in-step
kind: knowledge
class: fact
title: "Owner order of 2026-12-25: demos, tutorials and lessons for what is used, kept in step by tooling, and landed as it goes"
description: "The owner's order, verbatim, and how it is read: related pages change with the work, a gate holds them to their source, and green changes of this work are merged and deployed without a question each."
status: verified
epistemics: decided
date: 2026-12-25
tags: [decision, owner, algoglyph, academy, release]
route: project
provenance:
  origin: authored
---

# Owner order of 2026-12-25

Written by the owner in session ddb8da0c-8ee5-4bef-8e33-80e82dbf312f, and repeated the same day:

> pokracuj pushuj deployuj landuj overuj updatuj prubezne veskere souvisiejici pages, views,
> components, docs, markdowns, //// pridej demos, tutoruials, academy, enforcni update, in sync, via
> tooling, tested, benchmarked, documented, all pages updated, extended, rich, presented, explained,
> visible

(Keep going: push, deploy, land, verify and update every related page, view, component, doc and
Markdown as you go; add demos, tutorials and an academy; enforce the update, in sync, by tooling;
tested, benchmarked, documented; all pages updated, extended, rich, presented, explained, visible.)

# How it is read

- **Landing.** A pull request of this work is merged once its checks pass, without a question each.
  Pull requests of others, and anything the owner did not order, are still asked about.
- **Explained where it is used.** Each algorithm the site uses has its lesson on the ecosystem page,
  in both languages, with exercises that open ready to run (I0510).
- **In step by tooling.** The lessons and the wiki's table are derived from the pinned AlgoGlyph and a
  stale one is refused, never updated by hand.
- **One academy each.** Lessons for people with a plan stay in this site's academy, in plain words;
  lessons about algorithms live in AlgoGlyph's, and this site shows those of the algorithms it uses.

# One pull request for the waiting AlgoGlyph work (asked 2026-12-25, between 14:45Z and 15:21Z)

- Question, through the question dialog: "Fronta kontrol na GitHubu je plná a kvůli ní od 11:59 stojí
  i nasazení webu AlgoGlyph. Smím zrušit dva své čekající běhy, které ještě nezačaly testovat (#176
  akademie a #177 cykly), a poslat je v jednom společném pull requestu s vrstvami plánu, porovnáváním
  slov a opraveným #170? Dřív jsi řekl(a) nerušit nic, proto se ptám."
- Answer: "Spojit do jednoho (Recommended)".
- Read as: these two runs only. The standing rule, that a queued run is waited for, is unchanged.
- Done: AlgoGlyph runs 51792552463 and 51792941347 cancelled. In the second, two short checks had
  already passed; neither had started its build or tests.
- Correction: the question was wrong on one point. The site was not held back: the fast Pages run had
  already deployed `91e23573`, then the head of `main`. Only the slower Pages run was waiting. The
  owner was told so afterwards; the reason that stays is one long run in place of five.
