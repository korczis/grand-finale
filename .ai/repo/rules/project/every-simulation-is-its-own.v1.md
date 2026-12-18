---
id: project.every-simulation-is-its-own
version: 1
kind: rule
title: Every simulation draws its own flowchart, whole, and no page repeats another page's diagram
description: A simulation, a scenario, a lesson and a guide page draw the flowchart of the run they play, derived from the engine's trace by xtask/src/runs.rs; the graph of a plan, which many runs share, appears only on the pages whose subject is the plan. The generator refuses two runs that would draw the same picture and a page that repeats another page's diagram, and the browser suite walks every simulation page.
statement: A change that adds or shows a run draws gen/graph/run-<scenario>.<lang>.json and never the graph of its plan; cargo xtask gen refuses two runs with the same picture, a diagram two pages share and a plan graph outside the pages about the plan, and tests/e2e/runs.spec.mjs opens every simulation of the sitemap and refuses a missing part, a drawing that does not fit its box, text below 0.85 scale on a desktop and a current step that is off the screen.
status: active
class: blocking
depends_on: [project.graphs-are-responsive@1, project.one-engine-for-simulation@1]
tags: [site, visualisation, simulation]

x-majordomus:
  reviewed_because: the decision is the repository's own gates (cargo xtask gen --check and tests/e2e/runs.spec.mjs), run by the Pages workflow before deploy; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner on 2026-12-18, verbatim: "ujisti si, ze kazda "simulace" je unikatni, ma vlastni
flowchart, ted mame bug a vse smeruje na jednu simulaci, jeste spatne embedded a to je useless",
"toto se nikdy nemelo stat, .ai + testy tomu mely predejit", and before it "ja mam pocit, ze vsude
se opakuje jeden flowchart a pritom by mel byt at least one page specific".

Read on production that day (24fcad8): nine of the twelve simulation pages and all ten feature
pages embedded one file, the graph of the reference plan, cropped after three nodes by a 560 px
box. Every gate was green. The existing rules asked that a graph fits, is derived and has a text
version; none asked whose graph it is. A test that checked "the graph marks this run's path"
passed on twelve copies of one picture.

# Required behaviour

1. **The run, not the plan.** `xtask/src/runs.rs` derives a run's flowchart from its trace: one
   node per decision in the order it was made, each piece of evidence entering the decision it was
   weighed in, with who sent it and why it was refused. Nothing is typed per scenario.
   A question and what came of it are two nodes with the answers between them, each way in carries
   the time it was reached, and the panel names a step by the node it stands on. A record that
   contradicts another is drawn as a contradiction, never as a refusal that changes nothing.
2. **The plan where the plan is the subject**: how it works, the editor and the paper.
   The page walked with the reader's own keys draws its plan too: no run exists before the reader
   signs, and the drawing marks the place the reader has reached. No other page draws that plan as
   its own diagram.
3. **One owner per diagram.** A scenario and its simulation are two views of one run and share its
   flowchart; a lesson or a guide page may play several runs. Any other repetition is refused, and
   two lessons may not play the same set of runs.
4. **Embedded whole.** On a desktop the box takes the drawing's height; the page brings the current
   step on the screen and the controls stay in reach. On a phone the box is about half the screen
   and follows the step.
5. **The step says what has happened.** The graph marks the parts up to the current step; the
   future stays readable.

# Enforcement

- The tests of `xtask/src/runs.rs` over every fixture: no answer stands before its question, no
  pause before the rounds that failed. An independent review found both on 2026-12-18, after the
  pictures had already been unique: a unique picture can still tell the run wrong.
- `cargo xtask gen` (`runs::problems`, `runs::repeated`), before anything is written, with a test
  for each refusal.
- `tests/e2e/runs.spec.mjs`, `views.spec.mjs` and `academy.spec.mjs` over every page of the sitemap.

# Exceptions

None. A page that has nothing of its own to draw has no diagram.
