---
id: project.stories-are-fictional-and-dignified
version: 1
kind: rule
title: "Stories are labelled fiction, told with dignity, and linked to their application"
description: "Every story has a fictional or explicitly authorized protagonist, is labelled as such, avoids sensationalism and death-only narratives, shows what works and what fails and where the guarantee ends, and links its application both ways."
statement: "A story is labelled fictional unless its protagonist authorized it; it never reads as a testimonial, never reveals a real identity, shows the failure path and the boundary of what Grand Finale guarantees, and links to its practical application, which links back."
status: active
class: blocking
depends_on: []
tags: [product, doctrine, atlas]

x-majordomus:
  reviewed_because: "a reviewer judges tone and dignity; the label and the two-way link are checked by the atlas validator once issue I0009 lands"
---

# Rationale

The specification, section 7: many important scenarios involve temporary unavailability,
communication problems, detention or medical incapacity, not death. Structured data never marks a
fictional story as a real-world testimonial or review.

# What every story carries

The protagonist and their situation, what matters to them and what they fear losing, what they
configure, what triggers the scenario, how the people involved respond, what happens when it
works, what happens when something goes wrong, and the exact boundary of the guarantee.

# Source

owner messages of 2026-12-17 in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e: the product vision ('Your decisions. Even when you can't make them.') and the specification 'GRAND FINALE - Complete Content Architecture, Use-Case Atlas & Human-Centered Website', with the order 'toto vse rozpadni do .ai/{rules,doctrines,adrs,knowledge,why,...}'.
