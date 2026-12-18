---
id: project.every-facet-value-is-a-page
version: 1
kind: rule
title: "Every facet value of the connector atlas is a route with a page of its own"
description: "A property the connector explorer filters by (group, role, status, sensitivity, visibility, reversibility) has one page per family listing every value with its count and explanation, and one page per value listing its connectors; a facet that exists only as a query string is refused."
statement: "Every value of every connector facet that is a property of the connector is a route with its own bilingual page, derived from the registry: the facet's page lists every value of its domain with its derived count and its explanation, and the value's page lists exactly the connectors that have it, explains the value in plain language, links its siblings, its facet, the explorer filtered to it, the same connectors along the family's other facets and their use cases. Czech route segments are the Czech labels transliterated, English ones the ids; nothing about a facet page is typed. A value without its explanation in both languages, a facet the explorer filters by without pages, and a facet with pages the explorer cannot filter to are refused by the generator. The use-case facet is a relation: its values link to the use-case pages and get no duplicate."
status: active
class: blocking
depends_on:
  - project.content-is-a-typed-graph@1
  - project.bilingual-parity@1
  - project.honest-status@2
tags: [product, doctrine, atlas, site, seo]

x-majordomus:
  reviewed_because: "enforced by cargo xtask gen and gen --check (xtask/src/connectors.rs check_facets: missing_texts, facet_parity over site/static/js/gf-atlas.js, route-segment uniqueness), proven by its unit tests and by tests/e2e/facets.spec.mjs; Majordomus runs no validator for it, so a reviewer judges the wording of each explanation"
---

# Rationale

The owner's order of 2026-12-18, verbatim, on
`https://korczis.github.io/grand-finale/konektory/detekce/?group=channels`: "zde by vse melo byt
navigable, vlastni page, detailne vysvetleno, propojeno, sablonovane, interaktivni, zapadajici,
.ai" (everything here should be navigable, its own page, explained in detail, interlinked,
templated, interactive, fitting in, and in `.ai`). A filter that lives only in a query string is
not a place a reader can land on, link to, find in a search engine or have explained; the
explorer stays, and every value it offers is also a page.

# What a facet value owes

| Owes | Where it comes from |
|---|---|
| A route per language | `facet_path` and `value_path` in `xtask/src/connectors.rs`, through the one `route()` of `xtask/src/site.rs`; Czech segments from `slugify(label)`, English from the id |
| An explanation in both languages | `registry/site.toml`: `cfacet_<facet>_text` and `<prefix><value>_text` beside each label |
| Its connectors, with the derived status | the registry and `derive()`, never a typed list or count |
| Links: siblings, its facet, the explorer filtered to it, the other facets' values, the same value in the other family, the use cases | derived from the same model (`facets()`) |
| SEO | a unique title and description (composed from the labels, the explanation and the derived count), canonical, hreflang, BreadcrumbList and ItemList JSON-LD, a social card, the sitemap |
| A place in the machine-readable inventory | `site/static/data/connectors.json` `facets`, with both URLs and counts |

The explorer's facet labels, the connector page's badges, the atlas root's groups and the
explorer's "browse by property" section (complete without JavaScript) all link to these pages.

# Enforcement

`cargo xtask gen` refuses, and `gen --check` in CI therefore refuses:

- a facet or value of a facet's domain without its label or explanation in either language;
- an entry of `FACETS` in `site/static/js/gf-atlas.js` that is neither a property facet with
  pages nor the use-case relation (a query-string-only facet), and a property facet the script
  cannot filter by;
- two facets of a family, or two values of a facet, on one route segment, and a facet route that
  is a connector's.

The unit tests in `xtask/src/connectors.rs` prove each refusal and that every value the explorer
offers has its page in both languages listing exactly the explorer's connectors for it;
`tests/e2e/facets.spec.mjs` walks the pages, the links and the filtered explorer in a browser.

# Source

The owner's order of 2026-12-18 quoted above; plan issue I0075.
