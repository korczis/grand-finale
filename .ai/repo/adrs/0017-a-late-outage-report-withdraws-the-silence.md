---
schema: adr/v1
id: adr-0017
kind: adr
title: "A late report of an outage withdraws the silence it disproves"
status: accepted
date: 2026-12-18
tags:
  - engine
provenance:
  origin: authored
---

# 17. A late report of an outage withdraws the silence it disproves

- **Status:** accepted. Decided while implementing I0207 under the owner's mission of 2026-12-18; the
  owner was not asked about it separately. It can only stop a cycle, never start one.
- **Date:** 2026-12-18
- **Scope:** `crates/gf-engine/src/eval.rs` (everything after a window's decision),
  `crates/gf-engine/src/sim.rs` (a report received late), `formal/GrandFinale`. It closes what
  ADR 0016 left open.

## Context

A window decides once, on the reports it has (ADR 0016). A true report that a counted channel was down
in that window could arrive while the friends were asked, while the servers agreed or during the hold,
and nothing read it. So the order in which two true reports arrived could decide whether something was
handed over, although the plan already held the proof that the silence was never verified.

## Decision

1. **A passed window keeps what it stands on:** the channels that were verified, their span, and how
   many the plan needs (`min_healthy_channels`).
2. **Every later report is read until the effect.** One that says such a channel was not healthy, or not
   seen completely, in that span takes the channel away (`evidence.accepted.late_outage`).
3. **When fewer channels remain than the plan needs, the cycle pauses** at the receive time of that
   report (`pause.silence_withdrawn`), like a window that ends `unknown`. While enough remain, the
   cycle goes on and the trace shows the report.
4. **The end of the hold is still in time.** A report received at the very instant the hold ends stops
   the effect, as a stand-down does.
5. **After the effect it is only recorded** (`evidence.late_outage.after_effect`). History is not
   rewritten.
6. **The first stop in the log wins.** If a stand-down comes first, the cycle is cancelled; if the
   report comes first, it is paused.
7. **A later window still listens.** When the plan asks a second time, a report about the first window is
   noted at once and acts when the second window ends without an answer, so the principal can still
   answer or call for help.
8. **An SOS is not stopped.** It stands on no silence.
9. **A correction gives nothing back.** A monitor that reports an outage and then takes it back leaves
   the channel uncounted, as inside the window. Nobody can tell which of the two reports is the mistake,
   and a pause can be undone by a new revision, an effect cannot.

## What a longer log may change

This is the sentence to test. Take a log and a longer one that begins with it.

- **No event dated before the first new entry changes**, and no effect already taken is undone.
- **From the first new entry on, the end of an undecided cycle may change**: a cycle that waited, or that
  would have reached its effect, may be paused.

One older fault breaks the first point and is not repaired here: a round that fails early writes the next
one with its future time (I0210).

## Alternatives rejected

- **Decide the window again.** The friends would have been asked on a decision the trace no longer holds.
- **Return to the friends with the remaining channels.** A silence that was not verified proves nothing,
  whatever the friends say about it.
- **Follow the window's `unknown` edge.** The cycle stands at another step by then; its path would claim
  a step it never took.

## Consequences

- A monitor can stop a plan until the effect, not only until the end of the window. Inside the window it
  always could. The trace names the channel, the window and the report.
- A scenario may say when a report is received: `received`, measured from the opening of the cycle.
  Without it the simulated monitors report as before.
- No fixture scenario changes its trace.

## Evidence

- `crates/gf-engine/tests/semantics.rs`:
  `an_outage_reported_at_any_hour_before_the_effect_pauses_the_cycle`,
  `an_outage_reported_after_the_effect_is_recorded_and_changes_nothing`,
  `a_monitor_that_takes_its_warning_back_gives_the_silence_nothing`,
  `only_an_outage_of_a_counted_channel_during_the_window_counts`,
  `a_later_window_reads_an_outage_in_an_earlier_one_and_still_listens`.
- `registry/exceptions.toml`: `contact-outage`, rows `outage-said-late` (the friends, the rounds, the
  hold) and `outage-said-after`.
- `formal/GrandFinale/GrandFinale/Run.lean`: `runCycle_effected_silence` proves that an effect stands on
  silence no entry received by then contradicts; INV-003 (4) states it, and `Witnesses.lean` runs the
  late report among the friends, in a round, in the hold, at its very end and after the effect.
