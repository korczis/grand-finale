---
id: project.visual-stack
version: 1
kind: rule
title: Every surface uses the owner's stack, self-hosted, loaded on use, through one component layer
description: Flowbite Pro markup on Flowbite 4 tokens, Alpine.js for page state, ECharts by default for charts, trees and graphs, D3 for bespoke layouts and force physics, Cytoscape.js for network analysis, p5.js for generative and simulated scenes, three.js for 3D; every visual is a simulator the reader drives, maximizable, with its state in the URL.
statement: A surface of this repository (the site, the browser editor, a README figure) is built from this stack and nothing else, each library self-hosted from node_modules and loaded only when its visual is used, mounted through the one component layer of its surface, never from a CDN; a static visual declares its reason.
status: active
class: blocking
depends_on: []
tags: [ui, viz, site, doctrine]

x-majordomus:
  reviewed_because: a reviewer judges library choice and simulator quality; the mechanical parts are gated by the site-kit link gate (no foreign origin in the build) and fleet.ui-uses-flowbite-pro, and a check-viz gate (one layer, lazy loading, maximize, URL state) is owed
---

# Rationale

The owner's order of 2026-12-17, verbatim: "nezapomen na muj klasickej stack - top notch -
flowbite pro llm, alpine.js, p5.js, echarts.js, cytoscape.js, three.js, d3.js, ... zdokumentuj si
to, toto je kombinace artu, techniky, vedy, umeni, discipliny, ai, computer science, to musi byt
enforced a vzdy kept in mind" (my classic stack, top notch; document it; this is a combination of
art, engineering, science, craft, discipline, AI and computer science; it must be enforced and
always kept in mind). Grand Finale explains a protocol whose safety depends on timing, quorum and
signatures; a reader understands it by driving it, not by reading a picture of it.

# The stack

| Library | Use it for | Never for |
|---|---|---|
| Flowbite Pro (Flowbite 4 tokens, Tailwind 4) | All markup: shell, navbar, cards, tables, forms, modals. Markup adapted, no Pro source file in this public tree. | Hand-rolled components the Pro set has. |
| Alpine.js | Page state: toggles, search, filters, URL state, mounting visuals. | Driving the same element as a Flowbite `data-*` toggle. |
| typography.js | Every text size and the vertical rhythm, derived into `site/styles/typography.gen.css` (rule `project.typography-is-derived`). | A size typed in a template or a stylesheet. |
| ECharts | Charts, trees, treemaps, sankeys, timelines, graphs up to a few thousand nodes. The default. | Bespoke geometry. |
| D3 | Bespoke layouts, force physics, scales and geometry ECharts lacks. | A chart ECharts already draws. |
| Cytoscape.js | Network analysis: plan DAGs and trust graphs with layout algorithms, selection and graph queries. | Plain charts. |
| p5.js | Generative and simulated scenes: a cycle's timeline played as a simulation, evidence arriving over time. | Static diagrams. |
| three.js | 3D, through one shared renderer per page. | 2D. |
| ELK.js (`elkjs`, through `cytoscape-elk`) | The layered layout of Cytoscape.js node graphs: the plan editor, the simulation player on the plan graph and the architecture scenes (ADR 0012, owner order 2026-12-18). | A layout that is not a Cytoscape graph's. |

# Required behaviour

1. **Self-hosted, loaded on use.** Each library is copied from `node_modules` by the build and
   fetched when its visual first scrolls into view or is opened; the first load carries only CSS,
   Alpine, Flowbite and the page's own script. Nothing loads from another origin.
2. **One component layer per surface.** On the site, every visual registers in
   `site/static/js/site.js` (an Alpine component), and only that layer calls a library's init.
3. **Simulators over pictures.** A visual exposes its parameters (layout, time, filters, a
   scenario), keeps them in the URL, can be maximized (full viewport, Escape to leave) and
   follows the theme; a static visual states why.
4. **Accessible.** A reserved box with an `aria-label`, a no-JavaScript fallback that carries the
   same facts (the folder cards beside the repository map), reduced motion honoured.
5. **Derived.** A visual draws the repository's data (the README index, the fixtures, the engine's
   trace), never numbers typed into a template.
