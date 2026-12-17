---
schema: adr/v1
id: adr-0002
kind: adr
title: Grand Finale is a safeguard for when a person cannot act, not a dead man's switch
status: proposed
date: 2026-12-17
tags:
  - product
  - positioning
provenance:
  origin: authored
---

# 2. Grand Finale is a safeguard for when a person cannot act, not a dead man's switch

## Context

The project started as "a dead man's switch you can read, verify and replay". On 2026-12-17 the
owner reframed it, verbatim in part: "Grand Finale jako podstatně širší produkt než digitální
závěť nebo obyčejný dead man's switch ... systém, který člověku umožňuje předem rozhodnout, co se
má stát, pokud už sám nebude schopen rozhodovat, komunikovat nebo chránit své zájmy. A nemusí být
mrtvý." The full vision is condensed in `.ai/repo/knowledge/curated/product-vision.md`.

## Decision

Grand Finale is presented and built as a programmable safeguard for continuity, safety and
digital legacy: "Your decisions. Even when you can't make them." Death is one independently
evidenced event among others, never the default reading of silence. Every public surface (README,
site, wiki, social cards) leads with this positioning, and the six-state distinction of rule
project.silence-is-not-death governs the engine and the prose alike.

## Alternatives rejected

- **A dead man's switch.** Too narrow, and it teaches the wrong semantics: that silence triggers
  release.
- **A digital will.** It suggests a legal instrument the product is not (rule
  project.publication-safety).

## Consequences

- The README, landing and social description lead with the new tagline (landed in e7ef1e1).
- The bilingual site's registry audiences and use cases follow the seven areas and twenty-two
  moments under `.ai/repo/why/`.
- The term "dead man's switch" stays only as a search phrase a page may answer ("What is a dead
  man's switch?"), never as the product's name for itself.
