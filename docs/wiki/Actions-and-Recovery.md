# Actions and Recovery: R1, node agreement, the hold, the stand-down, effect ids and replay recovery

An effect is the last step of a long path, and every step can stop it. This page follows an
`action` node from the quorum to the simulated effect, then shows how the engine recovers after a
restart and how a paused plan resumes. **Every effect is simulated:** a release writes a synthetic
document's id and its recipients to a local outbox, and nothing leaves the process.

Two properties are claimed. The first is a safety property in the sense of [Lamport, 1977](#ref-lamport-1977): no effect
happens unless its whole path was satisfied. The second is that recovery is replay: a restarted
engine reaches the same decisions, because they are a function of the log ([Schneider, 1990](#ref-schneider-1990)).

> **Source.** `crates/gf-engine/src/eval.rs` and `crates/gf-engine/src/adapters.rs`. Threshold
> custody is [ADR 0009](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0009-threshold-custody.md),
> status proposed.
> The reader's version: [Distributed coordination](https://ifever.dev/en/architecture/distributed-coordination/) in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| R1, node agreement, hold, stand-down, idempotent effects, replay recovery | implemented |
| `simulated_release`, `simulated_notify`, `simulated_publish`, `safety_notice` | simulated |
| Encrypted, per-recipient bundles with threshold key release (`action.encrypted_bundle`) | proposed |
| Any real release, notification or transfer | proposed |

## The path to an effect

```mermaid
flowchart TB
  Q[quorum: met] --> R1{R1: path passed window elapsed<br/>and quorum met, no unknown?}
  R1 -- no --> X[invariant.r1: no action]
  R1 -- yes --> RD[round r: acknowledgments<br/>bound to digest, cycle, action, r, position, deadline]
  RD -- threshold reached --> H[hold]
  RD -- failed --> N{rounds left?}
  N -- yes --> RD
  N -- no --> P[coordination.pause]
  H -- stand-down at or before the end --> SD[cancel.stand_down: nothing released]
  RD -- outage in the window reported --> PW[pause.silence_withdrawn: nothing released]
  H -- outage in the window reported --> PW
  H -- hold passes --> FX[effect.simulated_release: outbox]
  FX -. stand-down later .-> LATE[cancel.after_effect: recorded, undoes nothing]
```

1. **R1.** The engine re-checks, on the path this cycle actually took, that it passed a window by
   `elapsed` and a quorum by `met` and took no `unknown` edge (`invariant.r1`). A safety notice has its
   own condition and needs no quorum: an SOS notice a window left by `sos`, a lost-contact notice one
   left by `elapsed` (`invariant.r1a`). An SOS never leads to any other effect
   (`invariant.class_boundary`), and a duress reply only to what S1b lists (`invariant.r1b`). Under
   semantics 2 the action must also declare what the validator asks for (`invariant.semantics_2`). All of it holds even if validation was bypassed.
2. **Node agreement.** Rounds of signed acknowledgments, described on
   [[Coordination and Distribution]].
3. **Hold.** After agreement, the hold (1 hour to 30 days, 24 hours in the reference plan; for a
   safety notice at most 1 hour, or none) gives
   the principal a last chance.
4. **Stand-down.** A signed `cancel` for this cycle, or a valid late reply to this cycle's
   challenge made with a code or the principal's own key (a response key answers only inside the
   window), received at or before the end of the hold wins; a tie goes to the stand-down. The
   cycle closes as cancelled and the miss counter resets. Under semantics 2 a late reply counts only as a
   signature (`evidence.rejected.code_is_not_a_stand_down`). On the track of a duress reply a stand-down
   waits for the listed friends ([[Evidence and Trust]]).
5. **The silence still holds.** A report received by then that a counted channel was down in the window
   takes the channel away; with too few left the cycle pauses (`pause.silence_withdrawn`). Under semantics 2
   a channel the person could stop the plan on must be among the healthy ones, and the words of the friends and
   coordinators are counted again with the keys revoked by then (`hold.word_taken_back`).
6. **Effect.** The intent `simulated_release`, `simulated_notify` or `simulated_publish` is recorded with
   the reason "window elapsed healthy, friends' quorum met, coordinators agreed, hold passed without
   stand-down"; the intent of a safety notice is `simulated_safety_notice`, and its reason is the
   notice's own text. The trace status becomes `effected`: the plan ends. The intent carries the end of the
   hold as its time, and an evaluation gives it only from the next second on: the last second still
   takes a stand-down. Until then `next_deadline` names that next second, so a host that wakes at it
   has its answer, and nothing received later takes the effect back.

## Each effect has its own conditions

Every `action` node carries its own `coordination` and `hold`, and S1 (or S1a) is checked for every
path that reaches it, so two actions in one plan cannot share a weaker path. What the engine
cannot check (that public disclosure is never the first effect, and that a public release needs
stricter confirmation than a private handover) is a content rule,
[`project.publication-safety`](https://github.com/korczis/grand-finale/blob/main/.ai/repo/rules/project/publication-safety.v1.md),
applied by review of the plan and not by the evaluator.

## Idempotency

An effect id is `fx-` plus 16 hex digits of SHA-256 over `gf-effect/v1|digest|cycle|node|kind`.
It does not depend on the round or on when the engine ran. The only action sink in this release,
the outbox, executes an intent only if its effect id is not in the effect ledger, then records
it. Running the same trace again executes nothing new.

## Recovery after interruption

Evaluation is a pure function of the plan, the log and `now`, and it replays the log from the
start every time. That is the whole recovery procedure:

- **Restart.** Load the stored log and evaluate again. The same inputs give a byte-identical
  trace and trace digest, so decisions already made are made again identically, and the effect
  ledger keeps each effect to one execution.
- **Time advancing.** A decision for a past interval never changes as `now` moves forward
  (property test `past_decisions_are_stable_as_time_advances`).
- **Late evidence.** Evidence received after a node's interval ended never changes that node's
  decision.
- **Rewritten history is refused.** A stored log accepts only an extension of itself.

With the command line, `grand-finale simulate <scenario> --state <dir>` persists the log, the
ledger, the outbox and the trace, and a second run resumes from them (see [[Build and Verify]]).

## Resuming a paused plan

A pause (declared, implicit on `unknown`, a failed coordination or an unauthorized revision)
stops the plan. It resumes only through a new revision that the principal authorizes, with
`revision` incremented and `parent_digest` naming the digest it replaces. Riskier changes (a
shorter window, a lower threshold, an added action or friend, a changed script) are to require a
cooling-off period, a second channel and notice; that is proposed in ADR 0006. Today any content
change invalidates the signature until the principal signs again.

## Threshold custody (proposed)

A logical quorum inside software does not bind an operator who holds plaintext and a credential
that can publish it. ADR 0009 proposes per-recipient encryption on the principal's device, a
content key split k-of-n ([Shamir, 1979](#ref-shamir-1979)) among friends or independent nodes and released only on a signature
over `(plan_digest, cycle, action_id, effect_id)`, and no operator holding a publishing
credential. Coercion of k share holders could still release early, and recovery when shares are
lost needs a documented procedure before any real release exists. The signature that releases the key could
itself be made by a threshold of nodes ([RFC 9591](#ref-rfc-9591)); no such protocol is chosen or built.

## Proven by

Scenarios `silent-release`, `cancel-during-hold`, `cancel-after-effect`, `partition-recovery`,
`no-agreement`; tests `restart_replays_the_log_and_runs_each_effect_once`,
`runtime_invariant_r1_holds_even_if_validation_is_bypassed`,
`cancellation_versus_decision_ordering`.

## Limits

- **Once per revision, not once per plan.** An effect id contains the plan digest. A new revision has
  new ids and evaluates the log from the start, so the local ledger does not recognise an effect of
  the earlier revision (the recorded gap of INV-008 in `formal/invariants.toml`).
- **In the local outbox it is at most once.** `crates/gf-cli/src/main.rs` writes the ledger before the
  outbox, in separate files and without a lock. A crash between them marks an effect as executed
  that the outbox never recorded, and two processes on one directory are not kept apart.
- **A real carrier is harder.** It can accept a message and lose the answer, and then only the provider's own
  idempotency can prevent a second one.
- **An effect cannot be taken back.** A stand-down after it is recorded and changes nothing.
- **Liveness is not promised.** Coordinators who never agree pause the plan, by design.
- **The operator can skip all of it** until threshold custody exists ([[Threat Model]]).

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-lamport-1977"></a>**Lamport, 1977.** L. Lamport. *Proving the correctness of multiprocess programs*. IEEE Transactions on Software Engineering SE-3(2), 125-143, 1977. <https://doi.org/10.1109/TSE.1977.229904>
- <a id="ref-rfc-9591"></a>**RFC 9591.** D. Connolly, C. Komlo, I. Goldberg, C. A. Wood. *The Flexible Round-Optimized Schnorr Threshold (FROST) Protocol for Two-Round Schnorr Signatures*. RFC 9591, IRTF, 2024. <https://www.rfc-editor.org/rfc/rfc9591>
- <a id="ref-schneider-1990"></a>**Schneider, 1990.** F. B. Schneider. *Implementing fault-tolerant services using the state machine approach: a tutorial*. ACM Computing Surveys 22(4), 299-319, 1990. <https://doi.org/10.1145/98163.98167>
- <a id="ref-shamir-1979"></a>**Shamir, 1979.** A. Shamir. *How to share a secret*. Communications of the ACM 22(11), 612-613, 1979. <https://doi.org/10.1145/359168.359176>

<!-- gf:references:end -->

## Related

[[Threat Model]] · [[Evidence and Trust]] ·
[The hold and the stand-down](https://ifever.dev/en/rules/hold-and-stand-down/) ·
[A safe path to an effect (S1 and R1)](https://ifever.dev/en/rules/safe-path-to-an-effect/)
