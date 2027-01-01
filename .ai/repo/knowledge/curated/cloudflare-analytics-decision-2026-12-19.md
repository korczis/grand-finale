---
schema: knowledge/v1
id: cloudflare-analytics-decision-2026-12-19
kind: knowledge
class: fact
title: "Owner answers of 2026-12-19: Cloudflare Web Analytics on ifever.dev is turned off, and every page carries a CSP"
description: "Three sessions asked the owner about Cloudflare on ifever.dev within half an hour and got different answers; asked to choose, the owner answered \"Vypnout + CSP (Recommended)\" for the analytics beacon, while Always Use HTTPS stays off for now. This note quotes the questions and answers verbatim and says which one binds."
status: verified
epistemics: decided
date: 2026-12-19
tags: [decision, owner, privacy, hosting, production]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-19: Cloudflare Web Analytics on ifever.dev

Asked through the question dialog in session 93e53061-3596-4464-986d-2a5835852dce (process
90751, transcript 1525d18f-515a-45f3-ac12-a4c67895e127). Questions, options and answers are quoted
verbatim; times are UTC, read from the transcript. **The binding answer is the last one:
"Vypnout + CSP (Recommended)".**

## What was found

- The Pages run 50504318065 deployed fae0009a (#168), and its production check (job `verify`)
  failed in four tests: `golden-path.spec.mjs` and `own-keys.spec.mjs`, each in both languages,
  on every try. On the GitHub runner every page loaded
  `https://static.cloudflareinsights.com/beacon.min.js/vce701823e78c4301a35b7e07294d87301792088814092`,
  and the own-keys page also sent `POST https://ifever.dev/cdn-cgi/rum?`. The tests refused both
  ("nothing is sent to another origin", "nothing is sent anywhere").
- From the author's machine in the EU, between 19:41Z and 19:44Z, no page carried the beacon. A
  real browser sent nothing beyond the site on six pages, those two tests' pages among them, and
  0 of 20 fresh HTML responses of the own-keys page named the beacon.
- That matches Cloudflare's default for free domains since 2025-10-15: Web Analytics on, with an
  option to exclude visitors in the EU ("The RUM Diaries: enabling Web Analytics by default",
  blog.cloudflare.com). Only the owner's Cloudflare account can change it.

## First question (asked 19:43:06Z, answered 20:06:48Z), superseded

- Header: "Cloudflare"
- Question:
  "ifever.dev (grand-finale) za proxy Cloudflare: produkční kontrola nasazení fae0009a (verify job,
  19:21Z) selhala ve 4 testech. Cloudflare do stránek vkládá svůj analytický beacon
  (static.cloudflareinsights.com/beacon.min.js) a posílá data na /cdn-cgi/rum. Z mého stroje v EU
  ho nevidím (0 z 20 odpovědí, ani prohlížeč nic neposílá), runner GitHubu v USA ano. To odpovídá
  výchozímu nastavení Cloudflare Web Analytics pro free domény od 15. 10. 2025 s volbou „Exclude
  EU“. Web přitom slibuje a testuje, že nic neposílá jinam. Vypnout to může jen tvůj účet
  Cloudflare. Co s tím?"
- Options offered:
  - "Vypnu Web Analytics (Recommended)": "V Cloudflare: Analytics & Logs → Web Analytics →
    ifever.dev → Manage site (nebo Manage RUM Settings) → Disable, případně v Advanced Options
    vypnout automatic setup. Pak znovu spustím ověření produkce a beacon zkontroluji z EU i z
    runneru v USA. Cena: žádné návštěvnické statistiky od Cloudflare."
  - "Nechat analytiku": "Beacon zůstane. Upravím testy a texty webu, které slibují, že nic
    neodchází jinam, a doplním to na stránky o soukromí. Cena: data návštěvníků mimo EU jdou do
    Cloudflare a ochranný test se oslabí."
  - "Jen DNS, bez proxy": "Záznam ifever.dev přepneš v Cloudflare na DNS only (šedý mráček) a
    stránky bude servírovat přímo GitHub Pages. Cena: přijdeš o nastavení Cloudflare (Always Use
    HTTPS, cache) a GitHub Pages musí pro doménu vydat vlastní certifikát, což chvíli trvá."
- Answer: "Nechat analytiku"

Acting on it, #173 allowed exactly the beacon and its report in the two production checks and
named the analytics on the threat-model page.

## The same question in another session (about 20:05Z)

Session 7e027337-ddf9-4ee4-950f-b0d29373962b (process 90915) asked the owner about the same
beacon in its own dialog. The owner answered "Turn off + CSP (Recommended)". Its question and
options are quoted verbatim in `.ai/repo/project/issues/I0495.yaml` (#174,
`no-injected-scripts`). Neither session knew of the other's question. Both pull requests filed
I0495.

## A third session's question (about 20:00Z), recorded only locally

Session 5abbd1ee (process 43525, worktree `fix/pages-base-is-https`) asked the owner about
Cloudflare on ifever.dev in its own dialog at about 20:00Z. It recorded the answer only in its
local decision ledger (`.ai/local/`, which is never committed), so the repository did not hold
it until this section. As recorded there, with the question abbreviated by that record: question
'Cloudflare na ifever.dev ... Co s tím?', answer "Teď nic"; not chosen: "Turn both off
(recommended)" and "only Always Use HTTPS". A later entry of the same ledger says the binding
answer below supersedes "Teď nic" for the beacon. For Always Use HTTPS, "Teď nic" is the latest
answer: the owner's earlier "I'll turn on Always Use HTTPS (Recommended)", quoted in I0473's
`why`, waits for the owner.

## Third question (asked 20:25:45Z, answered 20:27:43Z), binding

- Header: "Cloudflare"
- Question:
  "ifever.dev, beacon Cloudflare Web Analytics: kolem 20:05Z ti stejnou otázku položily dvě relace
  a odpověděl jsi každé jinak. Mně jsi odpověděl „Nechat analytiku“ (beacon zůstane, testy a
  stránka o soukromí ho popíšou, PR #173). Relaci 7e027337 (dnes 90915) jsi odpověděl „Turn off +
  CSP (Recommended)“: v Cloudflare vypneš automatic setup a každá stránka dostane CSP, která cizí
  skript nepustí (PR #174). Obojí platit nemůže, protože CSP by beacon v prohlížeči zablokovala.
  Která odpověď platí?"
- Options offered:
  - "Vypnout + CSP (Recommended)": "V Cloudflare vypneš Web Analytics (automatic setup) pro
    ifever.dev a sloučíme #174 (CSP na každé stránce). Svůj #173 zavřu a odpověď „Nechat analytiku“
    zapíšu jako nahrazenou. Web dál slibuje, že nic neodchází jinam. Cena: žádné statistiky od
    Cloudflare a jedno nastavení v Cloudflare, které uděláš ty."
  - "Nechat analytiku": "Beacon zůstane a sloučí se #173: testy povolí přesně beacon a jeho hlášení
    na /cdn-cgi/rum a stránka o soukromí to popíše. #174 se zavře. Cena: data návštěvníků mimo EU
    jdou do Cloudflare a stránky nemají CSP proti cizím skriptům."
  - "Obojí: CSP s výjimkou": "Sloučí se oba PR: CSP pustí jen static.cloudflareinsights.com a
    hlášení na vlastní /cdn-cgi/rum, testy a texty z #173 zůstanou. Analytika běží, jakýkoli jiný
    vložený skript CSP zablokuje. Cena: CSP má jednu výjimku, data návštěvníků mimo EU jdou do
    Cloudflare a #174 se musí upravit."
- Answer: "Vypnout + CSP (Recommended)"

## What follows from it

- The owner turns off Cloudflare Web Analytics (automatic setup) for ifever.dev. Only their
  account can.
- #174 (I0495, `no-injected-scripts`) puts a Content-Security-Policy on every page, so no proxy
  can make a reader's browser run a script or send a request to another origin. I0495 belongs
  to #174 alone.
- #173 was closed without merging. Its allowance for the beacon in the production checks, and
  its text about the host's analytics, are not wanted: the site keeps its promise that nothing
  leaves it.
- Always Use HTTPS stays off until the owner turns it on. Until then an old link ends on
  http://ifever.dev/, and I0497 holds that remainder of I0473.
- The production checks stay as strict as before. The trunk's `verify` job passes once the
  beacon is gone, which is #174's evidence.
- Three sessions asked the owner about one surface within half an hour, and two of the answers
  contradicted each other.
  Before asking about a shared production surface, read the other sessions' open pull requests
  and records, and ask the session that owns the surface.

## Measured afterwards (2026-12-19, 23:51Z to 23:53Z)

Production still served 469f21e6, and the beacon was gone. Who turned it off was not asked, and
the dashboard was not read.
- curl of /, /simulace/, /en/, /en/api/ and /otazky/ found no `cloudflareinsights` and no
  `beacon.min.js`.
- In a real browser, validate_plan on /en/api/ made 14 requests, all to ifever.dev.
- From a host in the EU, with no retries, golden-path.spec.mjs and own-keys.spec.mjs passed 9 of
  9 against production. These are the four tests the verify job of run 50524884802 failed on
  the beacon.
- I0093 was stamped done on this measurement.
- Every response still carries Cloudflare's `report-to` and `nel` headers (Network Error
  Logging, `success_fraction` 0.0). A browser that fails to load a page of the site reports the
  failure to b.nel.cloudflare.com. That is the host's reporting, not the site's code, and the
  owner's answer above did not cover it.
