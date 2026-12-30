---
id: project.landing-is-dense-and-live
version: 1
kind: rule
title: "The landing is dense, derived, interactive and live"
description: "Every story card of the home page shows its run's steps, span, cycles and rules, as its scenario page has them, with one mark per step that opens that step of the flow; an outcome filter keeps its state in the address; the steps from check-in to decision drive the timeline chart; a live band counts the build's age and notices a newer deploy; section cards count their entries; and a card and the section of stories stay under a height bound at 390 and 1440 px."
statement: "The home page is published only when, in every language: each [data-persona] card holds one [data-run] whose data-run-steps, data-run-span, data-run-cycles and data-run-rules are set, are shown to the reader and equal the scenario page its marks lead to (as many [data-step] rows and distinct rules, the same span); its [data-run-strip] holds one link with view=flow per step; the [data-outcome-filter] buttons split the stories so that each is in exactly one outcome, mark the chosen one with aria-pressed, write it into the address and read it back after a reload; choosing a step of [data-how-steps] makes it the one current step, and any step chosen on the chart opens the one it belongs to; [data-live-ago] changes as time passes and [data-live-newer] appears when build.json names a later build of another commit; every section card's [data-card-count] equals the entries its page lists; [data-story-more] opens more of a story in place; no card is taller and the section #stories no longer than the bounds in tests/e2e/landing-dense.spec.mjs, and the page never scrolls sideways."
status: active
class: blocking
depends_on: [project.every-heading-and-card-leads-to-its-page@1, project.a-run-is-one-timeline@1]
tags: [product, quality, ux]

x-majordomus:
  reviewed_because: "enforced by tests/e2e/landing-live.spec.mjs (the run facts, the outcome filter, the chain between the steps and the chart, play, the live band; js/gf-home.js in the coverage gate) and tests/e2e/landing-dense.spec.mjs (every count compared with the page it comes from, the story card opening more in place, the height bounds) in the e2e suite CI runs before the deploy, in both languages"
---

# Rationale

The owner wrote on 2026-12-19 about https://korczis.github.io/grand-finale/: "rozvin kazdou kartu -
vice informaci, prite mi to moc vzdusny/roztahany, malo dense, maalo interaktivni, amoo realtime",
and asked for it to be enforced for the future. Measured on production at 974ff4f6: a card of the
story grid was 645 px tall at 1440 px, most of it the space of its picture, and it told a
paragraph of the story and two links. The section of stories took 4381 px on a desktop and
10507 px on a phone, and no card said how its run goes or ends.

A card that shows the shape of its run (how many steps, how long, how many cycles and rules, how
it ends) lets a reader choose the story close to their own before opening it. Each mark of the
strip leads to that step of the flow, so the card is an entry into the simulation, not a teaser.

The numbers are derived from the engine's run of the scenario, never typed into the template, and
the test compares them with the scenario page itself, so a card cannot drift from its story.

The height bounds are the one typed policy value: a ceiling under the measured values above, kept
in one place in the test with their source. A change that needs more height says why in the same
change that raises them.

# Source

The owner's message of 2026-12-19, sent to the sessions working on grand-finale and masscan.
