# Evidence and Trust: log ingestion, statement binding, signatures, and what is refused

The engine decides only on evidence in an append-only log, and it is strict about what counts.
Silence alone never confirms anything, and noise never releases anything. Two choices carry the rest:
the order of the log is the host's order of receipt, not the senders' clocks, which are not
comparable without synchronisation ([Lamport, 1978](#ref-lamport-1978)); and every statement of a person or a node is signed over the exact question it answers, so it cannot be
moved to another one. This page is written
from `crates/gf-model/src/evidence.rs`, `crates/gf-model/src/crypto.rs` and
`crates/gf-engine/src/eval.rs`; the evaluator's own documentation points here.

> **Source.** The decision is [ADR 0007](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0007-evidence-and-confirmation.md).
> In this release an entry comes from the simulator (`source: simulator`), signed with the published
> test keys, or from the own-keys page (`source: browser`), signed with keys the browser made. The
> evaluator does not read `source`.
> The reader's version: [Threat model and privacy](https://ifever.dev/en/architecture/threat-model/) in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| Ingestion, binding, signature verification, decision rules | implemented |
| The evidence itself (responses, health reports, attestations, acknowledgments) | simulated |
| Real channel health observation and delivery receipts | proposed (the real carriers are inert) |

## The log

Document `grand-finale.evidence/v1`. Each entry is `{seq, at, source, evidence}`.

- **The host assigns position and time.** `seq` is the position from 0; `at` is the host's receive
  time. A sender's claimed time never places evidence in a window.
- **Entries after `now` do not exist yet.** Evaluation stops reading at the first entry received
  after the caller's `now`.
- **Refused at ingestion:** an entry without a valid receive time (`evidence.rejected.bad_time`),
  an entry whose `seq` is not its index (`evidence.rejected.bad_position`), and an entry received
  earlier than the one before it (`evidence.rejected.non_monotonic`).
- **Duplicates count once.** An entry identical (in GF-CJ1) to an earlier one is ignored as
  `evidence.duplicate`. For an answer, an attestation and an acknowledgment the earlier copy is one
  that was accepted, or one that the same step has read. One that came before its cycle opened
  (`evidence.ignored.cycle_not_open`), or that another step refused, silences no copy that comes in
  time. Each step that reads such a copy judges it, so a window counts a copy that an earlier
  window refused among its own refusals, as it does an SOS refused in an earlier window. A copy of
  one that was accepted is read by no step: it counted once and stands nothing down, wherever it
  comes. A stand-down, an SOS and a health report are the exceptions: they are never counted,
  so every copy is read. The earlier stand-down may have come before its cycle opened (scenario
  `early-stand-down`), and the earlier health report before the time it speaks about was over.
- **Before its step.** An attestation that came while its cycle was open but before the friends
  were asked, or an acknowledgment that came before its round opened, is read by no step. It is
  named at the time it came (`evidence.ignored.step_not_open`) and counts for nothing. A step reads
  what comes in the second it opens.
- **Append-only storage.** A stored log accepts only an extension of itself; a log that would
  rewrite a stored position is refused.

## Evidence kinds

| Kind | Fields | Can it confirm? |
|---|---|---|
| `response` | `channel`, `cycle`, `nonce`, `purpose`, `verifier`, `expires_at`, `proof` | Yes, when it answers this cycle's challenge exactly. |
| `link_fetch` | `channel` | Never: `evidence.rejected.automated_link_fetch`. |
| `activity` | `source` | Never: `evidence.ignored.activity_is_not_confirmation`. |
| `channel_health` | `channel`, `from`, `to`, `status` (`healthy`, `degraded`, `down`), `complete` | No; it decides whether silence is verified. |
| `attestation` | `friend`, `cycle`, `nonce`, `observation`, `basis_digest`, `expires_at`, `signature` | A friend's `contact` can close the cycle as confirmed. |
| `ack` | `coordinator`, `cycle`, `action`, `round`, `evidence_position`, `deadline`, `vote`, `signature` | No; it is node agreement for an action. |
| `cancel` | `cycle`, `signature`, and under semantics 2 `nonce`, `expires_at` | No; it stands the cycle down. |
| `revocation` (s2) | `verifier`, `issued_at`, `signature` | No; it takes a key away. |
| `revocation_status` (s2) | `issuer`, `from`, `to`, `complete`, `signature` | No; it vouches for a friend's or a coordinator's word. |
| `corroboration` (s2) | `friend`, `cycle`, `action`, `nonce`, `expires_at`, `signature` | No; it backs a stand-down after a duress reply. |
| `sos` | `cycle`, `signature` | No; it takes the window's `sos` edge, which can lead only to a safety notice. |
| `malformed` | `reason` | Never: recorded, never interpreted (`evidence.rejected.malformed`). |

## Statements and binding

Every signed or coded statement is GF-CJ1 JSON with a domain tag, and names the plan digest and
the cycle, so a signature cannot be reused for another plan, revision, cycle, purpose or
challenge.

| Tag | Signed by | Binds |
|---|---|---|
| `gf.plan/v1` | principal | plan id, revision, digest |
| `gf.confirm/v1` | principal, or the response key the channel names (or a code derived from the statement) | plan id, plan digest, cycle, purpose, nonce, channel, verifier, expiry |
| `gf.attest/v1` | friend | plan digest, cycle, nonce, friend, observation, basis digest, expiry |
| `gf.ack/v1` | coordinator | plan digest, cycle, action, round, evidence position, deadline, coordinator, vote |
| `gf.cancel/v1` | principal | plan digest, cycle |
| `gf.sos/v1` | principal | plan digest, cycle |
| `gf.duress/v1` (s2) | principal, or the response key the channel names | the same as `gf.confirm/v1` |
| `gf.cancel/v2` (s2) | principal | plan id, plan digest, cycle, a challenge nonce of the cycle, expiry |
| `gf.revoke/v2` (s2) | the revoked key, or the principal for a friend or a coordinator | plan id, verifier, time of issue |
| `gf.revocation_status/v1` (s2) | coordinator | plan id, issuer, span, whether the data is complete |
| `gf.corroborate/v1` (s2) | friend | plan digest, cycle, action, nonce, friend, expiry |

The two statements of a revocation bind the plan id and no digest, so a new revision does not quietly give a
revoked key back. Entries marked s2 mean nothing to a plan under semantics 1, which ignores them.

Except for an answer made with a response key, signatures are Ed25519 (`ed25519-dalek`; [RFC 8032](#ref-rfc-8032), [Bernstein et al., 2012](#ref-bernstein-2012)) with strict verification, digests are
SHA-256 ([RFC 6234](#ref-rfc-6234)), and the signed bytes are a canonical form of JSON after [RFC 8785](#ref-rfc-8785). Signature failures
appear as `evidence.rejected.signature_mismatch`, `.bad_signature_encoding`, `.bad_public_key`
or `.not_canonical`. A stand-down that does not verify is named this way whenever it
arrives, because its sender could otherwise believe that it worked.

## A deliberate confirmation

A `response` counts only when all of these hold, checked in this order (the rejection rule id in
brackets):

1. its channel was challenged in this cycle (`evidence.rejected.channel_not_challenged`);
2. the verifier is the one the channel names, or the principal's own when it names none (`evidence.rejected.not_principal`);
3. it names this cycle (`evidence.rejected.wrong_cycle`);
4. it carries this challenge's nonce (`evidence.rejected.wrong_nonce`);
5. it names the challenge's purpose (`evidence.rejected.wrong_purpose`);
6. its expiry is the window's end (`evidence.rejected.wrong_expiry`);
7. its proof verifies: the code on a code channel (`evidence.rejected.bad_code`) or the
   principal's signature on a signature channel, or the passkey, EIP-191 or signed-commit proof the
   channel asks for.

The window needs `required_confirmations` confirmations on **distinct** channels; a second
response on the same channel counts once (`evidence.counted_once`).

**What a code proves.** On code channels (e-mail, SMS) the code is the first 10 hex digits of
SHA-256 over the challenge statement, which the challenge delivers. It shows that someone read
the challenge and typed the code back, which a link fetch or routine activity cannot do. It does
not authenticate the sender by a key; a signature channel does. A plan that needs authentication
should require a signature channel.

## When silence counts

A window decides on evidence received in its own interval `[start, end)`. If it ends without
enough confirmations, the engine asks how many challenged channels were reported `healthy` and
`complete` for the **whole** window, with no gap, by its `channel_health` entries. Any `degraded`,
`down` or incomplete report on a channel disqualifies that channel.

**A report vouches for no moment after it was received.** A monitor that promises a week and then
falls silent has covered only the time before its report. So a report that covers the whole window
can arrive only when the window has ended, and the window waits for it: it decides as soon as every
challenged channel is accounted for (covered, or reported otherwise), and at the latest one hour
after its end. A stand-down or a late answer in that hour still stands the cycle down
(`cancel.stand_down`, `evidence.accepted.late_confirmation`). The decision, and every deadline that
follows it, carries the instant it was made. An SOS received in that hour is not read: the window it
belongs to has ended, as before.

So every channel needs a monitor that reports at the end of the window, or at least every hour. One
that reports every 6 hours leaves the last stretch unproven, and the window is `unknown`. The trace
names each channel without a report, and the moment its reports stop.

- At least `min_healthy_channels` verified: `elapsed` (`window.elapsed_healthy`), the verified
  silence an escalation may follow.
- Fewer: `unknown` (`window.unknown_observation`), which pauses.

**A late report of an outage withdraws the silence.** When a report received after the decision says
that a counted channel was not healthy in the window, the channel stops counting
(`evidence.accepted.late_outage`). With fewer than `min_healthy_channels` left, the cycle pauses at
that moment (`pause.silence_withdrawn`), whether the friends are being asked, the servers are agreeing
or the hold is running; a tie with the end of the hold goes to the pause. After the effect the report
is only recorded (`evidence.late_outage.after_effect`). A monitor that takes its warning back restores
nothing. A miss that a policy counts stands on its window in the same way: a report about the window of a
missed cycle is read until a confirmation or a stand-down ends the count. While a new window is open the
principal may still answer, so the pause comes at its end. Any other report that arrives after the
decision changes nothing. See
[ADR 0017](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0017-a-late-outage-report-withdraws-the-silence.md).

A challenge whose channels are all reported down before it is due is `unknown`
(`challenge.no_channel`). A report received in the very second the challenge is issued comes after
it: the challenge stands, and the window reads the report. What a trace has given is never taken
back by an entry received later or in the same second.

## Friends' attestations

A friend attests under their own identity for one cycle's escalation. An attestation is refused
when the friend is not registered on the node (`evidence.rejected.not_registered_friend`), the
cycle, nonce or expiry is wrong, or the signature fails. Then:

- A second identical observation counts once (`evidence.counted_once`).
- A friend who attests both `contact` and `no_contact` counts as an abstention and is flagged
  (`attestation.conflicting`); any conflict makes the quorum indeterminate (`quorum.conflict`),
  which is `unknown`.
- `contact` attestations reaching the node's `contact_threshold` close the cycle as confirmed
  (`attestation.contact_confirmed`).
- The quorum counts distinct **keys** among the `no_contact` friends.

The free-text basis of an attestation stays with the friend; only its SHA-256 digest is in the
log.

## Stand-down and order

A valid signed `cancel` for this cycle, or a valid late `response` to this cycle's challenge, is
a stand-down. Received at or before the end of the hold, it wins (`cancel.stand_down`,
`evidence.accepted.late_confirmation`); a tie goes to the stand-down. A late response counts only
when the principal's own key or code made it. One made with a response key (a passkey, a wallet or
an SSH key, ADR 0020) answers inside the window and nothing else: after the window it is refused
(`evidence.rejected.response_key_cannot_stand_down`), and the cycle goes on. Received after the effect,
it is recorded (`cancel.after_effect`) and rewrites nothing. A valid cancel for a cycle that has not
opened yet, or has closed, stops nothing: the trace names it when it arrives
(`cancel.cycle_not_open`), and the same cancel sent again while the cycle runs still wins. A cancel
that does not verify is rejected with its code.

## A reply under duress

Under semantics 2 a window can take a reply the person agreed beforehand for the case that somebody forces
them to answer. It is a `response` like any other, and its proof verifies over `gf.duress/v1` instead of
`gf.confirm/v1`. A code never says it: whoever holds the plan can compute one, so a duress reply by code is
refused and the screen shows a wrong code (`evidence.rejected.bad_code`).

- **What the person's own screen shows** is an ordinary confirmation. The cycle closes, and a second
  answer, a later stand-down and every refusal are told as they would be after one.
- **What it starts** is a track of its own, from the window's `duress` edge. Its entries are marked
  `sealed`, and `principal_view` leaves them out. One help runs at a time: a second duress reply
  joins it (`duress.help_is_under_way`). After a track that ended, with a notice or without an effect, a duress
  reply to another question, or on another channel, opens another; the same reply sent again does not.
- **What can come twice.** A notice goes once in a cycle, so a duress reply in a later cycle sends its own. A
  release or a message goes once in a run. A reply that could only repeat what was given starts nothing and
  tells nobody (`duress.help_was_given`), while the person's own screen shows a confirmation as always.
- **Where it leads** is the list in S1b ([[Plan Schema]]), checked again at runtime (`invariant.r1b`). A quorum
  counts only when it is met after the reply.
- **What stops it.** The person's key alone does not: whoever forced the reply could force a stand-down as
  well (`cancel.awaiting_corroboration`). It takes that wish and as many of the listed friends as the action
  names, each of whom signs that they spoke with the person. If too few friends are left to reach that
  number because they gave up their own keys, the track pauses. A friend the principal's key revoked
  does not count as missing there, so that key alone neither stops nor pauses the action. The friends can
  also end the track by themselves, by attesting `contact`, as long as the step that asks them is open.
- **After the window** a duress reply asks for the same help. The person's own screen shows an ordinary late
  reply, which stands the visible cycle down.
- **What it cannot undo.** A revocation the principal's key signed before the reply binds on the track too, and
  with too few friends or coordinators left the help pauses.

## Revocation

Under semantics 2 a signed `revocation` takes a key away for the rest of the plan. The key itself signs
it, or the principal does for a friend or a coordinator. It counts for one day from its `issued_at`. Later
entries of the key are refused (`evidence.rejected.revoked`), and no threshold is lowered: with too
few friends left the quorum is `unknown` (`quorum.too_few_eligible`). One revoked in the hold takes its word
back: with too few acknowledgments or attestations left the action pauses (`hold.word_taken_back`). A
coordinator who acknowledged the same round after it had agreed, still before its deadline, stands for one who
left (`coordination.ack_in_hold`), unless they also vote to hold that round.

Such a hold vote counts only before the round's own deadline. One cast later in the hold is not read; the
coordinator can still revoke its key. It bars only a coordinator who would stand for one who left: from one
on whom the agreement already stands it changes nothing.

The principal may revoke their own key, for example after a phone is stolen. There is no way back. Silence
then proves nothing, so a guarded effect pauses (`principal.revoked`), and only a private notice of lost
contact may still go. After a duress reply such a revocation is only a wish to stop, which waits for the
friends.

A plan with `revocation: required` also asks whether a revocation could be missing. A coordinator that some action of the
plan asks signs, for a span of time, whether the plan received every one. A friend's or a coordinator's word counts when a
complete status of enough coordinators covers the moment it came and arrived no earlier: as many as the
plan's most demanding action needs acknowledgments. Where that number is 1, one coordinator vouches alone, as it also agrees alone. A status that says the data of
that moment is incomplete wins over any number of complete ones. No status speaks of a moment after it
arrived, and each lapses when its issuer's key is revoked.

## Proven by

Fixture scenarios, each with an expectation the CI checks: `timely-confirmation`,
`automated-activity`, `malformed-and-duplicates`, `forged-and-replayed`, `forged-attestations`,
`conflicting-attestations`, `friend-confirms-contact`, `channel-outage`, `late-confirmation`,
`cancel-during-hold`, `early-stand-down`, `cancel-after-effect`. Tests in `semantics.rs`:
`event_order_in_the_input_does_not_change_decisions`,
`non_monotonic_and_misnumbered_entries_are_refused`, `cancellation_versus_decision_ordering`,
and the property test `no_release_without_the_full_path` over random noise.

## Limits

- **The host is trusted for order and time.** Whoever writes the log can delay an entry or leave it
  out. The engine sees neither.
- **Health reports are not signed.** Whoever can write to the log can declare a channel healthy, and so
  turn an outage into verified silence.
- **A code is not an identity.** On e-mail and SMS it proves that somebody read the challenge.
- **Independence is not checked.** The quorum counts distinct keys. Two keys of one person, or two
  friends who asked the same third person, count as two.
- **A key can be revoked only under semantics 2, and no key expires.** A plan without that field
  reads no revocation at all. Of the published plans only the defensive ones have it.
- **A duress reply can be told apart by whoever holds it.** The signed reply and the plan are enough to check
  which of the two statements it proves. Only what the engine shows is the same.
- **A stand-down can be signed ahead.** Its nonce is derived from the plan, so the key's holder can prepare
  one for a cycle to come. Under semantics 2 it must expire within a day of its arrival
  (`evidence.rejected.expires_too_late`); under semantics 1 nothing limits it.
- **A coordinator's status is taken at its word.** One that hides a revocation makes a word count that
  should not.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-bernstein-2012"></a>**Bernstein et al., 2012.** D. J. Bernstein, N. Duif, T. Lange, P. Schwabe, B.-Y. Yang. *High-speed high-security signatures*. Journal of Cryptographic Engineering 2(2), 77-89, 2012. <https://doi.org/10.1007/s13389-012-0027-1>
- <a id="ref-lamport-1978"></a>**Lamport, 1978.** L. Lamport. *Time, clocks, and the ordering of events in a distributed system*. Communications of the ACM 21(7), 558-565, 1978. <https://doi.org/10.1145/359545.359563>
- <a id="ref-rfc-6234"></a>**RFC 6234.** D. Eastlake 3rd, T. Hansen. *US Secure Hash Algorithms (SHA and SHA-based HMAC and HKDF)*. RFC 6234, IETF, 2011. <https://www.rfc-editor.org/rfc/rfc6234>
- <a id="ref-rfc-8032"></a>**RFC 8032.** S. Josefsson, I. Liusvaara. *Edwards-Curve Digital Signature Algorithm (EdDSA)*. RFC 8032, IRTF, 2017. <https://www.rfc-editor.org/rfc/rfc8032>
- <a id="ref-rfc-8785"></a>**RFC 8785.** A. Rundgren, B. Jordan, S. Erdtman. *JSON Canonicalization Scheme (JCS)*. RFC 8785, 2020. <https://www.rfc-editor.org/rfc/rfc8785>

<!-- gf:references:end -->

## Related

[[Glossary]] · [[Threat Model]] · [[Cycle Evaluation]] ·
[Evidence is bound to plan, cycle, purpose and challenge](https://ifever.dev/en/rules/evidence-binding/) ·
[A deliberate confirmation closes the cycle](https://ifever.dev/en/rules/deliberate-confirmation/)
