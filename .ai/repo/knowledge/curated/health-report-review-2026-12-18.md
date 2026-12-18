---
schema: knowledge/v1
id: health-report-review-2026-12-18
kind: knowledge
class: fact
title: "Independent review of the health-report repair (I0204, 2026-12-18)"
description: "Another session attacked the repair that lets a health report vouch only for the past: the engine rule held under 2,400 random logs, but a window shortened in the editor paused every plan; what was accepted, repaired and left open."
status: verified
epistemics: observed
date: 2026-12-18
tags: [review, engine, channel-health, simulation]
route: project
provenance:
  origin: authored
---

# Review of the health-report repair (I0204, pull request 108)

Reviewer: the session that found the gap (`84767`). It ran its own scripts against a build of the
branch and the build before it, and edited nothing. The author repeated its edit, speed and random-log
runs on the repaired build.

| Finding | What was wrong | Decision and repair | Held by |
|---|---|---|---|
| 1, blocker | The simulated monitor reported at the end of a fixed span, so a window shortened in the editor (`silent-release`, 7 to 6 days) got no report in time and paused | accepted: the simulator splits a healthy report where a window ends | `a_shorter_window_is_still_vouched_for_by_the_simulated_monitors` |
| 2 | A window as long as the period lost every second challenge once a report came a minute late | accepted: the validator warns `window_fills_the_period`; a refusal would break plans already signed | `a_window_that_fills_the_period_is_reported` |
| 3 | The decision read the whole log again for each entry of the hour: 20,000 reports took 53.5 s | accepted: each entry is read once; the same log took 0.25 s, as before the repair | measured, no test on time |
| 4 | A monitor that reports every 6 hours never verifies a window, and nothing said so | accepted: ADR 0016 and Evidence-and-Trust state the rhythm; the trace names the channel and the moment its reports stop | `a_channel_without_reports_is_named_with_the_time_they_stop` |
| 5 | An SOS received in the waiting hour leaves no line in the trace | accepted as a sentence in Evidence-and-Trust; the engine did not read it before either | not held |
| 6 | Older: a round that fails early writes the next round with its future time | the reviewer records it as I0210; the outcome is safe | not held |
| 7, second round | A report repeated word for word after the window was dropped as a duplicate of the one said too early, so an honest monitor with a fast clock ended as `unknown` | accepted: a health report is never counted, so every copy is read, as a stand-down is | `the_same_report_said_again_after_the_window_counts` |

In the second round the reviewer ran 2,400 new random logs and 600 random edits of ten scenarios
(window, period, spans, an added stand-down or answer) against the engine before the repair. Nothing
else differed but finding 6, and the documented hour when a channel is never accounted for.

Deferred before the review and accepted by the reviewer: a true outage report that arrives after the
decision does not stop the cycle (I0207).

Not attacked here: a stand-down during the hold (no random log reached a release). The reviewer's
branch widens `a_stand_down_at_any_hour_before_the_hold_ends_prevents_the_release` to every fixture that
ends in an effect; it runs on this engine once that branch is on top of it.
