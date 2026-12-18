---
id: project.bilingual-parity
version: 1
kind: rule
title: "Czech and English are both complete, and a language switch keeps the entity"
description: "Every published record is complete in cs and en (titles, slugs, summaries, body, UI strings, SEO, alt text, captions, simulation labels, safety text); alternates are reciprocal and a locale switch lands on the same entity."
statement: "A content record is published only when its Czech and English versions are both complete; every page declares reciprocal hreflang alternates for its existing translations, and the language switch links to the same entity in the other language, never to an unrelated page."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "enforced by cargo xtask gen (a record incomplete in either language is refused) and by scripts/language-parity.mjs, a step of scripts/site-build.mjs that CI runs before the deploy: it compares the two built pages of every entity, with its self-test scripts/language-parity.test.mjs in the Pages workflow"
---

# Rationale

The specification, section 12: "Czech and English are first-class languages. Do not translate
only menus." Translation preserves meaning, not word order; stable ids and technical semantics
are shared. Zola treats the default language differently from the others, so the generated URLs
of both languages are tested rather than assumed.

Complete records are not enough: a template can print a section, a control or a safety notice in
one language only, or an interface word of the other. `scripts/language-parity.mjs` therefore reads
the built pages (issue I0179). What must differ is declared with its reason in
`site/language-parity.json`, and an entry that is no longer needed is refused.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
