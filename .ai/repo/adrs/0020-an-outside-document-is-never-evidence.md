---
schema: adr/v1
id: adr-0020
kind: adr
title: "An outside document is never evidence"
status: accepted
date: 2026-12-19
tags:
  - connectors
  - engine
provenance:
  origin: authored
---

# 20. An outside document is never evidence

- **Status:** accepted. Decided by the owner (I0304).
- **Date:** 2026-12-19
- **Scope:** `registry/connectors/detection-people.toml` (legal-document-verification,
  death-record-evidence), `crates/gf-connect/src/registry.rs`, `registry/site.toml`.

## Context

Two catalog connectors would read a document from outside the plan as evidence: a court record
or other legal document, and a death record. The plan's rules say that silence is not death,
and that the status of a connector is derived from what really runs (rule
`project.honest-status`). A document someone else issued cannot be checked by the engine. It may
be forged, out of date or about another person, and it is not one of the principal's own keys.

## Decision

An outside document is never evidence. Neither connector is built. A document of that kind may
reach a person who reads it, outside the plan, and it confirms, ends or starts nothing.

The question and the answer, verbatim (session 28d7affd, 2026-12-19T05:26:46Z):

> **Question:** I0304 is waiting on your decision: may the legal-document-verification and
> death-record-evidence connectors read documents from outside (a court record, a death
> certificate) as evidence at all?
>
> **Answer:** Never as evidence (Recommended): Both stay documented only: an outside document
> never confirms or ends anything; at most a person reads it. Cost: those two connectors are never
> built.

## Alternatives rejected

- **Only as a hint for a person.** It would add an evidence type that every rule then has to
  ignore, and it invites a later change that lets it count.
- **Decide later.** The two connectors would keep reading as work in progress.

## Consequences

- Both connectors stay in the catalog, documented. Their contract state is pending, and the
  blocker each page shows is this decision, not work still to do.
- I0304 closes with this record. A change of mind needs a new ADR that supersedes this one.
