---
id: project.publication-safety
version: 1
kind: rule
title: "Confidentiality is the default; disclosure is never the automatic first step"
description: "Sensitive scenarios default to confidentiality, keep legal review and editorial oversight as separate steps, never promise absolute safety or coercion resistance, and never present a technical executor as a legal will or a transfer of ownership."
statement: "A plan, template, story or page never makes public disclosure the first or automatic effect, never promises that a system cannot be bypassed, compromised or coerced, and never claims that Grand Finale constitutes a legally valid will or transfers legal ownership."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "a reviewer judges content against it; the engine enforces the mechanical half (each effect behind its own window, quorum, acknowledgments and hold), and cargo xtask gen refuses a page that calls a plan a will"
---

# Rationale

The owner: "Nejhorší možný výsledek není, že zpráva dorazí pozdě. Nejhorší je, že Grand Finale
zveřejní identitu informátora, zatímco je novinář pouze bez signálu." (The worst outcome is not a
late message; it is exposing a source while the journalist merely has no signal.)

# What it requires

- Public release requires stricter, independent confirmation than a private handover.
- Metadata can endanger people even when content is encrypted; pages say so.
- Publication can endanger third parties; pages say so.
- A legal will, custodial arrangements, legal succession and service-provider permissions are
  four different things from technical execution; a repository transfer, organisation control,
  a domain transfer, credentials and legal ownership are five different operations.

# The law, checked

`cargo xtask gen` refuses a page on which Grand Finale or a plan is a will, or takes a will's place
(`claims_a_will`), and an answer of the FAQ marked `legal` that links no source declared in
`registry/articles/outside.toml` in either language (`source_problems`).

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
