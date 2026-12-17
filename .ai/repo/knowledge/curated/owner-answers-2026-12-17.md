---
schema: knowledge/v1
id: owner-answers-2026-12-17
kind: knowledge
class: fact
title: "Owner answers of 2026-12-17: licence and disk floor"
description: "The owner's answers, verbatim, to the two questions asked while bootstrapping Grand Finale: the licence (MIT) and how to build under the disk floor."
status: verified
epistemics: decided
date: 2026-12-17
tags: [licence, decision, owner]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-17

Asked through the question dialog in session 0c79eb9d-1937-449e-be67-a377694e6c2f; answered at
2026-12-17T21:09:14Z. Question and answer are quoted verbatim.

## Licence

- Question: "The mandate says to record the licence as pending unless you give one. AlgoGlyph and
  Majordomus are both MIT. Which licence should korczis/grand-finale carry?"
- Answer: "MIT (Recommended)"
- Consequence: the repository is MIT-licensed (LICENSE at the root, the README's licence line).

## Disk floor

- Question: "This Mac has 29 GiB free, which is under your 35 GiB build floor. Grand Finale needs
  Rust builds for native, WASM and tests, with a target dir of about 2 GiB. How should I build?"
- Answer: "Reclaim idle outputs (Recommended)"
- Consequence: idle build outputs (no open file, no live derive lock) were reclaimed before the
  first build; the floor itself was not lowered.
