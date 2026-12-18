---
schema: knowledge/v1
id: presentation-doctrine
kind: knowledge
class: fact
title: "The presentation doctrine: the owner's order of 2026-12-18, the audience segments and twelve checkable lines"
description: "The owner's order verbatim (more rules, switchable views, derived formats, research the audience, remember and enforce), the nine audience segments ranked by fit with the simulated release, and the twelve-line doctrine that milestone M008 enforces."
status: verified
epistemics: decided
date: 2026-12-18
tags: [presentation, audience, doctrine, owner]
route: project
provenance:
  origin: authored
---

# The presentation doctrine

## The owner's order

Given on 2026-12-18 and relayed through the hub session, verbatim: "vic rules, prepinatelna
zobrazeni, odvozene formaty, views, nazornost, hezkost, udelej si pruzkum kdo je cilovka a jak
to prezentovat a to si zapamatuj a enforce". The research was done read-only by the hub session
(88 cited sources); this record keeps its segment ranking and its doctrine. Milestone M008 and
issues I0042 to I0050 turn the doctrine into rules and checks.

## Segments, ranked by fit with the release as it stands (every effect simulated)

| # | Segment | Fit now | Default view and format |
|---|---|---|---|
| 1 | Founders and open-source maintainers | high | developer view; JSON plan; a Markdown succession file |
| 2 | IT/ops owners (break-glass) | high | decision table and audit view; checklist; iCal drill schedule |
| 3 | Families and personal legacy | high value, medium fit | story view; printable handover |
| 4 | Estate lawyers and notaries (intermediaries) | medium | legal view; Czech notary inventory |
| 5 | Crypto holders (Grand Finale never holds keys) | medium | decision table |
| 6 | People facing medical incapacity (incapacity is not death) | medium | story and timeline |
| 7 | Journalists and editors | concept high, deployment low | flow view |
| 8 | Whistleblowers | low, educational only | story view with referrals |
| 9 | Activists in high-risk environments | low, educational only | story view with referrals |

Two facts shape every segment:
- Czech law has no special regime for digital inheritance. Digital assets pass through ordinary
  inheritance proceedings conducted by a notary.
- A platform's own legacy tool can outrank a will (US RUFADAA). The product therefore tells
  people to configure the native tools; it never replaces them.

## Doctrine

```text
Grand Finale presentation doctrine (owner order 2026-12-18)
 1. Audience first. Every page declares its audience(s) and view. The landing routes each
    audience (family, incapacity, maintainer, IT/ops, lawyer/notary, crypto, journalist,
    whistleblower, activist) to its default view and format, derived from the registry.
 2. One scenario, many views. Each scenario renders story, flow, timeline, decision table,
    audit, legal and dev views from one canonical source and hash, with ?view= deep links.
    A view that disagrees with the source is a defect.
 3. One scenario, many formats. Each scenario ships JSON (schema-valid), Markdown, iCal
    check-ins, a checklist and a print/PDF handover sheet. The Czech scenario also ships a
    notary inventory (podklady pro notáře). No format carries a secret, only references.
 4. Status is derived, never implied. Every capability claim carries a badge from:
    Conceptual, Documented, Simulated, Implemented, Integration-tested, Operationally
    verified. Implemented and above link code; tested links a test; proven links a Lean
    theorem. The evidence dashboard lists every claim on every page.
 5. Simulated looks simulated. A persistent banner sits on every simulated surface. Every
    derived output from a simulation is watermarked with scenario id, version and hash.
 6. Silence proves nothing. No copy, view or diagram equates a missed check-in, inactivity or
    an attestation with death, incapacity or authorization. Unknown is shown as unknown.
 7. Native tools first. Where a platform has its own legacy tool (Google, Apple, GitHub,
    Bitwarden), the scenario tells the reader to configure it; Grand Finale plans across them
    and never claims to replace them.
 8. Honest limits on every page. Each scenario and connector links its threat model:
    assumptions, adversaries and what it does not protect against. High-risk audiences
    (journalists, whistleblowers, activists) see a "not a substitute" block with referrals
    (SafeBox, SecureDrop, Access Now, counsel) and no publish template by default.
 9. Continuity, not death. Calm, human, light-first design: line diagrams, abstract art,
    synthetic personas. No skulls, coffins, graves, candles, crosses, wreaths or funeral
    motifs. No death words in heroes or headings; they belong in legal and story views.
    No fear-marketing copy.
10. Plain language by audience. Story, legal and family pages stay within LIX 40 in both
    languages; developer pages may be dense. Every term links to the glossary.
11. Bilingual parity. CS and EN carry the same claims, views, formats and journeys. Legal
    notes are jurisdiction-specific: CZ dědické řízení and notář; US RUFADAA only where it
    applies.
12. Enforced. Each line above maps to a gf.* check run at pre-commit, in CI before deploy and
    against production. A failing check outside its shrink-only baseline refuses the publish.
```

Line 4 uses the seven labels of `project.honest-status` (proposed, illustrated, documented, simulated, implemented, integration-tested, operationally verified); the doctrine adds no second vocabulary.
