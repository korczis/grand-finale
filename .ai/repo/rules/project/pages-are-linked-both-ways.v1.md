---
id: project.pages-are-linked-both-ways
version: 1
kind: rule
title: "Every page is reached from at least two pages and leads to at least three"
description: "The built site's link graph, counted inside <main> only, gives every sitemap page a floor of inbound and outbound links; the floors and the reasoned exceptions live in site/link-graph.json, and an exception that passes is refused."
statement: "A page is published only when at least min_in other pages link to it and it links to at least min_out pages, both counted inside <main> (never the navigation, sidebar or footer), with min_in and min_out read from site/link-graph.json; a page below the floor is listed there with its reason, and the gate refuses a listed page that passes, a listed page that does not exist and a listing without a reason."
status: active
class: blocking
depends_on: [project.audience-pages-meet-the-bar@1]
tags: [product, atlas, quality]

x-majordomus:
  reviewed_because: "enforced by scripts/link-graph.mjs, a step of scripts/site-build.mjs that CI runs before the deploy, with its self-test scripts/link-graph.test.mjs in the Pages workflow"
---

# Rationale

The owner asked on 2026-12-18 that the bar of the audience pages be improved globally and
enforced through `.ai`. Links are the part of that bar every page shares. A navigation bar links
everything and so proves nothing; a page whose content links nowhere is a dead end, and a page
nothing links to is found only by menu. Measured on the build of 8796ed3: 16 of 268 pages failed,
the architecture pages reached from one page and leading only to GitHub, the FAQ leading nowhere.

The fixes are derived, not typed. An architecture page links the rules whose source file or ADR
it shares and the features built on them, plus the other technical questions. A FAQ entry names
the rules and features that answer it, and their pages link the question back.

The rule is the template of the fleet rule `fleet.entity-pages-are-linked-both-ways`, which the
hub session proposed the same day for the owner-level fleet pack.

# Source

The owner's message of 2026-12-18 in session 0c79eb9d-1937-449e-be67-a377694e6c2f, quoted in
`project.audience-pages-meet-the-bar`.
