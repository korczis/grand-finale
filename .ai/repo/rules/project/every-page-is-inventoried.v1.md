---
id: project.every-page-is-inventoried
version: 1
kind: rule
title: "Every published entity is inventoried, reachable and on a working journey"
description: "The build derives one inventory record per entity from the built pages and the generated front matter, classifies what each page lacks, and refuses a broken relation, a page the home page does not reach and an audience journey that stops."
statement: "A site is published only when scripts/page-inventory.mjs has read every sitemap page of that build and found no link, fragment, typed relation or social card that leads nowhere, no page unreachable from the home page, and, for every audience in both languages, an unbroken path from the home page through the audience, its use case, a rule and the step where that rule decided, to the simulation and the editor; every other finding is listed by class in target/page-inventory.md and is never read as a judgement that a text is true or good."
status: active
class: blocking
depends_on: [project.pages-are-linked-both-ways@1]
tags: [product, atlas, quality]

x-majordomus:
  reviewed_because: "enforced by scripts/page-inventory.mjs, the last step of scripts/site-build.mjs that CI runs before the deploy, with its self-test scripts/page-inventory.test.mjs in the Pages workflow"
---

# Rationale

The product atlas mission (issue I0170, milestone M016) asks for a machine-readable inventory of
every page with classified findings, an orphan detector, a broken-relation detector and a journey
validator. A typed list of pages goes stale with the first new entity; this one is derived from the
build on every run, so a registered entity appears in it without anyone adding it.

A finding is structural. `sufficient` says that no structural defect was found, so a reviewer still
reads the page. A component on a page is counted, not driven: whether a graph and a timeline stay in
step is proven by a browser test, never by this inventory.

Measured on the build of f897427 (#52 merged with trunk 5de8a0f): 134 entities on 268 pages, 78
without a finding, 12 of 12 audience journeys complete, nothing refused.

# Source

The owner's mission of 2026-12-18, sections 2 and 8, received in session
fcce68d1-5f67-4a63-ad7d-3f73ae8c876d.
