---
id: project.every-page-has-schema-front-matter
version: 1
kind: rule
title: Every page carries front matter the schema accepts, with its own title, description and social card
description: Every page under site/content, generated or hand-written, has TOML front matter that site/front-matter.schema.json accepts, and across pages no two share a title tag, description, social card or card text, and each page's language counterpart exists and points back; scripts/front-matter.mjs refuses anything less in the site build and on commit.
statement: A change that adds or alters a page (a registry entry, an xtask generator, a template's page kind or a hand-written Markdown file) keeps node scripts/front-matter.mjs at zero findings; the fix is made where the page comes from (the registry or the generator), never by loosening the schema for one page; a new page kind adds its own keys under extra without a schema change, and the shared core (kind, lang, alt_lang, path, alt, title_tag, crumbs, og_image, og_alt) stays required.
status: active
class: blocking
depends_on: [project.bilingual-parity@1]
tags: [site, seo, social, derived]

x-majordomus:
  reviewed_because: the decision is the repository's own gate (node scripts/front-matter.mjs), run by scripts/site-build.mjs in the Pages workflow and, as staged, by the pre-commit hook when a page or the schema changes; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner's orders of 2026-12-18, verbatim: "kazda page, musi mit frontmatter + enforced
chema, stena kvalita, nez bueme pokracovat" and "toto musi byt enforced, fixed existing pages,
enforced for new ones automagically", with "vse musi mit emotional og social tag previews" and
"kazda page vlastni photo, nahled". Measured on main the same day: 268 pages, 88 findings:
22 simulation pages repeating their use case's description, card and alt, 13 card alts that
were a bare section title ("Otázky"), and 6 card names the pattern did not expect.

# Required behaviour

1. **One schema** (`site/front-matter.schema.json`, JSON Schema 2020-12) states the shared core:
   title, description (50-170 characters), template, weight, and under `extra` the kind,
   language pair, path pair, title tag (at most 65), crumbs, the page's social card in its own
   language and the card's alt text. Unknown top-level keys are refused; a page kind's own keys
   under `extra` are free.
2. **Across pages** `scripts/front-matter.mjs` refuses a repeated title tag, description, card,
   card alt or path, a language pair that is not two languages, a counterpart that is no page or
   does not point back.
3. **Every page has its own card.** `cargo xtask cards` writes one per page kind and entity; a
   story's card (use case, simulation) carries the person of the first audience that lives it.
4. **Enforced where pages are made:** the site build runs the validator's own tests and then the
   validator after `cargo xtask gen --check`; the pre-commit hook runs it over the staged tree
   whenever a page, the schema or the validator is staged.
