---
schema: knowledge/v1
id: cloudflare-analytics-decision-2026-12-19
kind: knowledge
class: fact
title: "Owner answer of 2026-12-19: ifever.dev keeps Cloudflare Web Analytics, and the site says so"
description: "The owner's answer, verbatim, after the production check of fae0009a found Cloudflare's analytics beacon on ifever.dev for visitors outside the EU: keep the analytics, change the tests and texts that promised nothing leaves the site, and state it on the privacy page (I0495)."
status: verified
epistemics: decided
date: 2026-12-19
tags: [decision, owner, privacy, hosting, production]
route: project
provenance:
  origin: authored
---

# Owner answer of 2026-12-19: Cloudflare Web Analytics on ifever.dev

Asked through the question dialog in session 93e53061-3596-4464-986d-2a5835852dce (process
90751, transcript 1525d18f-515a-45f3-ac12-a4c67895e127) at about 19:44Z, answered at about
20:07Z. Question, options and answer are quoted verbatim; the time is UTC.

## What was found

- The Pages run 50504318065 deployed fae0009a (#168), and its production check (job `verify`,
  19:16Z to 19:38Z) failed in four tests: `golden-path.spec.mjs` and `own-keys.spec.mjs`, each in
  both languages, all three tries. On the GitHub runner every page loaded
  `https://static.cloudflareinsights.com/beacon.min.js/vce701823e78c4301a35b7e07294d87301792088814092`,
  and the own-keys page also sent `POST https://ifever.dev/cdn-cgi/rum?`. The tests refused both:
  "nothing is sent to another origin", "nothing is sent anywhere".
- From the author's machine in the EU (Cloudflare colo VIE) at 19:41Z to 19:44Z, no page carried
  the beacon. A real browser sent nothing beyond the site on six pages, those two tests' pages
  among them, and 0 of 20 fresh HTML responses of the own-keys page named it.
- That matches Cloudflare's default for free domains since 2025-10-15: Web Analytics on, with the
  choice to exclude visitors in the EU ("The RUM Diaries: enabling Web Analytics by default",
  blog.cloudflare.com). Only the owner's Cloudflare account can change it.
- A fifth test, `guide.spec.mjs` on `akce/atestovat-nezastizeni/`, saw one 503 from the host and
  passed on its retry (flaky, not this cause).

## The question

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

## What follows from it

- The beacon stays. On production, the two tests allow exactly Cloudflare's beacon script and its
  report to the site's own `/cdn-cgi/rum` (`hostAnalytics` in `tests/e2e/fixtures.mjs`), and still
  refuse every other request that leaves the site. A report that names a digest or a key the
  reader made fails them (`reportsNaming`). A local build has no Cloudflare, so there nothing is
  allowed.
- `tests/e2e/host-analytics.spec.mjs` pins what is allowed: look-alike hosts, other paths, other
  methods and other origins are refused.
- The threat-model page (Model hrozeb a soukromí / Threat model and privacy) and the wiki's
  privacy section say what the host's analytics report and that the editor's plans, keys and
  evidence do not leave the browser.
- The cost the answer accepted: data of visitors outside the EU go to Cloudflare, and the
  protective tests are weaker by exactly these two requests.
