# Scheduling and Escalation: cycles, windows, misses and asking friends

A plan is the graph of **one cycle**. The schedule repeats it; nothing else does. This page
follows one cycle from the moment it is due to its close, and shows where a missed check-in
leads: to escalation, never to a conclusion about the person.

> **Landing note.** Written from `crates/gf-engine/src/eval.rs` and `crates/gf-model/src/time.rs`,
> which land with PR #1 (`feat/engine-simulator`). Time in the engine is virtual: it never reads
> a wall clock. Every instant comes from the plan, the evidence log or the caller's `now`.

## Status

| Part | Status |
|---|---|
| Schedule, windows, miss counter, escalation, grace bounds | implemented |
| Challenges and escalation notices | simulated (intents `simulated_challenge`, `simulated_escalation_notice`) |
| A scheduler that runs the engine on a real clock | proposed |

## The cycle

```mermaid
sequenceDiagram
  participant E as Engine
  participant P as Principal (simulated)
  participant M as Channel monitors (simulated)
  participant F as Friends (simulated)
  E->>P: challenge (cycle k, fresh nonce) on each channel
  M-->>E: channel_health reports for the window
  alt deliberate reply inside the window
    P-->>E: response
    E->>E: window: confirmed, cycle closes confirmed
  else window ends, channels verified healthy
    E->>E: window: elapsed, then the branch policy
    E->>F: escalation request until the grace ends
    F-->>E: signed attestations
    E->>E: contact closes the cycle; otherwise quorum
  else window ends, health not verified
    E->>E: window: unknown, safe pause
  end
```

## When a cycle is due

The `schedule` node declares `every` (1 day to 365 days) and `first` (an instant). Cycle *k* is
due at `first + k * every`. If a cycle closes after the next slot has passed (a long escalation,
for example), the next cycle opens at the first slot that is not before the close. The engine
evaluates at most 520 cycles in one call; beyond that the trace pauses and asks for the log to be
split.

## The window

The `challenge` node issues a fresh challenge on its channels and records the intent
`simulated_challenge`. The `window` node that follows waits `duration` (1 hour to 90 days).

| Outcome | When | Rule id |
|---|---|---|
| `confirmed` | `required_confirmations` deliberate responses on distinct channels | `window.confirmed` |
| `elapsed` | no confirmation, and at least `min_healthy_channels` channels verified healthy and complete for the whole window | `window.elapsed_healthy` |
| `unknown` | no confirmation, and fewer channels verified | `window.unknown_observation` |

While the window is open and `now` is before its end, the trace status is `awaiting` with the
window's end as the next deadline. What counts as a response and as verified health is on
[[Evidence and Trust]].

## The miss counter

`complete` closes a cycle as `confirmed` or `missed`. `confirmed` resets the count of consecutive
missed cycles, `missed` increments it, and a stand-down resets it. A `branch` policy reads the
count as `ctx.missed_cycles`; that is how the cautious fixture policy waits for a second miss
before escalating.

## The branch

After a verified `elapsed` window, the reference plan asks a Rhai policy for a route:
`escalate`, `recheck` (close the cycle as missed and check again next cycle) or `review` (pause
for a human). Any failure or undeclared route is `unknown`. See [[Rhai Policy Cookbook]].

## Escalation to friends

The `attestation` node asks the registered friends to attest, records the intent
`simulated_escalation_notice` and the rule `attestation.escalated`, and waits for the grace
period.

- **Grace.** `duration` is the default. A `grace` policy may propose another length in hours; the
  host accepts it only within `min_grace..max_grace` (each 1 hour to 30 days).
- **Contact.** If `contact_threshold` friends attest that they reached the principal
  deliberately, the outcome is `contact` and the cycle closes as confirmed
  (`attestation.contact_confirmed`).
- **Collected.** When the grace period ends without that, the outcome is `collected`
  (`attestation.collected`) and the `quorum` node counts distinct friends attesting
  `no_contact` against its threshold, which a `raise` policy may only increase.
- **A late reply from the principal** during escalation still stands the cycle down
  (`evidence.accepted.late_confirmation`).

| Quorum outcome | Rule id | Next in the reference plan |
|---|---|---|
| `met` | `quorum.met` | the `release` action (see [[Release and Recovery]]) |
| `unmet` | `quorum.unmet` | `review` (pause); a missing quorum never authorizes |
| `unknown` | `quorum.conflict` or a policy failure | `review` (pause) |

## Pauses

A `pause` node stops the plan until the principal authorizes a new revision. An `unknown`
outcome without a declared edge pauses as well (`pause.implicit_unknown`). A paused trace has
the status `paused` and a reason; nothing after it runs.

## The reference plan in numbers

`fixtures/plans/journalist.plan.json`: a cycle every 14 days from `2027-01-04T09:00:00Z`, a
7-day window on e-mail, SMS and a signed Git response with 1 confirmation required and 2 channels
that must be verified healthy, friends Ana, Ben and Cyril (synthetic) with a 3-day default grace
(the escalate policy proposes 72 hours, bounds 1 to 7 days) and a contact threshold of 1, a
quorum of 2 of 3, and a release behind 2 of 3 coordinators, a 1-day acknowledgment window,
2 rounds and a 24-hour hold.

## Scenarios that exercise it

`timely-confirmation`, `friend-confirms-contact`, `late-confirmation`, `channel-outage`,
`cautious-policy`, `automated-activity`. Simulate them on the site at
<https://korczis.github.io/grand-finale/en/simulate/> (PR #2) or with `grand-finale simulate`
([[Quick Start]]).

## Related

[[Plan Schema]] · [[Evidence and Trust]] ·
[Regular check-ins](https://korczis.github.io/grand-finale/en/features/regular-check-ins/) ·
[Escalation and grace](https://korczis.github.io/grand-finale/en/features/escalation-and-grace/)
