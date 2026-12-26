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
| `cancel` | `cycle`, `signature` | No; it stands the cycle down. |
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
- **Keys do not expire and cannot be revoked** in the engine (the recorded gap of INV-006 in
  `formal/invariants.toml`).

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
