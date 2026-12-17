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
  reviewed_because: "enforced by the atlas validator (translation completeness, reciprocal alternates) once issue I0009 lands"
---

# Rationale

The specification, section 12: "Czech and English are first-class languages. Do not translate
only menus." Translation preserves meaning, not word order; stable ids and technical semantics
are shared. Zola treats the default language differently from the others, so the generated URLs
of both languages are tested rather than assumed.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
