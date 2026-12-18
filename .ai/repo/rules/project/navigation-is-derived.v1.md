---
id: project.navigation-is-derived
version: 1
kind: rule
title: The navigation is derived, and every feature, rule, connector and guide page draws its own diagram
description: The sidebar, the catalogue trees, the search index and the links from a feature or a connector to a simulation step come from registry/navigation.toml over the entities' own registries; a feature or rule page shows its own diagram from registry/diagrams.toml, a connector page one derived from its inputs and outputs, a guide page the moment of the run it explains.
statement: A change that adds, renames or removes a feature, a connector, a rule or a scenario edits the registries only, never a template's link list; cargo xtask gen refuses an unknown, doubled or forgotten id, a missing translation, a moment the scenario's run never records, an entity without a diagram and two diagrams that draw the same thing, and a link to a step always says whether that run uses the item, only shows its rule, or stands in for something not built.
status: active
class: blocking
depends_on: [project.content-is-a-typed-graph@1, project.graphs-are-responsive@1, project.honest-status@2, project.pages-are-linked-both-ways@1]
tags: [site, navigation, search, accessibility]

x-majordomus:
  reviewed_because: the decision is the repository's own gates (nav::problems in cargo xtask gen, the nav tests of cargo test -p xtask, tests/e2e/nav.spec.mjs), run by the Pages workflow before deploy; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner on 2026-12-18 asked for a sidebar and a catalogue built around what a visitor wants to
do, and said: "ja mam pocit, ze vsude se opakuje jeden flowchart a pritom by mel byt at least one
page specific". Measured that day: one plan graph stood on 22 pages, and 11 rule pages had none.

# Required behaviour

1. **One source.** `registry/navigation.toml` holds areas, names, task groups, search words and
   the moment of each scenario, each by stable id. Titles, routes, statuses and step numbers come
   from the registries and the engine's trace. `xtask/src/nav.rs` writes `site/static/gen/nav/`.
2. **Honest links.** `direct` needs every engine element the connector names in `simulated_by` to
   be at work in that run, a channel named by the step itself; `explains` is a run that shows the
   same rule; `intended` is an item not built. The page says which.
   Where the engine runs one shared element for many connectors, `[[stands_for]]` names the
   document that run must hand over.
3. **A diagram per page.** `registry/diagrams.toml` draws each feature and rule; a rule's diagram
   shows every engine rule filed under it. A connector's diagram is derived from its registry
   entry, a guide page's from the engine's trace: the decisions before, the moment, what follows.
4. **Works by keyboard and without JavaScript.** Branches are native disclosures beside links; the
   catalogue tree has the keys of the APG tree; both are plain links without scripts. A control
   that needs a script is marked `data-js` and is not shown without one.
5. **Nothing personal.** Only opened branches, the menu's scroll and the address of the scenario a
   reader came from are kept, in the browser. A query is never sent or stored.

# How to add a connector

Add its entry to `registry/connectors/<family>-<group>.toml` and its id to one `[[task]]` of
`registry/navigation.toml`, then run `cargo xtask gen`.
