---
id: project.tables-are-one-component
version: 1
kind: rule
title: Every grid of facts is the one table component, built from a model and worked by its reader
description: A grid of facts on the site (rows of things, columns of what is known about them) is a model that xtask/src/table.rs builds from the registry and the recorded runs, drawn only by site/templates/gf/parts/table.html (Flowbite Pro advanced table, Flowbite 4 tokens) and worked by the gfTable component (js/gf-table.js); its HTML carries every fact without a script, and with one the reader searches, filters and sorts it in place, with the state in the address.
statement: A change that shows rows and columns of facts builds a table model in xtask/src/table.rs and includes site/templates/gf/parts/table.html with it; a hand-written <table> anywhere else is refused unless registry/containers.toml names it with its reason, what the reader can do with a table (search, filters, sortable columns) is derived from its data and never chosen per page, and tests/e2e/tables.spec.mjs with the coverage gate (gf-table.js at 100 % of its lines) keeps the no-script content, the search, the filters, the sorting with aria-sort, the address, the phone layout, the dark theme and the keyboard.
status: active
class: blocking
depends_on: [project.visual-stack@1, project.one-container@1, project.typography-is-derived@1]
tags: [ui, site, tables, accessibility, doctrine]

x-majordomus:
  reviewed_because: scripts/containers.mjs refuses a hand-written table (pre-commit, the site build, CI) and tests/e2e/tables.spec.mjs with the gf-table.js coverage gate runs before deploy; a reviewer judges whether a named exception's reason holds
---

# Rationale

The owner on 2026-12-19, verbatim, about https://korczis.github.io/grand-finale/funkce/: "tohle
vypada hrozne - ... vzdyt flowbite pro ma advanced tables, proc je nepouzivame, komponentiovane ?"
(this looks awful; Flowbite Pro has advanced tables, why do we not use them, as a component?).
Measured that day: the matrix "Kde najdeš kterou funkci" (10 features x 7 places) was a grid of
pill tiles 1,379 px high at 1440 px and 2,885 px at 390 px, and the site had five hand-made tables
with five sets of classes, none of which could be sorted or searched.

# Required behaviour

1. **One model.** `xtask/src/table.rs` builds a table from data: an id unique on its page, a
   caption, columns (key, label, kind: text, number, link, badge or code) and rows of cells in
   column order. The first column names its row.
2. **Derived abilities.** A table of 8 rows or more offers its search, its filters and its count;
   a column whose values all agree is not sortable; a text or badge column of 2 to 6 values that
   repeat gets a filter. No page switches these by hand.
3. **One drawing.** `site/templates/gf/parts/table.html`, adapted from Flowbite Pro's advanced
   tables with Flowbite 4 tokens: a real `<table>` with a `<caption>`, `<th scope="col">`,
   `<th scope="row">` and `aria-sort` on the sortable columns. Numbers are right-aligned in
   tabular figures and a zero is a muted dash that leads nowhere. Every link and control is at
   least 44 px tall and shows its keyboard focus. The first column stays in view while the table
   scrolls in its own box on a phone; the page never scrolls sideways. Nothing moves by itself.
4. **One behaviour.** `gfTable` (`site/static/js/gf-table.js`) searches every word of a row with
   or without accents, filters, sorts up then down, counts the rows shown and keeps all of it in
   the address under the table's id (`?<id>-q=`, `?<id>-sort=`, `?<id>-<column>=`), so two tables
   on one page never share a word. The page loads it only when it draws a table.
5. **Nothing is cut.** A heading and a word wrap before the table grows wider than its page; only a
   table with more columns than fit scrolls in its box, and then a line above it says so. At
   1280 px no table of the site does (I0431).
6. **An exception is named** in `registry/containers.toml` (`what = "table"`) with its reason: a
   table that is a live timeline of a run, or one drawn from the reader's own choice.

# How it is checked

- `node scripts/containers.mjs` (pre-commit, the site build, CI) refuses a `<table>` in any
  template but `parts/table.html` unless it is named; `scripts/containers.test.mjs` proves it.
- `cargo test -p xtask` proves the derived abilities, the zero, the sort keys and the matrix.
- `tests/e2e/tables.spec.mjs` runs the built site in a browser: the content without a script,
  every table of every page at 1280 px, the search, the filters, the sorting with `aria-sort`, the address of two tables on one page,
  no sideways scroll at 320 and 390 px with the first column held, 44 px targets, the dark theme
  and the keyboard; `tests/e2e/coverage.mjs` keeps `gf-table.js` at 100 % of its lines.
