---
id: project.content-is-a-typed-graph
version: 1
kind: rule
title: "The public atlas is a typed graph, and every surface is derived from it"
description: "Categories, audiences, use cases, applications, stories, features, evidence types, effects, integrations, simulations and concepts are records with stable ids, typed relations, localized slugs, status, SEO and provenance; pages, routes, navigation, backlinks, sitemap and coverage are generated and validated."
statement: "Every public content entity is one record in the registry with a stable non-localized id, its type and schema version, and relations to other records by id; no relation lives only in prose or a URL. Navigation, related content, backlinks, breadcrumbs, indexes, sitemap entries and coverage reports are generated from validated records, and adding a use case requires no template or route-table edit."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "enforced by the atlas validator and the generator --check once issue I0009 lands; until then a reviewer applies it"
---

# Rationale

The specification: "Build a connected atlas of human problems and verifiable solutions, not a
marketing brochure full of loosely related feature descriptions", and the owner's order the same
day: "data driven, convention over configuration ... always derived + infered + generic + dynamic
always up to date gh pages".

# Entity types and required relations

| Entity | Relations |
|---|---|
| Category | contains Use Cases |
| Audience | experiences Use Cases |
| Use Case | demonstrated by Stories, implemented through Applications, related to Use Cases |
| Application | uses Features, requires Evidence Types, authorizes Effects, optionally uses Integrations, demonstrated by Simulations |
| Story | illustrates a Use Case, links its Application both ways |
| Feature | appears in Applications |
| Concept | explains any entity |
| Evidence Type, Effect, Integration, Simulation | referenced by Applications |

# Validators owed (run in generation and CI, never by hand)

Schema validity, unique ids, every reference resolves both ways, category coverage, one
application, story and simulation or labelled walkthrough per use case, cs/en completeness, route
correctness, related-content integrity, SEO fields, OG asset existence, illustration provenance,
diagram consistency, broken links, status accuracy. Acceptance test: one new use case added with
only a record, its localized text, its illustration and valid references appears on every
relevant surface.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
