---
id: project.every-heading-and-card-leads-to-its-page
version: 2
kind: rule
title: "Every heading and card of the home, simulation and connector hub pages leads to its page"
description: "Inside <main> every h2 and h3 of the home page, the simulation pages and the connector family hubs is a link: to the page that tells more, or to its own anchor when the test's reasoned list says no such page exists. On the home page every card is a link too, a promise names the one rule or feature that explains it, and a timeline step leads to the rule that decides it or to its own step of the simulation."
statement: "A page of these families is published only when every h2 and h3 inside <main> is a link or holds one as its only element, and the target exists in the build. A heading links to its own anchor only when the browser test lists it with a reason, and a listed heading that gains a page leaves the list. The home page keeps the rest of version 1: cards, promises, timeline steps and the data-link-index exemption."
status: active
class: blocking
depends_on: [project.pages-are-linked-both-ways@1]
tags: [product, atlas, quality, seo]

x-majordomus:
  reviewed_because: "enforced by tests/e2e/headings.spec.mjs (simulation pages and connector hubs, read from the sitemap) and tests/e2e/home-navigable.spec.mjs (home page) in the e2e suite CI runs before the deploy, and by promise_problems in xtask/src/site.rs; on the templates of version 1 the new test refused 38 of the 40 pages it walks"
---

# Rationale

Version 1 judged the home page only. Measured on production at 26a9529 on 2026-12-18, no heading of
the simulation pages was a link: 3 of 3 shown on /simulace/ and 12 of 12 on /simulace/vypadek-kontaktu/.
Nothing refused it, because the rule and its test did not cover those pages.

The reasons of version 1 hold for these pages too: a heading that names a section is the natural
link to it, for a reader and for a crawler. A heading whose section exists nowhere else leads to its
own anchor, so it can be shared, and the test names it with the reason.

# Source

The owner's /loop message of 2026-12-18 in session 0bc437c9-5443-4fc7-ac03-ca36a4d63752 (issue I0217).
