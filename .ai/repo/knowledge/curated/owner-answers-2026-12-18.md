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

## Safety Sessions and geofencing: when

Asked through the question dialog in session 0c79eb9d-1937-449e-be67-a377694e6c2f on
2026-12-18, after the owner pasted "GRAND FINALE — SAFETY SESSIONS & GEOFENCING" (the text
arrived cut off after its section 1). Question and answer verbatim:

- Question: "Zadání „SAFETY SESSIONS & GEOFENCING“ přišlo useknuté (končí v sekci 1 u
  „Previously observed HEAD“). Je to nová produktová oblast se sledováním polohy, novou knihovnou
  MapLibre (blokující pravidlo visual-stack ji nezná) a výstrahami. Kdy ji máme začít?"
- Answer: "Zapsat teď, stavět po pre-alpha (Recommended)"
- Consequence: ADR 0015 (proposed) and milestone M014 with issues I0111-I0123, sliced in the
  brief's delivery order once its full text arrived; no code before the pre-alpha journey test
  passes on production.
- Superseded later the same day: the owner ran `/orchestrate` with the full brief and the words
  "udelej kompoennty, layoutu, sjednot, rozvin, paramtrizuj, derived, infered, dynamic, generic
  + poctivivy pribeh" (session 0c79eb9d-1937-449e-be67-a377694e6c2f). Building M014 starts now,
  in the brief's order, beside the pre-alpha queue; every page states what is built and what is
  not.

## Hosted CI stall: wait, no self-hosted runner

2026-12-18 about 02:35Z, session 0c79eb9d-1937-449e-be67-a377694e6c2f. GitHub Actions had run
almost no hosted job on the korczis account for about an hour (grand-finale: 37 runs queued, one
job started in that hour; prismatic-majordomus and korczis.github.io stalled too). Actions were
enabled and the account's Actions usage cost nothing. Question and answer verbatim:

- Question: "GitHub Actions má na účtu korczis skoro hodinu 0 běžících jobů (grand-finale: 37 ve
  frontě, za hodinu se rozběhl jediný job; prismatic-majordomus a korczis.github.io stojí taky).
  Actions jsou zapnuté a vyúčtování ukazuje 0 Kč. Čekají na to #48 (graf), #52 (laťka
  /pro-koho/) a 11 PR Safety enginu. Co s tím?"
- Answer: "Čekat na hosted (Recommended)"
- Consequence: no self-hosted runner is registered for this public repository and no queued run
  is cancelled; the merge queue waits, and work continues locally with the site build and the
  Playwright suite run as CI runs them.

## Safety Sessions brief pasted into the homenet loop: handed to this repository

2026-12-18, relayed by the homenet session ("Majordomus tailnet dokumentace"), which asked the
owner through AskUserQuestion where the pasted Grand Finale Safety Sessions brief should run.
Answer as relayed verbatim: "Hand it to that session (Recommended)", meaning the session that owns
~/dev/grand-finale. The homenet session touches nothing here and records the same answer in its
own repository. Consequence: the brief is the same mission already sliced as M014 (ADR 0015,
issues I0111-I0146); its order, two reference scenarios first, is the order the engine stack
(#47 to #59) follows.
