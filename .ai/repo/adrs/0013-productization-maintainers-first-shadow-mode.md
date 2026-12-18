---
schema: adr/v1
id: adr-0013
kind: adr
title: "Productization: maintainers and founders first, one real path in shadow mode, open core"
status: proposed
date: 2026-12-18
tags:
  - product
provenance:
  origin: authored
---

# 13. Productization: maintainers and founders first, one real path in shadow mode, open core

- **Status:** proposed (product decision taken by the mesh on the owner's order of 2026-12-18:
  "udělejte průzkum, jak to nejlépe produktizovat, ... rozhodnutí formalizujte a pokračujte")
- **Date:** 2026-12-18
- **Evidence:** the market study in `.ai/repo/knowledge/curated/market-study-2026-12-18.md`
  (sources with URLs and dates); the product vision in `product-vision.md`

## Context

Everything Grand Finale does today is simulated: the real e-mail, SMS and git carriers are
registered `inert` (`crates/gf-engine/src/adapters.rs`), every connector is simulated, and ADR 0009
(threshold custody) is a design. The field around it fires on silence (Google Inactive Account
Manager, Bitwarden and Proton emergency access grant after a wait unless the owner objects), covers
death only (Apple, Meta), or trusts one person or one vendor. No offer gives an explainable,
replayable verdict. The one claim only Grand Finale can make is: **nothing irreversible happens on
silence alone, and you can replay why.**

## Decision

1. **First audience: solo maintainers, founders and infrastructure owners.** Their absence stalls a
   project others rely on (truck factor 1 is common), a forge's own succession covers only some of
   their assets, and a succession path is itself an attack surface: a quorum, a hold and a signed
   stand-down answer that directly. The persona exists (`.ai/repo/why/audiences/maintainers-founders.md`)
   and gets its page and template first (I0090).
2. **Channel, not end user: Czech lawyers and notaries.** Grand Finale is the technical executor
   beside a will or a § 38 advance declaration (předběžné prohlášení), never a will itself; a
   professional can be a quorum member or a share custodian (I0095).
3. **High-risk audiences after an external review.** Journalists, whistleblowers and people in
   conflict zones carry the highest harm from a false positive; they are served through partner
   organizations only after the review of I0099.
4. **The MVP is one real path, run in shadow mode** (I0097): a signed-challenge check-in, 2-of-3
   attestations signed with keys generated in the friends' browsers, the hold with the signed
   stand-down, and a release that stays simulated. In the public app these are **local key
   operations only**: every carrier (e-mail, SMS, social, git) stays inert there, nothing is sent
   and nothing is released. A person who runs the path on their own node may keep real check-ins
   and attestations for months; the rates of false positives and of `unknown` cycles they observe
   are what a later decision rests on.
5. **The first real release is ADR 0009's encrypted bundle** (I0098): per-recipient encryption on the
   principal's device and a k-of-n content key, so the operator holds ciphertext only. Nothing hosted
   ships before it.
6. **Open core.** The engine, the CLI, the WASM simulator and the self-hosted node stay MIT. A hosted
   witness node may be offered later; it counts as one of *n* and is never enough alone. A
   professional tier (multi-client, custodian role) is a hypothesis.
7. **Prices are hypotheses until interviews test them** (I0093). The study's comparables are recorded;
   no page states a price.

## Alternatives rejected

- **Families first.** The largest market, but anchored at free (Google, Apple) or about $20 a year,
  and the least able to manage keys and quorums. Kept as the second audience.
- **A hosted service first.** It would ship before ADR 0009, so the operator could bypass the quorum
  (the FAQ already admits this); rejected until I0098.
- **Real e-mail delivery first.** Deliverability and carrier-health attestation are unsolved (the
  adapter is inert for that reason); a signed challenge is cryptographic and observable.

## Consequences

- The site gains a maintainer/founder path (I0090), a sourced comparison with a simulator toggle
  (I0091, toggle after I0072), legal-status answers (I0092), a design-partner call to action through a GitHub issue form, so the
  site collects no data (I0093), shareable verdict permalinks (I0094), a page for lawyers and notaries (I0095) and the
  project's own succession plan as proof (I0096). The threat model exists once, in I0087;
  the external review (I0099) starts from it.
- Kill criteria: ten maintainer and founder interviews show no willingness to pay, or shadow mode
  shows most cycles pausing in `unknown`.
