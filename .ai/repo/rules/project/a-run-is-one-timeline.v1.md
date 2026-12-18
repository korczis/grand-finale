---
id: project.a-run-is-one-timeline
version: 1
kind: rule
title: "The steps of a run are shown by one timeline component, grouped by moment, with nothing said twice"
description: "Every page that shows the steps of an engine run mounts site/templates/gf/parts/timeline.html: one entry per moment, the time between moments in words, the steps as rows, and a fact only where it changed; the engine's ids and exact times stand in one table for engineers (record_table.html)."
statement: "A page shows the steps of a run through parts/timeline.html from `ex.moments`, and the engine's own record through parts/record_table.html, never as a card per step or a second renderer; beside a graph only the current moment is open, a row is at most 72 px and a moment's heading at most 80 px at 1440 px, no fact repeats the moment before, and tests/e2e/timeline.spec.mjs refuses a build that breaks this on any simulation."
status: active
class: blocking
depends_on: [project.visual-stack@1, project.graphs-are-responsive@1, project.every-page-meets-the-bar@1]
tags: [site, timeline, information-architecture, components]
---

# Rationale

The owner, 2026-12-18, about /simulace/predani-digitalniho-archivu/?step=1#s1, verbatim: "proc jsou
ty karty tak obrovsky ... proc se nepouziva vic flowbite pro llm, proc neni lepsi timelien, proc to
neni kompoenntizovane? a .ai enforced? je to neprehledne / nesorozumitelne". Measured that day: 16
cards of 223 to 271 px took 4,116 px at 1440 px and 6,765 px on a phone. The 16 steps fall on 7
moments; 64 % of the time, waiting and intervention values repeated the card before.

# Required behaviour

1. **One entry per moment.** `record` in `xtask/src/cases.rs` groups the trace; a template never
   groups, sorts or words it.
2. **Silence is said.** The time between two moments stands on the line in words ("7 dní bez
   události"). It is not drawn to scale: an hour beside a week would be unreadable.
3. **Details on demand, two levels at most.** Beside a graph the current moment is open; its steps
   are rows, and the rule shows at the current step. Without JavaScript every moment is open.
4. **Nothing twice.** Who can intervene is said where it changed. What is awaited is not said: the
   next moment stands right below.
5. **A refusal is never hidden** by a closed moment, and two people who say the same are named.
6. **Anchors last.** Each step keeps `#sN`; a link to it opens the player on that step.
7. **The engine's words in one place**: exact times, rule ids and details in `record_table.html`.

# Basis

- Flowbite's timeline (semantic tokens) is the markup.
- MOJ Design System, Timeline: title, date and who acted on each item, details behind a link.
  <https://design-patterns.service.justice.gov.uk/components/timeline/>
- Nielsen Norman Group, Progressive Disclosure: the few important things first, at most two levels.
  <https://www.nngroup.com/articles/progressive-disclosure/>
- Primer, Timeline: chronological order, and a break says what it separates.
  <https://primer.style/components/timeline/accessibility/>
- Two independent readings of the page (another model and an information-architecture critique) and
  the session that owns the run graph came to the same form on 2026-12-18.
