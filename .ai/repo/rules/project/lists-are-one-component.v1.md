---
id: project.lists-are-one-component
version: 1
kind: rule
title: "Every index of things is the one list: dense, generic, interactive, in the address"
description: "A list of pages of the site (a section, a catalogue kind, a facet value, the scenarios to simulate, a topic's pages, the lessons) is drawn by gf/parts/collection.html with gfList of js/gf-views.js and the one table, or its items by gf/parts/list_item.html: dense cards or a table of the same items, found by words, sorted, with the choice kept in the address, complete without JavaScript, and measured dense at 1280 px and narrow enough at 390 px."
statement: "The site is published only when scripts/lists.mjs finds no grid list in site/templates whose loop links each item to a page of the site outside gf/parts/collection.html and gf/parts/list_item.html, beyond the counts registry/lists.toml names with their reasons, and finds no count there larger than its template still holds; and when tests/e2e/lists.spec.mjs passes on every built page that holds a list: its count shown equals its cards, every item is in the cards and the table once, the cards show what the table finds and sorts, at 1280×800 the first screen of the list holds at least six cards (or all of them, where the list has no groups) and no card is taller than its bound, the page never scrolls sideways at 390 px, the words, the sort and the view are kept in the address and read back, an unknown value leaves the address, the arrows, Home and End move between the views, and without JavaScript every card stands in its group; and js/gf-views.js is in the coverage gate with every line run."
status: active
class: blocking
depends_on: [project.one-container@1, project.every-heading-and-card-leads-to-its-page@2, project.tables-are-one-component@1]
tags: [product, quality, ux, dry]

x-majordomus:
  reviewed_because: "enforced by scripts/lists.mjs in scripts/site-build.mjs (CI builds the site with it before the deploy) with its self-test scripts/lists.test.mjs in pages.yml, by tests/e2e/lists.spec.mjs in the e2e suite CI runs before the deploy, and by gfList of js/gf-views.js in the coverage gate of tests/e2e/coverage.mjs"
---

# Rationale

The owner wrote on 2026-12-19, about https://korczis.github.io/grand-finale/konektory/predani/ "a
vsude": "proc je kurva vsechno tak roztahany ... jaktoze to neni pres template, pres component,
dense, interactive, connected, derived, infered, generic, data driven". Measured on production at
974ff4f6: the connector family page was 13,214 px tall at 1280 px with three cards of 241 px to a
row, and each list page drew its cards with its own markup (`parts/cards.html`, the topic's own
grid with its own filter, the lessons' own grid, the explorer's own cards), so a change to how an
item looks had to be made in each.

One component draws an item one way everywhere, so a list is dense once and stays dense, and a
reader who learned one list knows them all: the same search, the same sort, the same two views,
the same address. The items come from the generated front matter, so nothing about a list is typed
per page; the sorts a list offers follow from its items (a status sort where the items have a
status, a group sort where they are grouped). A group's heading says how many of its cards are shown, also
after a search or a filter.

The gate reads the templates, so a new list typed by hand fails the build, not a reader. The lists
not moved yet are named with their reason in registry/lists.toml, and that file only shrinks.

The card bounds in tests/e2e/lists.spec.mjs are the one typed policy value, measured with their
source beside them.

# Source

The owner's message of 2026-12-19, relayed by session 90751, and its measurement of
konektory/predani/ at 1280 px the same night.
