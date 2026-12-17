---
schema: knowledge/v1
id: atlas-specification
kind: knowledge
class: convention
title: "The content atlas specification (owner, 2026-12-17)"
description: "The owner's content-atlas specification of 2026-12-17: the page anatomy, the routes, per-page SEO and the two definition-of-done journeys."
status: verified
epistemics: decided
date: 2026-12-17
tags: [atlas, site, seo, i18n]
route: project
provenance:
  origin: authored
---

# The content atlas specification (owner, 2026-12-17)

Source: owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'. This note keeps what the rules and the plan do not: the page anatomy and the
acceptance journeys. The doctrine lives in the rules (project.content-is-a-typed-graph,
project.bilingual-parity, project.one-engine-for-simulation,
project.stories-are-fictional-and-dignified, project.honest-status,
project.publication-safety), the categories and cases in `.ai/repo/why/`, the work in milestone
M002.

## Use-case page anatomy

Human introduction (a problem, never jargon first); why it matters; a concrete situation; how
Grand Finale helps (prepare, check-in, evaluate confirmations, ask trusted people, evaluate
policy, only individually authorized effects proceed; adapted per case); what the user configures
(schedule, channels, response mechanism, trusted people, windows, evidence, thresholds, grace
period, recipients, actions, per-effect conditions, cancellation and recovery); a data-derived
timeline (reference: a challenge every 14 days, 7 days to answer, then the trusted-contact window
of a configured duration; no default duration is invented); possible outcomes beyond the happy
path (user confirmed, friend confirmed, no valid response, invalid, late, missing evidence,
provider failure, conflicting observations, authorized, suppressed, recovery or cancellation);
risks and limitations; related content generated from the graph.

## Application page anatomy (15 sections)

What it accomplishes; who should use it; what must be prepared; who is authorized to act; how the
process starts; which evidence is valid; each decision branch; what information is transferred;
how data is protected; how external systems participate; how to test without real effects; what
may go wrong; how to cancel or recover; which capabilities are implemented or planned; the
related story, case and simulation. A configuration is shown as importable only if it validates
against the versioned plan schema; otherwise it is labelled illustrative.

## Routes (desired, verified against Zola rather than assumed)

Czech: `/cs/`, `/cs/pro-koho/`, `/cs/kategorie/`, `/cs/pripady/`, `/cs/aplikace/`,
`/cs/pribehy/`, `/cs/funkce/`, `/cs/integrace/`, `/cs/simulace/`, `/cs/jak-to-funguje/`,
`/cs/bezpecnost/`, `/cs/slovnik/`. English: `/en/`, `/en/for-whom/`, `/en/categories/`,
`/en/use-cases/`, `/en/applications/`, `/en/stories/`, `/en/features/`, `/en/integrations/`,
`/en/simulations/`, `/en/how-it-works/`, `/en/security/`, `/en/glossary/`. Every page works on
direct navigation on GitHub Pages, without hash routing, with indexable main content and the base
path respected; old routes get aliases. Zola serves its default language without a prefix, so a
`/cs/` prefix needs a deliberate choice (ADR 0003).

## SEO per page

Unique localized title and description, one H1, canonical, `lang`, reciprocal hreflang, Open
Graph and Twitter cards with a 1200x630 image that exists, breadcrumbs, JSON-LD only where true
(WebSite, WebPage, BreadcrumbList, Article for stories marked fictional, DefinedTerm for glossary,
SoftwareApplication if genuinely applicable; never reviews or ratings), sitemap entry. Each case
answers a distinct search intent (for example "What happens to my GitHub repositories if I
die?"); no near-duplicate pages.

## Definition of done: two journeys, in Czech and English

1. Grand Finale → Journalists → Journalist becomes unreachable → story → secure handover
   application → evidence requirements → simulation → related safety concepts.
2. Grand Finale → Founders → Open-source continuity → maintainer story → repository succession
   application → permission requirements → simulation → related integrations.

Both are real URLs with complete content, working links, illustrations, SEO and automated
validation; adding a case updates every surface from its record.