---
id: project.every-heading-and-card-leads-to-its-page
version: 1
kind: rule
title: "Every heading and card of the home page leads to its page"
description: "Inside <main> of the home page every h2, h3 and card is a link or holds one, a promise names the one rule or feature that explains it, and a timeline step leads to the rule that decides it or to its own step of the simulation."
statement: "The home page is published only when every h2, h3, li and article inside <main> is a link or contains one, except the heading of a section marked data-link-index whose cards are all links; every link of <main> resolves to a page of the build or an https address; every promise of registry/site.toml names exactly one rule or feature that exists and is translated in every language; and every timeline step leads to the rule page the registry maps its engine rule to or, when none does, to the anchor of the same step in the simulation it is taken from."
status: active
class: blocking
depends_on: [project.pages-are-linked-both-ways@1]
tags: [product, atlas, quality, seo]

x-majordomus:
  reviewed_because: "enforced by promise_problems in xtask/src/site.rs (cargo xtask gen and gen --check refuse a promise without its page, with unit tests) and by tests/e2e/home-navigable.spec.mjs in the e2e suite CI runs before the deploy; proven against production at 24fcad8, where it lists the 14 headings and 10 cards that led nowhere"
---

# Rationale

The owner wrote on 2026-12-18 that on the home page "zde tez nejsou vsechny cards, links, titles
navigable seo friendly linsks". Measured on production at 24fcad8: 14 headings and 10 cards of
`/` led nowhere. The six timeline steps and the four promises were plain boxes, and the section
headings named a section without leading to it.

A heading that names a section is the natural link to it, for a reader and for a crawler. A
promise is a claim, and a claim leads to the rule or feature that backs it, so a reader who doubts
it can check. A timeline step is a moment the engine decides; it leads to the rule that decides
it, or to that same moment in the simulation when no rule of the registry names it.

The targets are derived, never typed into the template: a promise names its rule or feature in
`registry/site.toml`, a step's rule comes from the engine rule through `engine_rules` in
`registry/rules.toml`, and a section heading uses the route of its section.

# Source

The owner's /loop message of 2026-12-18 in session 0bc437c9-5443-4fc7-ac03-ca36a4d63752
(issue I0189).
