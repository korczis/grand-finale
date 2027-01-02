---
id: project.timelines-are-one-component
version: 1
kind: rule
title: Every time axis is the one timeline chart, generic, themed, chained to its player and measured
description: A chart of events in time on the site is drawn only by the gfTimeline component (ECharts, js/gf-timeline.js, mounted by parts/timeline_chart.html) from data the generator writes, never as a generated picture; it follows light and dark, zooms and pans with its window in the URL, opens full screen, is chained to the player both ways, loads on use within its own byte budget, and its lines are all run by tests with a benchmark that bounds its speed.
statement: "A change that shows events on a time axis mounts site/templates/gf/parts/timeline_chart.html with the steps as the generator writes them (n, at, offset, node_kind, kind, kind_label, label), never an <img> or inlined SVG of a timeline, a second chart library or a per-page copy of the component; tests/e2e/timeline-chart.spec.mjs keeps one mark per step, the theme, the chain with the player, the URL window, full screen, the failure and retry and the benchmark (ready under 3 s after it is opened, 2,000 events painted under 1.5 s), tests/e2e/weight.spec.mjs keeps ECharts off every page without a timeline and under 250 KB compressed, and the coverage gate keeps gf-timeline.js at 100 % of its lines."
status: active
class: blocking
depends_on: [project.visual-stack@1, project.a-run-is-one-timeline@1, project.graphs-are-responsive@1]
tags: [site, timeline, visualisation, components, performance]

x-majordomus:
  reviewed_because: the decision is the repository's own gate (tests/e2e/timeline-chart.spec.mjs, tests/e2e/weight.spec.mjs and the coverage gate in tests/e2e/coverage.mjs), run by the Pages workflow before deploy; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner on 2026-12-19, about the timeline of /scenare/planovana-nepritomnost/, verbatim: "je
hnusna komponenta, neumime neco lepsiho pomoci knihoven jako p5.js ci d3.js chart.js whatever is
needed install, ale at je to komponenta, obecna, parametrizoana, respektuje light/dark, dase
chainovat / ovladat ... vse pokryj 100 % test coverage + benchmark + enforce for future". Measured
that day: the timeline was a generated SVG shown as an `<img>` (`xtask/src/svg.rs::timeline`),
light on the dark theme, with labels that shrank with the page, no zoom and no link to the
player beside it. The same picture was copied into the how page and the academy.

# Required behaviour

1. **One component, generic.** gfTimeline in `site/static/js/gf-timeline.js`, mounted by
   `site/templates/gf/parts/timeline_chart.html` (`tc_steps`, `tc_label`, `tc_run`). Its options name
   which field of an event is its id, time, lane, kind and label (`fields`), the colour token and
   symbol of each kind (`kinds`), the words file and prefix of the lane names, and the URL key of
   its window. A new page sets the three variables; it never copies the component.
2. **Derived.** It draws the steps `cargo xtask gen` writes for the page; no number, kind or lane
   is typed in a template. A lane is named from the words file (`nodename_*`).
3. **Meaning never by colour alone.** A kind has a colour token and a shape (circle, square,
   diamond); the step number stands on its mark; the tooltip says each step's label, kind and
   offset as text. Steps too close to part are one mark; when they are of several kinds the mark has
   a colour and shape of its own, and a hidden kind leaves before the steps are grouped. A step
   outside the window and one inside it are never one mark, so a zoom hides no step inside it.
   Events at one time, or one alone, stand in the middle; one function (`scale`) places every mark
   and the window alike.
   A mark is as wide as its label, and no mark touches another, a lane's name or the edge. The axis
   says the time since the first step in the words of the run's list ("+2d", "+10d1h"), never a bare
   number, which would read as a step.
   A run of several cycles marks where each opens with a line named in the page's language; where
   the names would touch, the word stands once beside the lanes and each line has its number, or
   nothing when even that has no room. One cycle has no mark (I0539).
4. **Theme.** Colours are read from the Flowbite tokens at paint time and painted again when the
   `html` class changes; reduced motion draws without animation.
5. **Controlled.** Zoom in, zoom out, whole run and full screen buttons (44 px), Ctrl/Cmd + wheel
   and a drag zoom and pan; the window is kept in the URL (`tl=20-60`) and a link opens it. Full
   screen holds the focus, and Escape leaves it and gives the focus back. Each kind of event has a
   button (`aria-pressed`, 44 px) that hides or shows it, so the keyboard has every control.
   Taken off the page, the chart leaves no listener, observer or drawing behind.
6. **Chained, to its own run only.** `tc_run` names the run (`sim/<scenario>.json`). It marks the
   step a `gf:step` of that run names, brings it into the window and says it in words; choosing a
   mark sends `gf:go` with that step and run, and `gf:timeline` for any other listener. A player of
   another run neither moves it nor is moved by it. Every method that
   changes it returns it (`el.__gfTimeline.show(list).mark(3).zoom(0.5)`).
7. **Loaded on use.** ECharts (the common build) is copied from `node_modules` by
   `scripts/site-build.mjs` and fetched when the figure nears the viewport; a timeline in a hidden
   view loads nothing. A failed load says so and offers a retry.
8. **Accessible.** The canvas is a labelled image; the run's text timeline (parts/timeline.html)
   stays on the page and carries every fact without JavaScript.

# Enforcement

`tests/e2e/timeline-chart.spec.mjs` (every requirement above, in both languages, plus the
benchmark), `tests/e2e/weight.spec.mjs` (no chart library where no timeline is drawn, its own
budget), the coverage gate (100 % of the lines of every script of the site, `gf-timeline.js` among
them). A generated timeline picture is gone from `xtask` and `site/static/gen/`; bringing one back fails this rule.
