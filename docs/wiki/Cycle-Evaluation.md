# Cycle Evaluation: how evaluate(plan, log, now) decides a cycle, node by node

`gf_engine::eval::evaluate(plan, log, now) -> Trace` is a pure function: no wall clock, no
randomness, no I/O. It validates the plan, refuses to run an invalid or unauthorized one, ingests
the log, then replays every cycle from the schedule's `first` instant up to `now`, walking the
plan's graph node by node. A plan is the graph of **one cycle**; the schedule repeats it. A
missed check-in leads to escalation, never to a conclusion about the person.

> **Source.** `crates/gf-engine/src/eval.rs` and `crates/gf-model/src/time.rs`. Time in the engine
> is virtual: it never reads a wall clock. Every instant comes from the plan, the evidence log or
> the caller's `now`.
> The reader's version: [What you declare, what is inferred and what the runtime enforces](https://ifever.dev/en/architecture/plan-model/) in Mechanisms and principles.

## The evaluation loop

1. **Plan.** An invalid plan gives the status `invalid` (`plan.invalid`); a revision whose
   authorization is missing or invalid gives `paused` (`plan.unauthorized`). The plan's policies
   are loaded once per call.
2. **Ingestion.** Reading stops at the first entry received after `now`; bad times, wrong
   positions and non-monotonic receive times are refused, and a repeat that no step can need is
   dropped. Which copy of a signed statement counts is decided by the step that reads it (see
   [[Evidence and Trust]]).
3. **Cycles.** For cycle *k* opening at or before `now`, the engine walks from the schedule node,
   taking the edge for each node's outcome, until the cycle ends:

| Cycle end | Cycle result | Trace status if it is the last |
|---|---|---|
| a node is still waiting and its deadline is after `now` | `pending` | `awaiting`, with `next_deadline` |
| a `complete` node | `confirmed` or `missed` | the next cycle is evaluated |
| a stand-down | `cancelled` (`cycle.stood_down`), the miss counter resets | the next cycle is evaluated |
| the cycle pauses | `paused` | `paused`, with the node and the reason |
| an action's effect | `effected` | `effected`: the plan ends |

4. **Trace.** Events are sorted by time (ties keep the order they were emitted in), and the
   trace digest is SHA-256 over GF-CJ1 of the trace. The trace lists the cycles with their paths and deadlines, every
   event with its rule id, the intents and the requests the simulated parties answer.

When the next cycle opens after `now`, the status is `awaiting` with that opening as the deadline.
At most 520 cycles (`MAX_CYCLES`) are evaluated in one call; past that the status is `paused`
with the reason "split the log".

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
  alt deliberate reply inside the window
    P-->>E: response
    E->>E: window: confirmed, cycle closes confirmed
  else window ends, channels verified healthy
    M-->>E: channel_health reports on the whole window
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
for example), the next cycle opens at the first slot that is not before the close.

## The window

The `challenge` node issues a fresh challenge on its channels and records the intent
`simulated_challenge`. The `window` node that follows waits `duration` (1 hour to 90 days).

| Outcome | When | Rule id |
|---|---|---|
| `confirmed` | `required_confirmations` deliberate responses on distinct channels | `window.confirmed` |
| `elapsed` | no confirmation, and at least `min_healthy_channels` channels verified healthy and complete for the whole window | `window.elapsed_healthy` |
| `unknown` | no confirmation, and fewer channels verified | `window.unknown_observation` |

While the window is open and `now` is before its end, the trace status is `awaiting` with the
window's end as the next deadline. A window that ended without a confirmation waits for the channel
monitors' reports, at the latest one hour after its end; the next deadline is then that hour. If the
next slot passes meanwhile, the next cycle opens at the first slot that is not before the close, as
above. With a window as long as the period that can skip every second cycle, and the principal is then
asked half as often; the validator warns (`window_fills_the_period`). After `elapsed`, a report of an
outage in that window can still pause the cycle until the effect (`pause.silence_withdrawn`). What counts as a response and as verified health is on
[[Evidence and Trust]].

## The miss counter

`complete` closes a cycle as `confirmed` or `missed`. `confirmed` resets the count of consecutive
missed cycles, `missed` increments it, and a stand-down resets it. The windows of the counted cycles are
kept with the count: when a later report shows that one of them was an outage, the plan pauses
(`pause.silence_withdrawn`) once the current window ends without an answer. A `branch` policy reads the
count as `ctx.missed_cycles`; that is how the cautious fixture policy waits for a second miss
before escalating.

## The branch

After a verified `elapsed` window, the reference plan asks a Rhai policy for a route:
`escalate`, `recheck` (close the cycle as missed and check again next cycle) or `review` (pause
for a human). Any failure or undeclared route is `unknown`. See [[Rhai Policy Sandbox]].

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
  (`evidence.accepted.late_confirmation`), when the principal's own key or code made it. A late
  reply made with a response key is refused (`evidence.rejected.response_key_cannot_stand_down`).

| Quorum outcome | Rule id | Next in the reference plan |
|---|---|---|
| `met` | `quorum.met` | the `release` action (see [[Actions and Recovery]]) |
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
`cautious-policy`, `automated-activity`. Run them with `grand-finale simulate`
([[Build and Verify]]) or in the browser at <https://ifever.dev/en/simulate/>.

## Related

[[Plan Schema]] · [[Evidence and Trust]] ·
[Unknown is not silence](https://ifever.dev/en/rules/unknown-is-not-silence/) ·
[Friends' quorum](https://ifever.dev/en/rules/friends-quorum/) ·
[Self-hosted check-in and escalation workflows](https://ifever.dev/en/architecture/self-hosted-check-ins/)
