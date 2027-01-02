# Glossary: the terms of the plan, the engine and the trace, with their source

Each term below is used with exactly this meaning in the code, the trace and the wiki. Where a
term names a field or a type, the source is given. Every effect in this release is simulated.

> **Source.** The types named here live in `crates/gf-model` and `crates/gf-engine`.
> The reader's version: [What you declare, what is inferred and what the runtime enforces](https://ifever.dev/en/architecture/plan-model/) in Mechanisms and principles.

## The six states a plan keeps apart

Rule [`project.silence-is-not-death`](https://github.com/korczis/grand-finale/blob/main/.ai/repo/rules/project/silence-is-not-death.v1.md)
names six states that no code, document or page may merge. How the engine represents each one:

| # | State | In the engine |
|---|---|---|
| 1 | The principal confirms availability or intent | a valid `response` to a fresh challenge: `evidence.accepted.deliberate_confirmation` |
| 2 | A trusted person provides a valid attestation | a friend's signed `attestation` with `contact`: `attestation.contact` |
| 3 | No valid confirmation has been observed | a window that ends with every required channel verified healthy: `window.elapsed_healthy` |
| 4 | The completeness of observation is unknown | a window without enough verified channels: `window.unknown_observation`, which pauses |
| 5 | A separately specified event (such as death) is independently evidenced | not modelled: no node or evidence kind represents it (proposed) |
| 6 | One effect's own execution conditions are satisfied | an `action` node's runtime invariant R1, node agreement and hold, judged per effect |

A plan moves from state 3 to escalation, never to state 5.

## Glossary

**Principal.** The person whose deliberate confirmation keeps the plan idle. A plan names one
verifier with role `principal` (`Plan.principal.verifier`); its key signs confirmations,
stand-downs and plan revisions.

**Plan.** The declared intent, document `grand-finale.plan/v1`: a typed, acyclic graph of one
cycle. Recurrence lives in the `schedule` node, never in an edge. See [[Plan Schema]].

**Revision.** A plan's monotonic number (`revision`, from 1). An authorized change increments
it and should name the digest it replaces (`parent_digest`).

**GF-CJ1.** The canonical JSON profile every digest and signature is computed over: RFC 8785
(JCS) restricted to integers within plus or minus 2^53 - 1, keys sorted, no insignificant
whitespace, minimal escapes. A fraction or exponent is refused.

**Plan digest.** `sha256:<hex>` over GF-CJ1 of the plan without `authorization` and without each
node's `ui`. Moving a box in the editor changes no digest; changing anything else does.

**Authorization.** The principal's Ed25519 signature over the statement
`{"type":"gf.plan/v1","plan":id,"revision":n,"digest":d}`. A missing, stale or invalid one
pauses the plan (`plan.unauthorized`).

**Verifier.** A registered key: `id`, `label`, `role` (`principal`, `friend`, `coordinator`),
`algorithm` and the public key. `ed25519` signs every statement; a response key (a passkey, an
Ethereum account or an SSH key) only answers challenges. Two verifiers may not share a key.

**Channel.** A response carrier the principal can answer on: `kind` (`email`, `sms`, `git`,
`social`, `chain`, `page`), `proof` (`code`, `signature`, `webauthn`, `eip191` or `git_commit`) and `carrier`, which must be `simulated`.

**Code proof / signature proof.** On a code channel a deliberate reply carries the first 10 hex
digits of SHA-256 over the GF-CJ1 challenge statement. On a signature channel it carries the
principal's Ed25519 signature over that statement. See [[Evidence and Trust]] for what each one
proves.

**Challenge.** A fresh request for confirmation on the listed channels. Its nonce is derived
from the plan digest, the cycle, the node and the purpose, so it is unique to one cycle.

**Window.** The interval in which a confirmation counts. Evidence received at or after its end
is late for that window.

**Verified silence.** A window that ends without confirmation while at least
`min_healthy_channels` of the challenged channels were reported healthy and complete for the
whole window. A report vouches for no moment after it was received, and a later report of an outage
in that window withdraws the silence until the effect. Only verified silence is `elapsed`; anything less
is `unknown`.

**Unknown.** The explicit outcome for an observation of unknown completeness, a failed policy, a
conflict or any state the engine cannot decide. Unknown never leads to an action; with no
declared edge it pauses.

**Branch.** A node whose route is chosen by a Rhai policy function from the declared routes.

**Policy.** A Rhai module in the plan, pinned by the plan digest. It proposes; the host checks
the proposal against the node's bounds. See [[Rhai Policy Sandbox]].

**Friend.** A verifier with role `friend`, asked to attest during escalation.

**Attestation.** A friend's signed statement for one cycle's escalation, with the observation
`contact` (they reached the principal deliberately) or `no_contact` (they tried and could not).
Only the SHA-256 digest of the friend's free-text basis is stored (`basis_digest`); the text
stays with the friend.

**Quorum.** At least *k* distinct friends, with distinct keys, attested `no_contact`. A policy
may raise *k*, never lower it.

**Coordinator.** A verifier with role `coordinator`: an independent node whose acknowledgment an
action needs. In this release coordinators are simulated.

**Round.** One attempt at node agreement for an action. A round has a deadline and an evidence
position; it needs `threshold` matching `proceed` acknowledgments.

**Evidence position.** The number of log entries received before the second in which a round
opened (I0493). A coordinator must acknowledge the same position; a different one means the views
differ.

**Hold.** The delay between node agreement and the simulated effect, during which a stand-down
still wins.

**Stand-down.** The principal's signed `cancel` for a cycle, or a valid late reply to that
cycle's challenge made with a code or the principal's own key. Received at or before the end of the hold, it wins; after the effect it is
recorded as late (`cancel.after_effect`) and undoes nothing. Sent for a cycle that is not open, it is
recorded (`cancel.cycle_not_open`) and stops nothing. Under semantics 2 a late reply counts only as a
signature, and after a duress reply a stand-down needs corroboration.

**Duress reply.** A signed answer the principal agreed beforehand for the case that somebody forces them to
answer (semantics 2). Their own screen shows an ordinary confirmation; a sealed track of its own leads to a
notice or, behind a friends' quorum that follows it, to a release or a message.

**Corroboration.** A listed friend's signed word that they spoke with the principal. After a duress reply a
stand-down stops the action only with as many of them as the plan names.

**Revocation.** A signed statement that a key counts no more in this plan (semantics 2). No quorum is
lowered because of it.

**Effect.** What an `action` node would do: `simulated_release` (a synthetic document to
recipients), `simulated_notify` (a message to recipients), `simulated_publish` (a synthetic document
to everyone) or `safety_notice`. Each is written to a local outbox.

**Safety notice.** A message to named people that the principal sent an SOS, or that contact was lost
during a time they had asked to be watched over. Its text is derived from the reason, it discloses
nothing else, and it needs no quorum (S1a).

**SOS.** The principal's signed call for help in one cycle. It is never inferred from silence, and it
can lead only to a safety notice.

**Intent.** What the runtime would do, as a trace record: `simulated_challenge`,
`simulated_escalation_notice`, `simulated_release`, `simulated_notify`, `simulated_publish` or
`simulated_safety_notice`. The evaluator never
executes an intent.

**Effect id.** `fx-` followed by 16 hex digits of SHA-256 over
`gf-effect/v1|digest|cycle|node|kind`. It is stable across rounds and restarts; execution is
idempotent by effect id.

**Evidence log.** The append-only list of evidence (`grand-finale.evidence/v1`). The host
assigns each entry its position (`seq`) and its receive time (`at`); a sender's claimed time is
never used. In this release an entry's `source` is `simulator`, or `browser` for one signed
with a key the reader's browser made.

**Trace.** The evaluator's output (`grand-finale.trace/v1`): status, cycles with their paths and
deadlines, events with the rule that matched, intents, the requests the simulated parties answer,
and the trace digest.

**Trace digest.** SHA-256 over GF-CJ1 of the trace. Equal digests mean identical decisions.

**Rule id.** The name of the rule that produced a trace event, such as `window.elapsed_healthy`
or `evidence.rejected.wrong_nonce`. The site labels every rule id in `registry/trace.toml`.

**S1.** The static safety invariant the validator checks: every path from the schedule to a release, a
notification or a publication passes a `window` by `elapsed` and a `quorum` by `met`, and takes no
`unknown` or `sos` edge. **S1a** is its form for a safety notice: the window left by `sos` for an SOS
notice, by `elapsed` for a lost-contact notice, no `unknown` edge, and no quorum.

**R1.** The runtime invariant: the path a cycle actually took satisfies S1 (**R1a**: S1a). A violation
is the trace event `invariant.r1`, `invariant.r1a` or `invariant.class_boundary`, and the action does
not run.

**Test keys.** Keys derived from `SHA-256("grand-finale/test-key/v1:" + verifier_id)`. They are
public on purpose, valid against no service, and exist so fixtures and the browser can produce
verifiable signatures.

**Synthetic, inert, planned.** Adapter states in the registry: synthetic adapters run and have no
external effect; inert adapters are registered and refuse to be constructed; planned ones are
named only. See [[Adapter Authoring]].

**Status labels.** proposed, illustrated, documented, simulated, implemented, integration-tested,
operationally verified, as defined on [[Home]].
