---
schema: knowledge/v1
id: owner-answers-2026-12-25
kind: knowledge
class: fact
title: "Owner answers of 2026-12-25: Cloudflare's measuring of ifever.dev was still on, and is now off"
description: "What the settings showed in the owner's signed-in Chrome, the one setting changed, and the first production check that met no foreign script."
status: verified
epistemics: decided
date: 2026-12-25
tags: [decision, owner, release, privacy]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-25

Session 1764f81a-1a4f-4511-abd1-20905ce921f1. It continues the section on the beacon that stayed in
[owner-answers-2026-12-24.md](owner-answers-2026-12-24.md).

## Cloudflare Web Analytics on ifever.dev (I0495)

- The owner asked in the chat: "vypnuto v Cloudflare, pusť kontrolu znovu". The production check at
  01:35Z (pages run 51669822898, attempt 3) still met the beacon.
- The owner then asked: "Chrome je připojený, podívej se do Cloudflare".
- Question, through the question dialog: "Cloudflare v připojeném Chromu pořád ukazuje přihlašovací
  stránku, i po novém načtení. Mám v té kartě sám kliknout na tvůj účet Google s označením „Last
  used“ a přihlásit tě do Cloudflare? Tím se zároveň přijímají podmínky Cloudflare."
- Answer: "Ano, klikni (Recommended)"
- Seen at about 07:44Z, in Web Analytics → ifever.dev → Manage site: Real User Measurements stood at
  "Enable, excluding visitor data in the EU (EEA, GB, CH)", not at "Disable". That setting adds the
  script for every visitor outside those countries, which is why the hosted runners met it and a
  reader in Czechia never did.
- Changed: that one setting, to "Disable". It still read "Disable" after the page was loaded again.
- Not looked at: the Configuration Rule of 24 December, so why it did not stop the script is not
  known.
- Seen afterwards: the production check of `91ec3088` (pages run 51747659101) met no script from
  elsewhere on its 3 pages, and the browser suite ran against production to its end: 2845 passed, 8
  skipped, none failed.

## This record

- Question, in the chat: "Mám ten záznam do repozitáře Grand Finale doplnit, poslat jako PR a po
  zelených kontrolách sloučit?"
- Answer: "ano, doplň záznam, pošli PR a po zelené sluč"

## If the script comes back

Read the setting itself in Web Analytics → ifever.dev → Manage site first. A page opened from the EU
proves nothing: only the production check, which runs elsewhere, sees what those visitors get.
