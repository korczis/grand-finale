---
id: project.honest-status
version: 2
kind: rule
title: "Every capability carries its true status, and nothing is fabricated"
description: "Seven status labels (proposed, illustrated, documented, simulated, implemented, integration-tested, operationally verified) on every feature, connector, integration, application and simulation; no testimonial, count, audit, certification, provider or execution that did not happen."
statement: "A page, README or record states a capability at the status its evidence supports, using exactly one of proposed, illustrated, documented, simulated, implemented, integration-tested, operationally verified. A status the engine registry can derive (a connector: synthetic adapter is simulated, inert adapter is documented, no adapter is proposed) is derived, and a typed status above the derived one is refused. Testimonials, customer counts, security audits, certifications, supported providers, production executions, compliance guarantees and integrations are never claimed without evidence."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "status labels will be checked mechanically by the atlas validator (issue I0009); until it lands a reviewer judges each claim against the code"
---

# Rationale

Grand Finale handles exceptionally sensitive material; trust is the product. The specification:
"Never describe unimplemented security mechanisms as operational" and "Clearly distinguish
supported capabilities from the product roadmap." This release runs only simulated carriers, so
every effect on every public surface is `simulated` or lower.

# The seven labels

| Label | Means |
|---|---|
| proposed | Designed in words, nothing built. |
| illustrated | A walkthrough or picture, not driven by the engine. |
| documented | Its contract is written and registered (an inert adapter that declares what it would need and refuses to be constructed), nothing runs. |
| simulated | Driven by gf-engine on synthetic data; no real effect possible. |
| implemented | Real code paths exist and are tested; not yet run in production. |
| integration-tested | Run end to end against the real external service in a test environment. |
| operationally verified | Run in production and checked by evidence. |

# Version 2

Version 1 had five labels. The connector-atlas order of 2026-12-17 asks for six (proposed,
documented, simulated, implemented, integration-tested, operationally verified); version 2 is the
union of both sets, seven labels, ordered by the evidence each needs. The site generator and the
status badge read the same seven.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
