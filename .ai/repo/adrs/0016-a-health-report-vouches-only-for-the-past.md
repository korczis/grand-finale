---
schema: adr/v1
id: adr-0016
kind: adr
title: "A health report vouches only for the time before it was received"
status: accepted
date: 2026-12-18
tags:
  - engine
provenance:
  origin: authored
---

# 16. A health report vouches only for the time before it was received

- **Status:** accepted. The owner approved the repair on 2026-12-18 (`owner-answers-2026-12-18.md`,
  "A health report that promises the future").
- **Date:** 2026-12-18
- **Scope:** `crates/gf-engine/src/eval.rs` (the window), `crates/gf-engine/src/sim.rs`,
  `formal/GrandFinale`. It narrows "verified silence" of ADR 0008.

## Context

A window counts silence only on channels reported healthy and complete for all of it. The engine
took such a report at its word even when it spoke about time that had not passed: reports received
on day 0 for days 0 to 7, and nothing after them, gave `window.elapsed_healthy` and the friends were
asked. The same monitor reporting honestly up to day 3 and then dying gave
`window.unknown_observation` and a pause (I0204). So a promise was worth more than an observation,
and a dead monitor turned silence into verified silence.

## Decision

1. **A report counts up to its receive time.** A healthy and complete report covers
   `[from, min(to, received at))`. A report of anything else still disqualifies its channel, whatever
   time it speaks about: a warning is believed, a promise is not.
2. **The window waits for true reports.** A report on the whole window cannot arrive before the window
   ends. The window therefore decides at the first log entry, from its end on, by which every
   challenged channel is accounted for (covered, or reported otherwise). At the latest it decides one
   hour after its end (`HEALTH_SETTLE`), on what it has.
3. **It waits for every challenged channel**, not only for `min_healthy_channels` of them. A channel
   that never reports costs that hour in each cycle. Deciding earlier would leave out a report of an
   outage that was on its way.
4. **The principal can still stop it in that hour.** A signed stand-down or a late answer ends the
   cycle, as it does later in the cycle. An answer after the window's end is late and never
   `confirmed`: the deadline the principal was told does not move.
5. **The decision carries the instant it was made.** The friends' time, the rounds and the hold count
   from it, so nobody loses time to the wait.
6. **A monitor must report at the window's end, or at least every hour.** One with a slower rhythm
   leaves the last stretch unproven, so the window is `unknown`. The trace names each channel without
   a report and the moment its reports stop.
   The same report said again later is read again: it vouches for more.
7. **A window that fills the period is reported.** The hour can push the close past the next slot, and
   that cycle is skipped. The validator warns (`window_fills_the_period`); it does not refuse, so
   plans already signed stay valid.
8. **The log's order decides ties.** The decision reads entries in the order of the log, so a longer
   log never changes a decision already made.

The plan contract, the digest of a plan and every signed statement stay as they are.

## Alternatives rejected

- **Refuse a report about the future.** A monitor with a fast clock would lose a whole report over a
  second. Cutting it keeps what it truly saw.
- **Decide at the window's end on reports received before it.** No true report can cover the last
  moment, so every window would be `unknown`.
- **Make the hour a field of the plan.** It would change the contract and every signed plan. One value
  for all plans is enough while every channel is simulated; a real monitor may need its own.

## Consequences

- The simulator hands in a healthy report at the end of the span it covers, split where a window ends
  earlier, so a plan with a shortened window still runs. An outage it reports at once. Of the 19 fixture
  scenarios four get a new trace digest (`automated-activity`, `channel-outage`,
  `forged-and-replayed`, `malformed-and-duplicates`); no outcome changes.
- Safety sessions do not read health reports and keep their digests.
- **Left open:** a true report of an outage that arrives after the window has decided does not stop
  the cycle. It did not before either. I0207 records it.

## Evidence

- `crates/gf-engine/tests/semantics.rs`: `a_report_vouches_for_no_moment_after_it_was_received`,
  `reports_in_pieces_must_leave_no_gap`, `the_window_waits_for_every_channel_and_at_most_an_hour`,
  `a_shorter_window_is_still_vouched_for_by_the_simulated_monitors`,
  `a_window_that_fills_the_period_is_reported`, `a_channel_without_reports_is_named_with_the_time_they_stop`,
  `the_same_report_said_again_after_the_window_counts`, `an_answer_while_the_reports_are_awaited_stands_the_cycle_down`,
  `every_scenario_with_verified_silence_has_reports_from_after_the_window`.
- `registry/exceptions.toml`: `contact-outage`, row `monitor-stops`.
- `formal/GrandFinale/GrandFinale/Health.lean`: `healthy_report` proves that a verified channel has a
  report received when the window was over; INV-003 states it.
