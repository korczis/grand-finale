---
schema: knowledge/v1
id: owner-answers-2026-12-19
kind: knowledge
class: fact
title: "Owner answers of 2026-12-19: #136 lands once its checks are green"
description: "The owner's answer, verbatim, to whether pull request #136 may be merged and deployed after its checks pass on the new main."
status: verified
epistemics: decided
date: 2026-12-19
tags: [planning, decision, owner]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-19

## Pull request #136

Asked through the question dialog in session 0bc437c9-5443-4fc7-ac03-ca36a4d63752 on 2026-12-19 at
about 00:40 local time (2026-12-18 23:40Z), in Czech; quoted as asked.

- Question: "Smím sloučit Grand Finale #136 do `main` a nasadit ho, až mu po dnešním sloučení s
  `main` znovu projde celá CI? Přidává odkazy z invariantů v článku na jejich důkazy, opravuje
  nepravdivou větu o pojistkách, doplňuje chybějící testy a zapisuje hotové issues. Předchozí verze
  měla CI celou zelenou."
- Answer: "Ano, po zelené CI (Recommended)"
- What the option said: "Sloučím ho, až bude web a testy zelené a předchozí nasazení ověřené, pak
  zkontroluji živý web a otevřu ti ho. Cena: další nasazení Grand Finale dnes v noci."
- Consequence: #136 lands at 1675eff2, whose checks are green, once the deploy before it is verified.
