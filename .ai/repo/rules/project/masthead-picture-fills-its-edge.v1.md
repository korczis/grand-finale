---
id: project.masthead-picture-fills-its-edge
version: 1
kind: rule
title: "The picture of a page's head fills its right edge and fades under the text"
description: "A page whose head carries a picture shows it through gf/parts/masthead.html: from lg (1024 px) up flush with the panel's right edge, as tall as the panel and in proportion, fading out to the left under text that stays solid above it; on a phone a band across the top that fades into the text."
statement: "A template that puts a picture beside a page's h1 includes gf/parts/masthead.html in a header with gf-panel gf-masthead and data-hero, with the text in gf-masthead-text; it never draws that picture by hand. The picture is never stretched, never floats in an empty box and never covers the text, and the text over it keeps full opacity."
status: active
class: blocking
depends_on: [project.one-container@1, project.every-page-meets-the-bar@1]
tags: [ui, site, layout]

x-majordomus:
  reviewed_because: "tests/e2e/masthead.spec.mjs measures every built page with a picture in its head at 1280 px light, 1024 px dark and 390 px; tests/e2e/routes.spec.mjs refuses on every sitemap page a picture beside the h1 that is not the component's; both run before the deploy and with GF_LIVE=1 on production"
---

# Rationale

A picture beside a heading was drawn three ways by three templates. The simulation put its 16:10
illustration of the reader into a square column, so it floated in an empty box beside the text.
The audience page set its photograph beside the text in a two-column grid, and a guide entry put
its portrait in a fixed column to the left. One component now draws all three.

- **From lg (1024 px) up**, the picture lies under the text. It is flush with the panel's right
  edge and as tall as the panel, so it fills that side. Its width follows its proportions up to
  about half of the panel. A wider panel crops it around its middle, or keeps its right side when
  the picture's story ends there, and it is never stretched. It fades out towards the left, and the
  text runs over it at full opacity.
- **Below lg**, on a tablet and a phone, the picture is a band across the top of the panel that
  fades into the text below. At 768 px a picture beside the text would crop a face to its edge.
- **From the data, never by hand.** The page model's `Masthead` trait (`xtask/src/masthead.rs`)
  writes the picture into the page's front matter as `extra.masthead`: its file, its twin for the
  dark scheme, its focus and whether it loads first. Its size is read from the file, never typed,
  and beside the text the box takes the picture's own proportions from it. A template reads that
  and sets nothing itself. `masthead` is a field of every generated page, so a new kind of page cannot be
  added without saying whether its head shows a picture.

The landing's own hero (`.gf-hero` in `gf/home.html`) is the same idea across the full width of
the window, with its photograph under a shade. It stays as it is, and it is the one exception the
route test allows.

# Enforcement

- `tests/e2e/masthead.spec.mjs` measures every built page whose head carries the component, in
  three settings: 1280 px in the light scheme, 1024 px in the dark scheme, where the dark twin
  must show, and 390 px. It reads the pages from the build, so a new page is measured without a
  list.
- `tests/e2e/routes.spec.mjs` checks every page of the sitemap. It refuses a picture in the h1's
  header or hero that the component did not draw.
- `registry/containers.toml` names the one width the component sets, with its reason.
- `cargo xtask gen` reads each picture's size from its file (`masthead::measure`, unit-tested in
  `xtask/src/masthead.rs`). It refuses a page whose picture is missing under `site/static`, cannot
  be measured, or has a dark twin of another size. Typed sizes had been wrong: the audience page
  reserved 768 x 480 for `persona-digital-legacy.webp`, which is 960 x 720.
- `site/front-matter.schema.json` states the shape of `extra.masthead` and requires it on every
  audience page, every simulation and every person of the guide.

# Source

The owner's messages of 2026-12-19 in session 2687ba14-afa9-42d0-9cde-10ecf86bbb85, verbatim, with
two screenshots of a simulation page: "neslo by tu grafiku vpravo zarovnat k pravemu okraji a
proporcialne vertikalne roztahnout, at to vyplni, at to ma klidne alpha gradient smerem vlevo, aby
text zleva vpravo byl solid a pres to", followed by "globalni problem; komponentizuj, pores na
vsech releavantnich routesl documet id, endforce it".
