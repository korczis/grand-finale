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
10. **A counted miss stands on its silence too.** A plan may act on the second miss in a row. The windows
    of the missed cycles right before the current one are therefore kept with the count, and a
    confirmation or a stand-down ends both. A report about such a window that arrives after its cycle
    closed is noted when it is received; as in 7, it acts when the current window ends without an answer,
    or at once when that window has already passed. One true report thus leads to the same end whether it
    came before its cycle closed or after it.

## What a longer log may change

This is the sentence to test. Take a log and a longer one that begins with it.

- **No event dated before the first new entry changes**, and no effect already taken is undone.
- **From the first new entry on, the end of an undecided cycle may change**: a cycle that waited, or that
  would have reached its effect, may be paused.

The second half needs the last second of the hold to be over: that second still takes a stand-down or an
outage, so an evaluation gives the effect only from the next one on (I0213). Until then it waits and names
that next second as its deadline.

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
- A monitor that reports `healthy` with `complete: false` takes its channel away as an outage does, also
  after a complete healthy report. It says that something may not have been delivered, and the window
  reads the same pair in the same way. A monitor should report spans it has finished, not a running one.
- A scenario that asks for a report before it can be true is told so (`unmaterialized`); the simulator no
  longer moves the report to a later time in silence.
- No fixture scenario changes its trace.

## Evidence

- `crates/gf-engine/tests/semantics.rs`:
  `an_outage_reported_at_any_hour_before_the_effect_pauses_the_cycle`,
  `an_outage_reported_after_the_effect_is_recorded_and_changes_nothing`,
  `a_monitor_that_takes_its_warning_back_gives_the_silence_nothing`,
  `only_an_outage_of_a_counted_channel_during_the_window_counts`,
  `a_later_window_reads_an_outage_in_an_earlier_one_and_still_listens`,
  `a_miss_that_was_an_outage_never_counts_towards_a_release`,
  `an_answer_forgives_a_miss_that_was_an_outage`,
  `a_report_cannot_be_received_before_it_is_true`,
  `an_effect_once_given_is_not_taken_back_by_a_later_entry`,
  `a_host_that_wakes_at_the_named_deadline_reaches_the_effect`.
- Point 10 and the two consequences before the last come from the review of #110, which ran 6,000 random
  logs against the engine and found the miss that still counted.
- `registry/exceptions.toml`: `contact-outage`, rows `outage-said-late` (the friends, the rounds, the
  hold) and `outage-said-after`.
- `formal/GrandFinale/GrandFinale/Run.lean`: `runCycle_effected_silence` proves that an effect stands on
  silence no entry received by then contradicts; INV-003 (4) states it, and `Witnesses.lean` runs the
  late report among the friends, in a round, in the hold, at its very end and after the effect, and the
  late report about a missed cycle before.
