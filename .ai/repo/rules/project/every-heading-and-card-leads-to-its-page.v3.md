---
id: project.every-heading-and-card-leads-to-its-page
version: 3
kind: rule
title: "Every heading of every page leads to its page"
description: "Inside <main> every h2 and h3 of every page the sitemap lists is a link: to the page that tells more, or to its own anchor when no page of that language carries its name. On the home page every card is a link too, a promise names the one rule or feature that explains it, and a timeline step leads to the rule that decides it or to its own step of the simulation."
statement: "The site is published only when every h2 and h3 inside <main> of every page in the sitemap is a link or holds one as its only content, the page and the anchor it leads to exist in the build, and no heading links to its own page while another page of that language has the same name. On the simulation pages and the connector family hubs a heading links to its own anchor only when the browser test lists it with a reason. The home page keeps the rest of version 1: cards, promises, timeline steps and the data-link-index exemption."
status: active
class: blocking
depends_on: [project.pages-are-linked-both-ways@1]
tags: [product, atlas, quality, seo]

x-majordomus:
  reviewed_because: "enforced by scripts/headings.mjs in the one site build (scripts/site-build.mjs), which the deploy needs, with its own tests in scripts/headings.test.mjs, and in a real browser by tests/e2e/headings.spec.mjs and tests/e2e/home-navigable.spec.mjs; on the build of a4a2b7f9 the gate refused 8782 of 9672 headings on 522 pages"
---

# Rationale

Version 1 judged the home page and version 2 added the simulation pages and the connector hubs. The
rest stayed as it was: 8746 of 9672 headings on 522 pages led nowhere (the build of a4a2b7f9,
2026-12-18). A rule that names page families protects only the families somebody thought of, so this
version takes its pages from the sitemap.

A heading that names a section is the natural link to it, for a reader and for a crawler. Where the
section has a page, the heading leads there: the gate compares the heading with the names of all
pages and refuses a link to itself when one fits. Nobody has to keep that list. Where no page tells
more, the heading leads to its own anchor, so the section can be shared.

The gate reads the built pages without a browser, so it covers all of them in about a second. What a
script fills in later (a `<template>`) is not on the page yet and is left to the browser tests.

# Source

The owner's /loop message of 2026-12-18 in session 0bc437c9-5443-4fc7-ac03-ca36a4d63752 (issues I0217
and I0229).
