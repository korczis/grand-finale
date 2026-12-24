---
schema: knowledge/v1
id: owner-answers-2026-12-24
kind: knowledge
class: fact
title: "Owner answers of 2026-12-24: Cloudflare's measuring is turned off, #180 merges and deploys"
description: "The owner's two answers, verbatim, after the production check of #179 failed on Cloudflare's beacon, and what was seen afterwards."
status: verified
epistemics: decided
date: 2026-12-24
tags: [decision, owner, algoglyph, release, privacy]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-24

Asked together through the question dialog in session ddb8da0c-8ee5-4bef-8e33-80e82dbf312f. The
questions and the answers are quoted verbatim; both were read shortly before 2026-12-24T00:08Z.

## Cloudflare Web Analytics on ifever.dev (I0495)

- Question: "Kontrola produkce ifever.dev padá jen kvůli Cloudflare: Web Analytics vkládá
  návštěvníkům mimo EU do stránek měřicí skript. Naše stránky ho zablokují, ale chyba zůstane v
  konzoli a shodí 1220 z 2634 testů. Vypneš to v Cloudflare? (Web Analytics → ifever.dev → Manage
  site → Disable)"
- Answer: "Vypnul(a) jsem to (Recommended)"
- Seen afterwards: the production check of `ec109dbb` (pages run 51470012053, 00:52Z to 01:52Z)
  reached its limit of 60 minutes with 1118 failed tests, every one of which had failed on the
  beacon in the run before (51399952284, where each of the 3660 failed attempts names it). The
  second run was stopped before it wrote its reasons, so that the beacon was still there is
  inferred, not read.
- Consequence: `scripts/served-scripts.mjs` opens the served pages in a browser before the suite and
  names such a script in seconds.

## Merging #180 (I0499)

- Question: "PR #180 v korczis/grand-finale (validate_plan vrátí i hotovou otázku, kterou si klient
  nechá ověřit na serveru AlgoGlyphu) má všechny kontroly zelené, ale nikdo další ho nerevidoval.
  Mám ho sloučit do main, čímž se nasadí na ifever.dev?"
- Answer: "Sloučit a nasadit (Recommended)"
- The option named its cost: no independent review, and a red production check while Cloudflare adds
  its script.
- Consequence: #180 merged at its checked head `328cf08f` as `ec109dbb`; production served it.
