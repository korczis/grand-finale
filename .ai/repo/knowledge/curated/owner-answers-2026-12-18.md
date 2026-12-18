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
