---
schema: adr/v1
id: adr-0026
kind: adr
title: "A connector is a folder: its text, settings, rules and form come from one place"
status: accepted
date: 2026-12-25
tags:
  - connectors
  - modules
  - convention
provenance:
  origin: authored
---

# 26. A connector is a folder: its text, settings, rules and form come from one place

- **Status:** accepted for connectors, by the owner's order below. ADR 0001 stays the general form.
- **Date:** 2026-12-25
- **Scope:** `modules/connectors/`, `xtask/src/modules.rs`, `xtask/src/connectors.rs`,
  `crates/gf-connect`, `site/templates/gf/parts/connector-form.html`, `site/static/js/gf-form.js`.

## Context

The owner's order of 2026-12-25, verbatim: "https://ifever.dev/ kazdy jeden konnektor musi mit
vlastni modul, rhai, config, docs, genrqated, derived infered, dynamic form for configuration,
reused" (every single connector must have its own module, Rhai, configuration and documentation,
generated, derived and inferred, and a dynamic, reused form for its configuration).

A connector's text stood in one of ten files shared by its group. Its settings were typed in Rust
beside its adapter, the checks of their values in the adapter's code, and a reader could see
neither before writing a binding by hand.

## Decision

1. **One folder per connector**, `modules/connectors/<id>/`, found by walking. `module.toml` says
   what it is, `config.toml` what can be set, `rules.rhai` what is refused; the README is generated.
2. **The settings are declared once.** The Rust descriptor, the form, the public inventory and the
   README are generated from `config.toml`. A built connector has one, a pending one has none.
3. **A rule may only refuse.** The contract (ADR 0018) judges first and its refusals stand. The
   rules run in the engine's sandbox (ADR 0005) and see the channels, recipients and settings of
   one binding; an error, or a refusal the folder does not declare, refuses the binding.
4. **Every refusal is worded and shown by a case.** The generator refuses a code without a case and
   without words in both languages, and a test runs every case.
5. **One form for every connector.** It knows none of them. The engine compiled to WebAssembly
   judges each change in the reader's browser, by the same function the gateway calls before it
   sends. The form asks only for the name of a secret, sends nothing and connects nothing.

## Consequences

- Adding a connector is adding a folder; no list and no template is edited.
- A value has at most 200 characters and a binding at most 64 channels or recipients, so the
  sandbox's limits are never what a person meets first.
- The rules are public: a reader sees them on the page together with the cases that test them.
- The seven connectors that hand over access, ownership or visibility (I0302) came in the old form
  in pull request #156; each now has its folder, and all of them share the setting `resource`.
- A connector that waits for signed bindings (ADR 0018) has a form like any other. Its verdict says
  that the configuration is complete and that a host still refuses to run it, because
  "the host would accept this" would be false.

## Alternatives

- **A form per connector.** Refused: thirty-one copies of one thing would differ within a month.
- **JSON Schema with a form library.** Refused: it cannot say "the same channel twice" in the
  reader's words, and it would be a second judge beside the engine.
- **Rules in Rust.** Kept for the contract itself. What belongs to one provider stands in its
  folder, where a person who does not write Rust can read it.
