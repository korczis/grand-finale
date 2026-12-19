---
id: project.verification-history-is-retained
version: 1
kind: rule
title: "A verification trend is drawn only from retained, versioned reports of a comparable scope"
description: "The verification pages show the report of the built commit and nothing older; a history or trend needs reports kept under a retention policy with their schema version, and compares only runs of the same metrics, target, features and measurement settings, naming every change of scope."
statement: "No page draws a verification history, trend or comparison until the reports it reads are retained under a stated policy (where, how long, which runs) and each carries its schema version (grand-finale.verification/v1 or later). A 30-day CI artifact is a hand-over to the site build, not a history. A trend compares only reports of the same metrics, target, feature selection and measurement configuration; where the scope changes, the chart says so at that point instead of joining the series. A run that is missing in the series is drawn as missing, never interpolated."
status: active
class: blocking
depends_on: [project.honest-status@2]
tags: [verification, site, data, history]
---

# Rationale

The owner's verification design of 2026-12-19 asks for history, and in the same message names its
condition: "Trend nevznikne z posledního XML. Potřebujeme verzované výsledky a pravidla jejich
uchovávání. Srovnávat bych dovolil pouze odpovídající rozsah: stejné metriky, cílové prostředí,
výběr features a srovnatelnou konfiguraci měření. Při změně rozsahu musí graf tuto změnu přiznat."

Measured when this rule was written: `ci.yml` keeps the `verification-report` artifact for 30 days
(`retention-days: 30`) and nothing else stores a report, so no retained series exists. The
history page (`/overeni/historie/`) is therefore not built; issue I0448 holds it until a store
does, and this rule says what that store must give it.

# What a store must give

- Each report as written by `cargo xtask verification build`, with its `schema`, the tested
  commit and the run, never re-derived from the pages.
- A retention policy in the repository: where the reports live, for how long, and which runs
  (main only, or pull requests too).
- The scope of each report (`environment`: toolchain, target, test runner, coverage tool, and the
  parts it measured), so that a comparison can refuse two reports of different scope.

# Enforcement

A reviewer judges this until the history page lands; the change that adds it adds its gate (a
build that draws a series from reports of differing scope or without a schema is refused).
