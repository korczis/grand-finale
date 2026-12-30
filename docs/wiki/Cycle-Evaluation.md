# Cycle Evaluation: how one cycle is decided

<!-- Written by cargo xtask gen from docs/chapters/cycle-evaluation.en.md: edit the chapter. -->

A plan says what should happen when its principal stops answering. This chapter describes the function that reads the plan and decides one cycle after another. It claims three things: the same input always gives the same decision, silence counts only when the channels were verified as working, and a doubt stops the plan instead of moving it on. Each claim is given its ground, and the last section says what none of them covers.

> This page is a summary. The whole chapter, with its tables, runs and sources:
> [in English](https://ifever.dev/en/documentation/cycle-evaluation/) · [česky](https://ifever.dev/dokumentace/vyhodnoceni-cyklu/)

## Claim and ground

The function is `evaluate(plan, log, now)` in the engine's source, and three claims are made about it.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#claim-and-ground)

## The evaluation loop

One call goes through four steps, always from the beginning of the log.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#the-evaluation-loop)

## Status

The parts of the evaluation are not equally far along, and nothing here runs in operation.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#status)

## The cycle

A plan is the graph of one cycle, and the schedule repeats it; no edge ever leads back. The figure draws the reference plan. The route a cycle takes through it depends on three questions, asked in this order: did the principal reply deliberately, were the channels verified as healthy, and did the friends reach the principal?

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#the-cycle)

## When a cycle is due

Cycle *k* is due at `first + k * every`, where the `schedule` node declares both values. A long escalation can close a cycle after the next slot has passed. The next cycle then opens at the first slot that is not before the close, so two cycles never run at once.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#when-a-cycle-is-due)

## The window

The window waits for a deliberate confirmation, and its end alone proves nothing. The `challenge` node first issues a fresh challenge on its channels. The `window` node then waits for its `duration` and ends in one of four ways.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#the-window)

## The miss counter

The engine counts consecutive missed cycles, so that a policy can wait for more than one. A cycle closed as `confirmed` or stood down resets the count, and a `missed` one adds to it. The windows of the counted cycles are kept with the count: when a later report shows that one of them was an outage, the plan pauses once the current window ends without an answer.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#the-miss-counter)

## The branch

After verified silence the plan may ask a policy which way to go. The `branch` node of the reference plan offers three routes: `escalate` asks the friends, `recheck` closes the cycle as missed and tries again in the next one, and `review` pauses for a human. The policy reads the miss counter as `ctx.missed_cycles`. A failure of the policy, or a route the plan does not declare, is `unknown` (Rhai Policy Sandbox).

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#the-branch)

## Escalation to friends

Friends are asked whether they reached the principal, never whether the principal died. The `attestation` node records the request (`attestation.escalated`) and waits for the grace period.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#escalation-to-friends)

## Pauses

A pause ends the plan's own movement until the principal authorizes a new revision. A `pause` node causes it on purpose. An `unknown` outcome for which the plan declares no edge causes it as well (`pause.implicit_unknown`), so a doubt nobody thought of cannot lead to an effect. A paused trace carries its reason, and nothing after it runs.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#pauses)

## The reference plan in numbers

The table is read from the plan the figure draws, a synthetic journalist's plan. The people in it are invented.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#the-reference-plan-in-numbers)

## Scenarios that exercise it

Every row is a run of the engine made when this page was built, and its name leads to where it can be played. The digest identifies the whole trace: a change of any event changes it.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#scenarios-that-exercise-it)

## Limits

The claims above hold for the evaluation and for what it is given; four things lie outside them.

[Read the section](https://ifever.dev/en/documentation/cycle-evaluation/#limits)

## References

The chapter lists [its sources](https://ifever.dev/en/documentation/cycle-evaluation/#references).

## Related

[[Actions and Recovery]] · [[Build and Verify]] · [[Evidence and Trust]] · [[Rhai Policy Sandbox]]
