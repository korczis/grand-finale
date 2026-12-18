---
id: project.every-feature-is-present
version: 1
kind: rule
title: "A feature exists only when every surface shows it"
description: "Every feature of registry/features.toml can be played, has situations, rules, tests, audiences, a JSON document and a wiki entry; the matrix on the Features page and in the wiki is derived and has no gap."
statement: "Every feature of registry/features.toml has at least one entry on each surface of the matrix: a moment of a recorded run that plays it, a situation, a rule, a test file its rules name, an audience, its document in the JSON API and its entry on the wiki page Features. The counts are derived by xtask/src/presence.rs from the records the pages are rendered from, the Features page and each feature's page show them and lead to what they count, and cargo xtask gen refuses a feature with an empty surface. There is no list of exceptions: a feature that cannot be shown yet is a plan issue, not a feature."
status: active
class: blocking
depends_on:
  - project.public-data-has-an-api@1
  - project.every-page-meets-the-bar@1
  - project.honest-status@2
tags: [product, site, features, tests, docs]

x-majordomus:
  reviewed_because: "enforced by xtask/src/presence.rs (an empty surface is refused by cargo xtask gen), by its unit tests and by tests/e2e/presence.spec.mjs; Majordomus runs no validator for it, so a reviewer judges whether a new surface belongs in the matrix"
---

# Rationale

The fleet rule `fleet.capability-exists-on-every-surface` asks for a matrix of features and
surfaces whose gaps only shrink. Here every gap is closed, so the gate needs no baseline.

# Enforcement

- `cargo xtask gen`: refuses a feature that a surface does not show, and writes
  `docs/wiki/Features.md`; `--check` refuses a stale one.
- `tests/e2e/presence.spec.mjs`: every number on every feature page equals what the reader finds
  behind its link, in both languages.
