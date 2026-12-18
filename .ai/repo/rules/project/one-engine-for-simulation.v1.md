---
id: project.one-engine-for-simulation
version: 1
kind: rule
title: "A simulation runs the engine itself, and nothing public has a real effect"
description: "Public simulations call gf-engine through gf-wasm on the versioned plan and scenario contracts; where a case has no engine scenario yet, the page shows an explicitly labelled walkthrough of the canonical fixture; no second rules engine in JavaScript."
statement: "A simulation on any public surface evaluates the versioned plan with gf-engine (through gf-wasm in the browser, gf-cli on the command line) and shows its trace; a walkthrough not driven by the engine is labelled `illustrated`; no public simulation can send a message, publish, release a credential or transfer a repository."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "the engine half is enforced by determinism tests (same plan, log and now give the same trace digest in CLI and WASM); the labelling half is checked by the atlas validator once issue I0009 lands"
---

# Rationale

The specification, section 13: "Do not independently implement a second, incompatible rules
engine in JavaScript merely to make a demonstration look functional." The owner's first
milestone: one scenario built in the editor, exported, reloaded and simulated with the same
result in the browser and the CLI.

# What a simulation shows

The current step, the evidence required, the time remaining, who may intervene, the events
observed, the unmet conditions, the eligible and the blocked effects, and the decision trace.
Branches where the model supports them: normal confirmation, trusted-person confirmation, late
response, forged or invalid response, unavailable channel, missing distributed agreement,
recovery after interruption.

# What a plan says before it runs

Above its Simulate button the editor says in plain sentences what the plan will do. The engine
composes them (`gf_model::describe`, `grand-finale.plan-in-words/v1`) from the typed plan, and
`grand-finale describe` prints the same ones: JavaScript and the registry hold words, never a
number, a name or a conclusion about the plan. `tests/e2e/words.spec.mjs` compares the two.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
