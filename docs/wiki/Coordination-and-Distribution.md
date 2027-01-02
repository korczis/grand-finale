# Coordination and Distribution: simulated node agreement, partitions, and what a network deployment still needs

An `action` runs only after independent coordinator nodes agree on the same state. **Today no
coordinator runs on a network:** the simulator plays them inside one process, and the protocol
between self-hosted nodes is a design (proposed). This page separates what the evaluator
implements from what is open.

Agreement among machines that fail has known bounds. With one node that may stop and no bound on
delays, no deterministic protocol is sure to finish ([Fischer et al., 1985](#ref-fischer-1985)). The simulated rounds therefore have
deadlines and a last round, and an action without agreement pauses: safety is kept and progress is
given up.

> **Source.** The simulated coordination is in `crates/gf-engine/src/eval.rs` and
> `crates/gf-engine/src/sim.rs`. The decision is
> [ADR 0008](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0008-unknown-state-and-coordination.md);
> its status is "accepted for the simulation; the production protocol is a design".
> The reader's version: [Distributed coordination](https://ifever.dev/en/architecture/distributed-coordination/) in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| Node agreement rounds, evidence position binding, partitions and recovery | simulated |
| Keeping one simulation's log, ledger and outbox in a local directory (`grand-finale simulate --state`) | implemented |
| Network protocol between nodes, distributed time, witness storage | proposed |
| Key custody and rotation of friends and nodes | proposed |
| Self-hosted independent nodes | proposed |

## What runs today

```mermaid
flowchart TB
  subgraph one process
    S[simulator: principal, friends, monitors, coordinators] -->|evidence| L[(append-only log)]
    L --> E[engine: evaluate plan, log, now]
    E -->|requests: challenges, escalations, rounds| S
    E -->|intents| O[(outbox, once per effect id)]
  end
```

The command line keeps one node's state in a directory (`log.jsonl`, `executed.txt`,
`outbox.jsonl`, `trace.json`). The store refuses any log that is not an extension of the stored
one, and the effect ledger runs each effect id once. Coordinators are verifiers with role
`coordinator` whose acknowledgments the simulator signs with the published test keys.

## Node agreement, as simulated

An `action` node declares `coordination: {coordinators, threshold, ack_window, rounds}`.

```mermaid
sequenceDiagram
  participant E as Engine
  participant A as Node A
  participant B as Node B
  participant C as Node C
  E->>E: round r opens: evidence position p, deadline
  E->>A: round request (cycle, action, r, p, deadline)
  E->>B: round request
  E->>C: round request
  A-->>E: ack proceed (bound to digest, cycle, action, r, p, deadline)
  B-->>E: ack proceed
  E->>E: threshold reached: coordination.agreed, hold starts
```

- Each round requires `threshold` signed `proceed` acknowledgments bound to six values: the plan
  digest, the cycle, the action, the round, the **evidence position** and the deadline. The
  evidence position is the number of log entries received before the second in which the round
  opened. An entry of that second may come after the round opened, an acknowledgment among them,
  so it never changes what the round announced (I0493).
- The cost of that rule: an entry of the opening second is outside the position even when it came
  before the round opened. In `evening-walk-missed` and `ride-without-a-return` the channel health
  entry that closed the window falls in that second, so round 0 announces position 0 and its
  acknowledgments bind no log entry; they still bind the plan digest, the cycle and the action. An
  entry that arrives after the window closed is outside the position under any count.
- An entry refused as out of order (its receive time earlier than that of the entry accepted
  before it) has no known receive time, as an entry without a valid time has none, so it never
  counts and cannot change an announced position (I0494). An entry in order changes one only when
  a host evaluates before writing every entry it received up to `now`, which `evaluate(log, now)`
  assumes it does not.
- A coordinator that acknowledges a different position has a different view of the evidence:
  `coordination.disagreement`, and the round fails. A `hold` vote fails it too
  (`coordination.hold`). Nothing is recorded as failed yet: until the round's deadline the
  principal can still stand down, and the status names that deadline.
- A round without agreement fails at its deadline (`coordination.round_failed`), and only then
  does the next one open. It can recover, for example after a partition heals. The action pauses
  at the deadline of the last failed round (`coordination.pause`).
- No moment of a trace is later than the trace's own `now`, and a trace only grows: what a reader
  saw at noon stands unchanged at the beginning of the trace they read in the evening.
- The effect id is stable across rounds, so a retried round can never produce a second effect.

**Assumptions** (ADR 0008): nodes are unavailable, or honest with a stale view. Byzantine nodes
are bounded only by a threshold above half; the validator warns at a threshold of half the
coordinators or less (`minority_threshold`), because two disjoint groups could then both proceed. A
majority is enough when nodes only stop or lag ([Lamport, 1998](#ref-lamport-1998)). It is not enough when they lie: tolerating
*m* such nodes with unsigned messages takes at least 3*m* + 1 of them ([Lamport et al., 1982](#ref-lamport-1982)). Acknowledgments
here are signed, so that bound does not apply to them directly; it shows why a majority alone is no
argument against a lying node.

The simulator can make a node slow (`delay`), unreachable in given rounds (`offline_rounds`),
stale in given rounds (`stale_rounds`) or vote hold (`hold_rounds`). The scenarios
`partition-recovery` and `no-agreement` use them.

## What a real deployment needs (open)

These items are named in ADR 0008, ADR 0009 and the adapter registry, and none is designed in
detail yet:

| Open item | Source |
|---|---|
| The agreement protocol between independent self-hosted deployments | ADR 0008 |
| Distributed time: today the host's receive time orders evidence within one log | ADR 0008 |
| Witness storage for the evidence log | ADR 0008 |
| Key custody and rotation of friends and nodes | ADR 0008 |
| The metadata (timing patterns) that public coordination reveals | ADR 0008 |
| Carrier health attestation, so silence on a real channel can be verified | `channel.email.smtp` (inert) |
| Delivery receipts as a verified observation | `channel.sms.gateway` (inert) |
| Key custody and host attestation for signed responses on a Git host | `channel.git.signed` (inert) |
| Release material no single operator can publish (threshold custody) | ADR 0009 |

Until these exist, a single self-hosted process cannot protect against its own operator: a
logical quorum inside software an operator runs is advisory against that operator (ADR 0009). See
[[Threat Model]].

## Limits

- **This is not a consensus protocol.** One engine opens the rounds and counts the votes. Nodes do
  not talk to each other and there is no leader to replace.
- **One coordinator can stop an action.** A single signed `hold`, or a single different evidence
  position, received before the threshold is reached fails the round. A faulty node that does this in
  every round pauses the plan. Once the round has agreed, a `hold` no longer stops the action; under
  semantics 2 it only keeps its sender from standing in for one who left ([[Evidence and Trust]]).
- **Partitions are played, not suffered.** The simulator decides which node is stale; no test runs
  over a network.
- **Nothing here says how a real protocol would behave** under load, clock drift or a hostile
  network.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-fischer-1985"></a>**Fischer et al., 1985.** M. J. Fischer, N. A. Lynch, M. S. Paterson. *Impossibility of distributed consensus with one faulty process*. Journal of the ACM 32(2), 374-382, 1985. <https://doi.org/10.1145/3149.214121>
- <a id="ref-lamport-1982"></a>**Lamport et al., 1982.** L. Lamport, R. Shostak, M. Pease. *The Byzantine generals problem*. ACM Transactions on Programming Languages and Systems 4(3), 382-401, 1982. <https://doi.org/10.1145/357172.357176>
- <a id="ref-lamport-1998"></a>**Lamport, 1998.** L. Lamport. *The part-time parliament*. ACM Transactions on Computer Systems 16(2), 133-169, 1998. <https://doi.org/10.1145/279227.279229>

<!-- gf:references:end -->

## Related

[[Actions and Recovery]] · [[Adapter Authoring]] · [[Roadmap]] ·
[Distributed coordination](https://ifever.dev/en/architecture/distributed-coordination/) ·
[Self-hosted check-in and escalation workflows](https://ifever.dev/en/architecture/self-hosted-check-ins/) ·
[Node agreement on the same state](https://ifever.dev/en/rules/node-agreement/)
