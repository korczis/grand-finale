# Cycle Evaluation: how one cycle is decided

A plan says what should happen when its principal stops answering. This chapter describes the function that reads the plan and decides one cycle after another. It claims three things: the same input always gives the same decision, silence counts only when the channels were verified as working, and a doubt stops the plan instead of moving it on. Each claim is given its ground, and the last section says what none of them covers.

## Claim and ground {#claim-and-ground}

The function is `evaluate(plan, log, now)` in {{repo:crates/gf-engine/src/eval.rs|the engine's source}}, and three claims are made about it.

| Claim | Ground |
|---|---|
| The same plan, log and moment give the same trace, and a restart changes nothing. | Tests `evaluation_is_deterministic_and_replays_from_the_log` and `restart_replays_the_log_and_runs_each_effect_once` |
| Silence counts only on channels whose health was verified for the whole window. | Theorem `inv003_unknown_completeness_pauses` over the formal model, and the tests listed with it |
| A missed check-in never becomes a statement that somebody died. | Theorem `inv002_missed_checkin_never_asserts_death` over the formal model |

The design is a deterministic state machine that is replayed over an ordered log {{ref:schneider-1990}}. The state is never stored: it is computed from the log each time. That is why a restart needs no recovery procedure, and why anybody who holds the plan and the log can repeat a decision.

What the log cannot say matters as much. In a system without a bound on delays, silence alone does not tell a stopped participant from a slow one {{ref:fischer-1985}}. The engine therefore asks for a second kind of evidence, the health of the channels, and keeps `unknown` as an outcome of its own. The theorems are listed with their tests and gaps in {{repo:formal/invariants.toml|the register of invariants}}.

## The evaluation loop {#the-evaluation-loop}

One call goes through four steps, always from the beginning of the log.

1. **Plan.** An invalid plan ends with the status `invalid` (`plan.invalid`). A revision whose authorization is missing or invalid ends with `paused` (`plan.unauthorized`). The plan's policies are loaded once per call.
2. **Ingestion.** Reading stops at the first entry received after `now`. Entries with a bad time, a wrong position or a receive time that runs backwards are refused, and a repeat that no step can need is dropped. The step that reads a signed statement decides which of its copies counts ({{wiki:Evidence-and-Trust|Evidence and Trust}}).
3. **Cycles.** For each cycle that opens at or before `now`, the engine walks from the schedule node. At every node it takes the edge of the node's outcome, until the cycle ends in one of the ways below.
4. **Trace.** Events are sorted by time, and events of the same instant keep the order in which they were emitted. The trace lists the cycles with their paths and deadlines, every event with its rule id, the intents, and the requests that the simulated parties answer. Its digest is SHA-256 over the canonical JSON of the trace.

| How the cycle ends | Result of the cycle | Status of the trace if it is the last |
|---|---|---|
| A node still waits and its deadline is after `now` | `pending` | `awaiting`, with `next_deadline` |
| It reaches a `complete` node | `confirmed` or `missed` | the next cycle is evaluated |
| The principal stands it down | `cancelled` (`cycle.stood_down`) | the next cycle is evaluated |
| It pauses | `paused` | `paused`, with the node and the reason |
| An action has its effect | `effected` | `effected`: the plan ends |

When the next cycle opens after `now`, the status is `awaiting` with that opening as the deadline. One call evaluates at most {{n:max_cycles}} cycles. Past that the status is `paused` and the reason asks for the log to be split.

## Status {#status}

The parts of the evaluation are not equally far along, and nothing here runs in operation.

| Part | Status |
|---|---|
| Schedule, windows, the miss counter, escalation, bounds of the grace period | {{status:implemented}} |
| Challenges and escalation notices (the intents `simulated_challenge` and `simulated_escalation_notice`) | {{status:simulated}} |
| A scheduler that calls the engine by a real clock | {{status:proposed}} |

## The cycle {#the-cycle}

A plan is the graph of one cycle, and the schedule repeats it; no edge ever leads back. The figure draws the reference plan. The route a cycle takes through it depends on three questions, asked in this order: did the principal reply deliberately, were the channels verified as healthy, and did the friends reach the principal?

<!-- figure -->

## When a cycle is due {#when-a-cycle-is-due}

Cycle *k* is due at `first + k * every`, where the `schedule` node declares both values. A long escalation can close a cycle after the next slot has passed. The next cycle then opens at the first slot that is not before the close, so two cycles never run at once.

## The window {#the-window}

The window waits for a deliberate confirmation, and its end alone proves nothing. The `challenge` node first issues a fresh challenge on its channels. The `window` node then waits for its `duration` and ends in one of four ways.

| Outcome | When | Rule id |
|---|---|---|
| `confirmed` | As many deliberate responses on distinct channels as `required_confirmations` asks for | `window.confirmed` |
| `elapsed` | No confirmation, and at least `min_healthy_channels` channels verified as healthy and complete for the whole window | `window.elapsed_healthy` |
| `unknown` | No confirmation, and fewer channels verified | `window.unknown_observation` |
| `sos` | A valid signed call for help while the window is open, in a plan that has a route for it | `window.sos` |

A window that ended without a confirmation waits for the reports of the channel monitors, for {{n:health_settle_hours}} h at most. If the next slot passes meanwhile, the next cycle opens later, as described above. A window as long as the period can therefore skip every second cycle, and the principal is asked half as often; the validator warns about it (`window_fills_the_period`).

Verified silence can still be withdrawn. If a later report shows an outage inside the window, the plan pauses at any time before the effect (`pause.silence_withdrawn`). The rule is told without technical terms in {{rule:unknown-is-not-silence|Unknown is not silence}}.

## The miss counter {#the-miss-counter}

The engine counts consecutive missed cycles, so that a policy can wait for more than one. A cycle closed as `confirmed` or stood down resets the count, and a `missed` one adds to it. The windows of the counted cycles are kept with the count: when a later report shows that one of them was an outage, the plan pauses once the current window ends without an answer.

## The branch {#the-branch}

After verified silence the plan may ask a policy which way to go. The `branch` node of the reference plan offers three routes: `escalate` asks the friends, `recheck` closes the cycle as missed and tries again in the next one, and `review` pauses for a human. The policy reads the miss counter as `ctx.missed_cycles`. A failure of the policy, or a route the plan does not declare, is `unknown` ({{wiki:Rhai-Policy-Sandbox|Rhai Policy Sandbox}}).

## Escalation to friends {#escalation-to-friends}

Friends are asked whether they reached the principal, never whether the principal died. The `attestation` node records the request (`attestation.escalated`) and waits for the grace period.

- **Grace.** The node's `duration` is the default. A policy may propose another length in hours, and the host accepts it only between `min_grace` and `max_grace`.
- **Contact.** When as many friends as `contact_threshold` says attest that they reached the principal, the cycle closes as confirmed (`attestation.contact_confirmed`).
- **Collected.** When the grace period ends without that (`attestation.collected`), the `quorum` node counts the distinct friends who attest `no_contact`. A policy may raise its threshold and never lower it.
- **A late reply.** The principal can still stand the cycle down during the escalation (`evidence.accepted.late_confirmation`), with their own key or code. A reply made with a response key does not suffice (`evidence.rejected.response_key_cannot_stand_down`).

| Outcome of the quorum | Rule id | What follows in the reference plan |
|---|---|---|
| `met` | `quorum.met` | the release, behind the agreement of the coordinators and a hold ({{wiki:Actions-and-Recovery|Actions and Recovery}}) |
| `unmet` | `quorum.unmet` | a pause: a missing quorum never authorizes anything |
| `unknown` | `quorum.conflict`, or a failure of the policy | a pause |

## Pauses {#pauses}

A pause ends the plan's own movement until the principal authorizes a new revision. A `pause` node causes it on purpose. An `unknown` outcome for which the plan declares no edge causes it as well (`pause.implicit_unknown`), so a doubt nobody thought of cannot lead to an effect. A paused trace carries its reason, and nothing after it runs.

## The reference plan in numbers {#the-reference-plan-in-numbers}

The table is read from the plan the figure draws, {{repo:fixtures/plans/journalist.plan.json|a synthetic journalist's plan}}. The people in it are invented.

{{table:plan}}

## Scenarios that exercise it {#scenarios-that-exercise-it}

Every row is a run of the engine made when this page was built, and its name leads to where it can be played. The digest identifies the whole trace: a change of any event changes it.

{{table:results}}

The same runs can be repeated on the command line; {{wiki:Build-and-Verify|Build and Verify}} gives the commands.

## Limits {#limits}

The claims above hold for the evaluation and for what it is given; four things lie outside them.

- **The health reports are trusted.** They play the part of a failure detector, which may be wrong {{ref:chandra-1996}}. A monitor that reports a dead channel as healthy turns an outage into verified silence. Asking for more than one healthy channel only means that more than one such mistake is needed.
- **Verified silence is about channels, not about a person.** It says that a reply would have arrived. It does not say why none came.
- **The theorems are about a model.** The formal model restates the engine by hand. Tests tie the two together; nothing proves that the Rust code equals the model ({{repo:formal/README.md|the limits of the proofs}}).
- **Nothing calls the engine by itself.** Without a scheduler, a call that nobody makes is a deadline that nobody notices. The cost of one call also grows with the number of cycles times the length of the log.
