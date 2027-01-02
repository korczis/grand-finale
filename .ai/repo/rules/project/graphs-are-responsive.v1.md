---
id: project.graphs-are-responsive
version: 1
kind: rule
title: Every node graph is the one graph component, fits its reader's width and zooms by hand
description: A node graph on the site is drawn only by the gfGraph component (Cytoscape.js laid out by ELK, js/gf-graph.js) from a grand-finale.graph/v1 projection that cargo xtask gen derives; it chooses its orientation by width, never makes the page scroll sideways, reads at full size on a desktop, keeps the page's own scrolling and zooms and pans by two fingers, Ctrl/Cmd + wheel, a mouse drag, buttons and keys, with a text version derived from the same projection.
statement: A change that shows a graph of nodes and edges mounts it through site/templates/gf/parts/composition.html (rule project.composition-is-one-component), which alone includes site/templates/gf/parts/graph.html, with a projection from cargo xtask gen, never as a hand-drawn or generated SVG of the topology, a second graph library or a typed list of positions; tests/e2e/graph.spec.mjs keeps every graph page at no sideways scroll, no overlapping nodes, at least 0.85 scale from 768 px and 0.65 at 390 px (a player may go down to 0.72 on a wide but low screen, to show the whole drawing), tests/e2e/how.spec.mjs keeps a player's whole drawing on one screen with its controls beside it, and every gesture working, and the coverage gate keeps gf-graph.js at 100 % of its lines.
status: active
class: blocking
depends_on: [project.visual-stack@1, project.bilingual-parity@1]
tags: [site, visualisation, responsive, accessibility]

x-majordomus:
  reviewed_because: the decision is the repository's own gate (tests/e2e/graph.spec.mjs and the gf-graph.js coverage gate in tests/e2e/coverage.mjs), run by the Pages workflow before deploy; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner on 2026-12-18, verbatim: "paneboze ty grafy nejsou responsive, jsou odporny, maji
horizontalni scrollbars, co to je za failure? v roce 2026? s modernimi knihovnami? krizici se
linky? ... spravne voli layout, umozni prstickove + mys zoomovani, scrollovani, translatovani ...
genericky vyresene, zdokumentovane, prevented". Measured that day: the plan graph on
/jak-to-funguje/ was a fixed-width SVG in a horizontally scrolling box, its edges crossed, and
on other pages the same SVG shrank to unreadable labels.

# Required behaviour

1. **One component.** gfGraph in `site/static/js/gf-graph.js`, mounted by
   `site/templates/gf/parts/graph.html` as the drawing view of `gf/parts/composition.html`. Its data is a `grand-finale.graph/v1` projection derived
   by `cargo xtask gen` (`xtask/src/graph.rs`); no visual field reaches authorization.
2. **Layout.** ELK Layered in a web worker: crossing minimisation, orthogonal edges, one typed
   output port per outcome with its label at the port. Left to right when that reads at 0.85
   scale or more, else top to bottom; the canvas takes the drawing's height, so the page scrolls
   down, never sideways. A stale layout result is dropped.
3. **Gestures, map convention.** The page keeps one-finger and plain-wheel scrolling (a hint
   says how to zoom); two fingers, Ctrl/Cmd + wheel, a trackpad pinch, a mouse drag, the +, −,
   fit and full-screen buttons and the keys + − 0 and arrows zoom and pan; full screen frees
   every gesture and closes on Escape. With the drawing in focus N and P choose the next and
   previous step and Enter moves to its description; a screen reader is told these keys. A key
   with Ctrl, Cmd or Alt stays the browser's.
4. **Meaning without colour.** Node kind is named in text, a simulated effect is dashed and
   says so, `unknown` fallbacks are dashed edges; an engine trace marks its path in a stronger
   line and dims the rest.
5. **A text version** of every node and edge, rendered at build time from the same projection,
   works without JavaScript and by keyboard, and selects its node in the drawing: the
   composition's tree and table (rule project.composition-is-one-component), never a third copy.
6. **A player shows everything at once.** From 1024 px the canvas holds the whole drawing: it
   shrinks to the height of the screen as far as its words stay readable (0.72) and is never cut.
   What the reader operates (the choice of situation, the steps, the explanation) stands beside
   it, never below it, and a thing is chosen in one place, never in a second menu. A phone shows
   about half a screen of the drawing that follows the step, with the controls at its bottom.
   The toolbar over a wide player's corner covers no node: a drawing that would reach under it is
   fitted beside it (`tests/e2e/runs.spec.mjs`, every page with a player).
7. **Outcomes in words.** An outcome is drawn, listed and inspected in the language of the page
   (`outcome_<id>` in `registry/site.toml`, carried by the projection); a route the principal
   named keeps its name. A finished plan draws only the outcomes that lead somewhere.
8. **Load on use.** Cytoscape.js and ELK are self-hosted and load when the figure nears the
   viewport; a failure is said, the layout worker's too, the text version stays and the reader
   can ask for the drawing again.
