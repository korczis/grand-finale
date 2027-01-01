---
id: project.composition-is-one-component
version: 1
kind: rule
title: What a thing consists of and how its parts connect is one compact component with switchable views
description: Every page that shows parts and their connections shows them through site/templates/gf/parts/composition.html, which offers the drawing, a tree and a table of one grand-finale.graph/v1 projection, says a status shared by its parts once, keeps the chosen view in the URL per figure and opens in the view the projection's figure names; the projection and its figure come from the Topology trait of xtask/src/topology.rs, which every page model with parts implements.
statement: A change that shows parts or connections includes gf/parts/composition.html with a projection that cargo xtask gen writes through topology::Topology, never a drawing included by hand, a projection read by load_data, or a list of parts or connections typed in a template; scripts/composition.mjs refuses those in every template before the site is built, the unit tests of xtask/src/topology.rs refuse a projection named or written past the trait, and tests/e2e/composition.spec.mjs proves every view of every page kind at 390 and 1280 px in light and dark.
status: active
class: blocking
depends_on: [project.graphs-are-responsive@1, project.bilingual-parity@1, project.tables-are-one-component@1]
tags: [site, visualisation, data-driven, doctrine]

x-majordomus:
  reviewed_because: the decision is the repository's own gates (scripts/composition.mjs in the site build, the pre-commit hook and the Pages workflow; the xtask unit tests; tests/e2e/composition.spec.mjs and the gf-views.js coverage gate), run before deploy; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner on 2026-12-19, verbatim, about
https://korczis.github.io/grand-finale/architektura/model-planu/ and its sections "Z čeho se
skládá" and "Jak se části propojují":

1. "nemuze byt tohle obecne komponenta a kompaktnejsi"
2. "obecne z ceho se sklada a jak sse casti propojuji na vsech pages zabiraji strasne mloc mista =
   mela by to byt data driven paramterizovana kompoenntqa s moznosti prepinani views - tree,
   chart, table, etc . you name it, DRY !"

And the same day: "zaved vic traits/protocols, at to ma kulturu a lepe se to enforucje", "kazda
page / module musi mit trait".

Measured on the build of 53b23d8c that day: on that page the two sections took 1852 of 8606 px
at 390 px and 1271 of 5347 px at 1280 px, each of the seven parts repeated the same status, and
the drawing's own text version was a third copy of the same parts and connections.

# Required behaviour

1. **One component.** `site/templates/gf/parts/composition.html` (Alpine `gfParts` in
   `site/static/js/gf-views.js`) is the only template that includes `gf/parts/graph.html`, reads a
   projection or lists its parts and connections. A page sets `g_src`, `g_label`, a figure id
   `c_id` and the URL key `c_key`; nothing else is typed per page.
2. **Views of one projection.** The drawing (`graph`), every part with its connections nested
   under it (`tree`, each part folds away) and one row a part with its source and its
   connections inline (`table`, the one table of the site, from `figure.table`, rule
   project.tables-are-one-component). Choosing a part in the tree or the table shows it in the drawing.
   The editor's figure offers the drawing and the tree, which follow every edit.
3. **Derived, not typed.** `cargo xtask gen` writes every projection under
   `site/static/gen/graph/` through `topology::write`, which adds the `figure` the component reads:
   the views, the one a reader sees first, the figure's use, the counts, the status most parts
   have and the words of each status, and the one file all parts come from when they do. A page
   model with parts implements `topology::Topology` (`Arch`, `Sim`, `nav::Diagram`,
   `runs::Flowchart`); naming `gen/graph/` or calling `graph::project` anywhere else in xtask is
   refused by its unit tests.
4. **The drawing first, the lists a choice away, chosen by data.** A figure whose parts connect
   opens on the drawing (Cytoscape.js laid out by ELK, drawn everywhere by the owner's order of
   2026-12-18): it says how the parts connect in the least height (the plan model at 1280 px: the
   drawing 393 px, its table 564 px, the old drawing with its list 1664 px). The tree and the
   table are one choice away, and a player's figure marks the current step in all three. A
   figure whose parts have no connection at all opens on the table, since a drawing of parts with
   nothing between them says nothing a list would not.
5. **A status once.** A status every part shares is said once, above the views; otherwise the
   status most parts have is said there and a part says its own only where it differs.
6. **Kept in the address.** The view is kept in the URL under the figure's own key (`?part=`,
   `?diagram=`, `?chart=` ...), so two figures on one page never fight; the figures of one player
   share theirs. A link to a part opens the view that holds it.
7. **Readable by everyone.** Tabs with arrows, Home and End from md up and a select on a phone,
   44 px targets, 16 px text at 390 px, no sideways scroll; without JavaScript the tree and the
   table follow each other on the page.

# Enforcement

- `scripts/composition.mjs` with `scripts/composition.test.mjs`: in the site build
  (`scripts/site-build.mjs`), the pre-commit hook and the Pages workflow.
- `xtask/src/topology.rs` unit tests: `no_projection_is_named_past_the_trait`, proven against the
  lines it must refuse by `the_check_refuses_a_projection_written_by_hand`, and the figure's
  derivation.
- `tests/e2e/composition.spec.mjs`: every page kind with the component, each view at 390 and
  1280 px in light and dark; the view switch and its URL; every node and edge of the projection
  exactly once in the tree and in the table; no sideways scroll; the architecture page shorter
  than its two old sections.
- `tests/e2e/coverage.mjs` keeps `gf-views.js` and `gf-graph.js` at 100 % of their lines.
