---
id: project.typography-is-derived
version: 1
kind: rule
title: Every page sets its type on one scale that typography.js derives
description: registry/typography.json is the one place the site's type is decided; scripts/typography.mjs runs typography.js over it and generates every Tailwind text-* size, its line height and the prose rhythm of .format; no template, stylesheet or script types a font size.
statement: A text size on any page of the site is a step of the scale typography.js derives from registry/typography.json, through a Tailwind text-* class or the generated .format prose rules; a typed size (an arbitrary text-[...] class, an inline font-size, a font-size in a stylesheet outside site/styles/typography.gen.css) is refused, and the generated file is never edited by hand.
status: active
class: blocking
depends_on: [project.visual-stack@1]
tags: [ui, site, typography, doctrine]

x-majordomus:
  reviewed_because: the gates below refuse a stale scale and any size off it on every route; a reviewer judges the scale's ratio and steps
---

# Rationale

The owner's order of 2026-12-18, verbatim: "rovin kazdou jednu page / use typography.js + enforce
it eveywhere, use best of best, propoj vse, vyuzij synergie vsech features, dokumentuj to at se to
jiz pouziva vzdy" (level every single page; use typography.js and enforce it everywhere; document it
so it is always used). One modular scale and one vertical rhythm make every page read as one
product; a size typed per template drifts the moment the next template is written.

# How it is derived

- `registry/typography.json`: base size, base line height, scale ratio, header and body weight,
  the exponent of each Tailwind step (`xs` … `7xl`) and which step each prose heading takes.
- `node scripts/typography.mjs` runs typography.js (`scale()`, `rhythm()`) and writes
  `site/styles/typography.gen.css`: an `@theme` block that replaces every `--text-*` size and line
  height, the rhythm unit (`--gf-rhythm`, `--spacing-rhythm`), and the `.format` prose rules.
- The fonts are AlgoGlyph's, derived by `xtask/src/design.rs` into `site/styles/theme.gen.css`.

# Required behaviour

- Change the type by changing `registry/typography.json`, then `node scripts/typography.mjs`.
- Use Tailwind `text-*` classes; never `text-[…]`, an inline `font-size`, or a `font-size` in a
  stylesheet other than the generated one.

# Gates

| Gate | Where | Refuses |
|---|---|---|
| `typography --check` | `scripts/site-build.mjs` (CI and every hand build), pre-commit when the config, generator or output is staged | a stale `typography.gen.css` |
| `tests/e2e/typography.spec.mjs` | the Playwright suite (CI, `npm run test:e2e`) | a config typography.js cannot derive; any text in `main` on any route of the sitemap, at 390 px and 1280 px, whose computed size is not a step of the scale (with a negative control) |
