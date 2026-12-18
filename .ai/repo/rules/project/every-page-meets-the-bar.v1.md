---
id: project.every-page-meets-the-bar
version: 1
kind: rule
title: "Every page is tagged, interactive and free of new findings"
description: "Every page inherits at least one topic from the rules and features it links to, each topic is a page pair that lists its pages and plays its moments, and the site build refuses any finding of the page inventory that site/page-bar.json does not list; that list only gets shorter."
statement: "A change that adds or alters a page keeps the site build green on three checks: cargo xtask gen refuses a page no link leads to a topic from and a rule or feature that belongs to no topic (registry/topics.toml); site/front-matter.schema.json requires one to four topics under extra.tags; scripts/page-inventory.mjs --bar site/page-bar.json refuses a finding the bar does not allow and an allowance no page needs any more. Nobody tags a page by hand, and the bar is never extended to let a new page through."
status: active
class: blocking
depends_on: [project.every-page-is-inventoried@1, project.every-page-has-schema-front-matter@1]
tags: [site, seo, quality, derived]

x-majordomus:
  reviewed_because: "enforced by cargo xtask gen, scripts/front-matter.mjs and scripts/page-inventory.mjs --bar, all run by scripts/site-build.mjs in the Pages workflow before the deploy, with tests/e2e/topics.spec.mjs in the browser suite"
---

# Rationale

The owner's order of 2026-12-18, verbatim: "vse musi mit vlastni page, route, seo, og, preview,
tags, interactivity, content, use template, follow .ai, template, frontmatter, tags" and "kazda page
musi splnovat schema, kvalitu, content, byt top notch".

Measured that day on the build of e99c630: 182 entities on 464 pages, 89 without a finding, and no
page with a topic. The eleven rule pages had no visual at all.

# Required behaviour

1. **A topic is derived.** `registry/topics.toml` says which rules and features a topic is about.
   `xtask/src/topics.rs` gives every other page the topics its links mention most, at most four, the
   same in both languages.
2. **A topic is a page.** It plays the moments of a run in which its rules decided and lists every
   page that names it, searchable, with its own social card.
3. **A finding is repaired, not listed.** `site/page-bar.json` may hold a finding only until it is
   repaired; an entry that is no longer needed fails the build.
4. **A spec that walks pages from the sitemap says so** with `// @covers <kind>`, and a kind no page
   has is refused, so "tested" is never claimed for a page that does not exist.

# Source

The owner's `/orchestrate` order of 2026-12-18, received in session
df513bc2-5945-44b5-ba6d-cea781777b2e.
