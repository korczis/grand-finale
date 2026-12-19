---
id: project.presentation-doctrine
version: 1
kind: rule
title: "Every page serves a named audience in a declared view, from one source, and every line of this doctrine is checked"
description: "The owner's presentation doctrine of 2026-12-18: audience first, one scenario in many views and many derived formats, derived status, simulated looks simulated, silence proves nothing, native tools first, honest limits, continuity not death, plain language, bilingual parity, enforced by gf.* checks."
statement: "A public page declares its audience and its view; a scenario renders all its views and derived formats from one canonical source; every capability claim carries its project.honest-status label; simulated surfaces and outputs say so; no copy equates silence with death, incapacity or authorization; scenarios point to the platforms' own legacy tools and link their limits; high-risk audiences see referrals; no funeral imagery and no death words in heroes or headings; story, legal and family pages stay within LIX 40 in both languages; Czech and English carry the same claims, views, formats and journeys. Each line is a gf.* check run in CI before deploy and against production, refusing the publish outside a shrink-only baseline."
status: active
class: blocking
depends_on: [project.honest-status@2, project.silence-is-not-death@1, project.bilingual-parity@1, project.stories-are-fictional-and-dignified@1, project.publication-safety@1]
tags: [product, doctrine, presentation, audience]

x-majordomus:
  reviewed_because: "the gf.* checks land with issues I0043 to I0050 (milestone M008); until each check exists, a reviewer judges its line against the built site, and the table below says which check is still missing"
---

# Rationale

The owner's order of 2026-12-18, verbatim: "vic rules, prepinatelna zobrazeni, odvozene formaty,
views, nazornost, hezkost, udelej si pruzkum kdo je cilovka a jak to prezentovat a to si
zapamatuj a enforce". The research behind it, the nine audience segments and the doctrine text
are in `.ai/repo/knowledge/curated/presentation-doctrine.md`. Grand Finale is a
security-sensitive product: its public site explains and simulates the real engine for a
specific reader, and never sells more than the evidence supports.

# The twelve lines and their checks

| # | Line | Check | Lands with |
|---|---|---|---|
| 1 | Audience first: every page declares audience and view; the landing routes each audience to its default view | `gf.page-declares-audience-and-view`, `gf.audience-default-view` (both in `tests/e2e/audience-view.spec.mjs`; `view_problems` in `xtask/src/site.rs`), `gf.audience-coverage` | I0044, I0045 |
| 2 | One scenario, many views (story, flow, timeline, decision table, audit, legal, developer) from one source, `?view=` deep links | `gf.scenario-has-views`, `gf.views-share-one-source` | I0046 |
| 3 | One scenario, many formats (JSON, Markdown, iCal, checklist, print handover, Czech notary inventory), no secret in any | `gf.scenario-has-derived-formats`, `gf.no-secrets-in-formats`, `gf.print-is-self-sufficient` | I0047 |
| 4 | Status is derived, never implied: the seven labels of `project.honest-status`, one evidence dashboard | `gf.claim-has-status-badge`, `gf.status-is-evidenced`, `gf.evidence-dashboard-complete` | I0048 |
| 5 | Simulated looks simulated: a persistent banner, watermarked outputs | `gf.simulated-banner`, `gf.derived-output-watermarked` | I0047, I0048 |
| 6 | Silence proves nothing; unknown is shown as unknown | `gf.silence-never-proves`, `gf.unknown-state-is-visible` | I0046, I0050 |
| 7 | Native tools first: point to the platforms' own legacy tools, never claim to replace them | `gf.native-tools-first` | I0049 |
| 8 | Honest limits on every page; referrals for high-risk audiences, no publish template by default | `gf.threat-model-linked`, `gf.high-risk-referral` | I0049 |
| 9 | Continuity, not death: no funeral imagery, no death words in heroes or headings, no fear copy | `gf.no-death-imagery`, `gf.death-words-placed` (both in `scripts/calm-copy.mjs`, lists and reasoned exceptions in `site/calm-copy.json`); fear copy is a reviewer's line | I0050 |
| 10 | Plain language by audience: LIX 40 on story, legal and family pages, terms link the glossary | `gf.reading-level-per-audience` (`scripts/calm-copy.mjs`: every page whose declared view is `story`; the pages over 40 are listed with their LIX and the list only shrinks); `tests/e2e/glossary.spec.mjs` walks a term from a technical page to the glossary and back | I0050 |
| 11 | Bilingual parity of claims, views, formats and journeys; jurisdiction-specific legal notes | `gf.bilingual-parity`, `gf.journeys-walkable` | I0043 |
| 12 | Enforced: each check runs before deploy and on production; a failure outside the shrink-only baseline refuses the publish | the runner of I0043 | I0043 |

# Source

The owner's order of 2026-12-18, relayed through the hub session, and its research; recorded in
`.ai/repo/knowledge/curated/presentation-doctrine.md` (PR #18).
