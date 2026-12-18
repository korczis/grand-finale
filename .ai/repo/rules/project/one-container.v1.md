---
id: project.one-container
version: 1
kind: rule
title: Every page has one container, and width belongs to the layout
description: .gf-container in site/styles/app.css is the one container of the site, used by the shell's main, the landing's bands and the footer and never nested; a block fills the column its grid gives it, and no template or stylesheet types a width on an element outside the named exceptions of registry/containers.toml.
statement: A change that lays out a page puts its content into the one .gf-container, lets columns decide how wide a block is and takes its boxes, titles and section distances from the shared parts of site/styles/app.css; a max-width, an arbitrary width, a second container or a container inside a container is refused unless registry/containers.toml names the element with its reason (a dialog, a floating menu, the printable sheet, text over the landing's photograph).
status: active
class: blocking
depends_on: [project.visual-stack@1]
tags: [ui, site, layout, doctrine]

x-majordomus:
  reviewed_because: scripts/containers.mjs refuses a typed width and tests/e2e/layout.spec.mjs measures the built pages, both before deploy; a reviewer judges whether a new exception's reason holds
---

# Rationale

The owner on 2026-12-18, verbatim, with two screenshots of /pro-koho/novinari/: "zarovnani mi
prijde zvlastni, neni pres celou sirku, obecny problem, celkove by containers zaslouzili inspekci,
prijde mi, ze se pouzivaji ruzne, nekde dokonce vnorene a je v tom bordel" (the alignment looks
odd, it does not take the full width, it is a general problem; the containers deserve an
inspection, different ones are used, some even nested, and it is a mess).

Measured that day at 1920 px: paragraphs ended at 768 px, the picture at 672 px and the cards at
1248 px on one page. 29 of 32 kinds of page had two to five right edges, 69 elements typed
`max-w-3xl`, and the landing used a container of its own (76rem) with limits nested in limits.

# Required behaviour

1. **One container.** `.gf-container` (78rem, with the page's gutters). `base.html` puts it on
   `<main>`; a template inside it adds no other. The landing, whose bands run from edge to edge,
   puts one into each band.
2. **Columns decide.** A block fills its column. Where a line would be too long to read, the layout
   gives the text a neighbour, never a width: a picture (`grid lg:grid-cols-2`), the contents of an
   article, a heading beside its lead (`.gf-section-head`). A long text in a wide column uses the
   next step of the type scale (`.gf-article`).
3. **Neighbours share their edges.** Grids that stand under each other use the same columns and the
   same column gap.
4. **One set of parts.** A box is `.gf-panel` or `.gf-card`, a title `.gf-title`, `.gf-h2` or
   `.gf-h2-box` (inside a box), and the distance between two sections `.gf-section`, all defined
   once in `site/styles/app.css`. A template adds a colour or a hover to them and builds none of
   its own; a box never stands in a box only to frame it twice.
5. **An exception is named** in `registry/containers.toml` with its reason; one that nothing uses
   any more is refused as well.

# How it is checked

- `node scripts/containers.mjs` (pre-commit, the site build, CI) reads templates and stylesheet:
  widths, and boxes, corners, titles and distances put together by hand, a second offset for a
  link's target and a class left outside the quotes of a binding.
- `tests/e2e/layout.spec.mjs` opens one page of every folder in both languages on a desktop and a
  phone: no nested container, one pair of edges, and every block in the flow fills its parent;
  on a desktop also that no heading touches the block above it and no box stands in a box.
