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

Asked through the question dialog in session ddb8da0c-8ee5-4bef-8e33-80e82dbf312f. The first two
questions and answers are quoted verbatim and were read shortly before 2026-12-24T00:08Z; of the
later ones the answers are verbatim and the questions are told.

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

## Later the same day: #181 and the beacon that stayed

- About 02:3xZ, whether to merge #181 (I0500): "Sloučit a nasadit (Recommended)". Merged as
  `cf34e170`; production served it.
- At the same time, whether Cloudflare's setting really reads Disable: "Je tam Disable
  (Recommended)". The production check still met the beacon on `/`, `/en/` and a rule page at 03:13Z
  and 03:15Z (pages run 51494038843).
- About 11:03Z, whether a Configuration Rule that disables Real User Monitoring for all incoming
  requests is deployed: "Pravidlo je nasazené (Recommended)". The check at 11:05Z still met the
  beacon from a hosted runner in another region; from this machine it is not served.
- About 11:06Z, how to go on: "Podívej se sám v Chromu (Recommended)": look at the settings in the
  owner's signed-in Chrome and turn off only the measuring for ifever.dev. Not done that day: the
  browser extension was not connected. Done on 25 December, when the setting turned out to be on:
  [owner-answers-2026-12-25.md](owner-answers-2026-12-25.md).

## Merging #182 (I0501)

- Question: "PR #182 v korczis/grand-finale přidává na stránku API tlačítko, kterým si čtenář nechá
  zkontrolovaný plán ověřit serverem AlgoGlyphu přímo v prohlížeči. Všechny kontroly PR jsou zelené.
  Mám ho sloučit do main a tím nasadit na ifever.dev?"
- Answer: "Sloučit a nasadit (Recommended)"
- The option named its cost: no person read the code, only an independent agent, and the production
  check may stay red while Cloudflare adds its script.
- Consequence: #182 merged at its checked head `6b7ea255` as `bd8a4f17`.

## 25 December: merging AlgoGlyph #166

- Asked at 00:16Z on 25 December, answered by 00:57Z: "Mám sloučit PR #166 v AlgoGlyphu do hlavní
  větve? Přidává celý balíček pro hledání průsečíků úseček (ccw-intersection), zrychluje start
  laboratoře, opravuje spuštění příkladu před načtením stránky a zpřesňuje testy v prohlížeči. Všech
  29 kontrol prošlo. Čekají na něj obě připravené změny v Grand Finale."
- Answer: "Sloučit (Recommended)"
- The option named a cost of two to three hours of the merge queue; GitHub merged it at once, with
  no further run.
- Consequence: #166 merged at its checked head `5f282b44` as `76dbcb7d`, the revision I0502 pins.
