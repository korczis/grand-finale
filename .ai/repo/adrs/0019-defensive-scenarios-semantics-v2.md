---
schema: adr/v1
id: adr-0019
kind: adr
title: "Defensive scenarios: plan semantics 2 with duress replies, pinned content, guarded stand-downs, revocation and delivery states"
status: proposed
date: 2026-12-19
tags:
  - engine
  - product
provenance:
  origin: authored
---

# 19. Defensive scenarios: plan semantics 2

- **Status:** proposed. It becomes accepted when every rule below has its runtime check, its
  regression test and its row in `formal/invariants.toml`.
- **Date:** 2026-12-19; brought to the trunk by hand and corrected on 2027-01-02 (I0400).
- **Order:** the owner's brief of 2026-12-19, "Grand Finale — obranné scénáře, jednotné šablony
  a fotorealistické ilustrace" (session d9c5357a-9355-4dbd-8bac-f5a2a81c54f7). It covers
  blackmail, duress, detention, threatened evidence, identity takeover and safe handover of
  control.
- **Built so far:** decisions 1 to 4, 6, 7 and 9, in `gf-model`, `gf-engine` and the simulator. Not
  built: the publication block of decision 5 (I0543), the delivery states and the fallback of
  decision 8 (I0542) and the notice of an unverified state (I0541). A plan that uses any of them is
  refused as `schema`. The defensive family ships with its plans, scenarios and pages (I0401 to I0423), but for D18,
  whose subject is the delivery states and the fallback (I0420, waiting for I0542). D17 ends in a pause that tells
  nobody, because the notice it was written for is I0541.
- **Measured at:** `76ee7226` (main), before any of it was built.
  - The engine has no duress, distress or danger concept. Coercion is a stated non-goal
    (`registry/architecture.toml`, `docs/wiki/Threat-Model.md`).
  - The only close concept is the principal's signed SOS. It reaches only a class A notice
    (S1a, R1a).
  - A cancel and an SOS bind only the plan digest and the cycle.
  - Key revocation exists only as a Lean extension (INV-006, threat T09).
  - `Document` has no content digest.
  - An action ends the plan (`End::Effected`), so a run has at most one effect.
  - Every channel is simulated and every real adapter is inert.

## Context

A defensive plan exists for a person under pressure: someone who is being blackmailed, made to
answer, detained, or separated from their phone or account.

Five purposes are distinct policies, never steps of one countdown:

- calling private help;
- keeping evidence;
- handing over one bundle;
- limiting one permission;
- publishing approved content.

The engine, not the form, has to keep the person's decision. It must not mistake silence, an
outage or a forged reply for an attack, and it must not let any of them publish.

Two properties of the problem bound what any design can promise:

- **No authenticated message can tell a free choice from a coerced one.** A duress reply works
  only because the person agreed it beforehand, and an observer cannot see the difference.
  Whoever holds the device and the person can make them send either reply.
- **A runtime condition binds only the runtime.** An operator who holds the plaintext and a
  publishing credential can act outside it. Every page that shows such a plan says so.

## Decision

### 1. Versioned semantics; existing plans keep theirs

- `Plan` gains an optional `semantics` field. When it is absent the plan runs under semantics 1,
  exactly as today, and the field is not serialized, so every existing digest, trace and
  scenario stays byte-identical.
- Every new field below is optional, likewise omitted when absent, and accepted only under
  `semantics: 2`.
- Under semantics 1 the validator refuses any of these fields with `needs_semantics_2`.

### 2. Kinds of event stay apart

- The kinds are:
  - a reply (`confirmed`);
  - a duress reply (`duress`);
  - a friend's attestation;
  - an operational incident (`ChannelHealth`, delivery states);
  - `unknown`.
- There is no `danger` flag.
- A missed check-in is recorded as `elapsed` and never as a cause. A trace never names a cause
  of silence that no evidence gave.

### 3. Duress reply

- A window may declare `duress: true` (semantics 2). Its outcomes then include `duress`.
- **On the wire.** A duress reply is an ordinary `Response`. Its proof answers the statement
  `gf.duress/v1`, which binds the same fields as `gf.confirm/v1`:
  - plan id and digest;
  - cycle and nonce;
  - purpose and channel;
  - verifier and expiry.
  The engine first checks the proof against the confirmation and then against the duress
  statement. Every binding check of ADR 0007 applies to both:
  - a duress reply from another cycle, plan, purpose or channel is refused;
  - an expired, replayed or forged one is refused under the same reasons;
  - after the reason it carries `evidence.rejected.*`.
- **Only as a signature.** A code is derived from its statement, so whoever holds the plan
  computes the duress code as well as the confirmation code. A duress reply therefore counts
  only on a channel whose proof is a signature; on a code channel the duress proof is refused
  (`bad_code`), told like any other wrong code, and a window with `duress: true` needs a signature channel in its challenge
  (`duress_needs_signature_channel`).
- **What it proves.** A valid duress reply proves only that this signal was received for this
  challenge in this model. It proves no accusation, no crime and no legal fact; a hash or a
  signature adds nothing to that.
- **What it may reach** (static check S1b, runtime check R1b):
  - a class A notice, directly;
  - a class C release whose recipients are all named by the action, only through a friends'
    quorum on the duress path (`window→duress`, then `quorum→met`), that **follows** the
    reply, never on the reply alone. A quorum met before it says nothing of the danger it tells
    of, so it does not count, in the validator and again at runtime;
  - a simulated message to people the action names, under the same quorum;
  - **nothing else.** The list is exhaustive (owner, 2026-12-30): a duress path never publishes,
    grants access or hands over ownership, and no other notice follows it. A new effect is out of
    reach until somebody adds it to the list. An action both a duress route and a route on silence
    reach is refused (`mixed_duress_path`), and so is a challenge after a duress reply
    (`challenge_after_duress`): it would ask the person again in front of whoever forces them.
- **Its own track.** A valid duress reply opens a track
  that the engine walks from the window's `duress` edge, apart from the cycle the principal sees. Every event
  and intent of the track is marked `sealed`, and the trace carries its state in `duress`. The
  principal's own cycle goes on exactly as after a confirmation: the reply is recorded as a
  deliberate confirmation, the cycle closes confirmed, the next challenge arrives, and a later
  stand-down is answered the same way. `principal_view` is what the principal's device shows,
  and a test holds it equal for a duress reply and a confirmation, with and without a
  stand-down, over random logs too. What the view says of an acknowledgment or an attestation that
  the track moved is that it arrived: no position, time or detail of a sealed entry is in it.
- **One help at a time.** A run has one track open at most. A duress reply that comes while help
  is under way joins it (`duress.help_is_under_way`): it starts nothing and stops nothing. When the
  track ended, with a notice or without an effect, a duress reply to another question, or on another
  channel, opens another; the same reply sent again does not. An
  acknowledgment of a round of the earlier help disputes none of the later one
  (`coordination.another_round`).
- **What can come twice.** A guarded effect after a duress reply is given at most once in a run,
  whatever the number of replies, windows and cycles: what is handed over cannot be handed over
  again. A notice is given once in a cycle, so a duress reply in a later cycle is a new alarm and is
  told again (I0544; an earlier text let the first notice use up the run, and a later alarm was told
  to nobody). *The limit:* when everything a duress reply leads to was given, a later one starts
  nothing and nobody is told (`duress.help_was_given`), while the person's screen shows a
  confirmation as always. A plan that should raise an alarm each time leads its duress reply to a
  notice.
- **The same friends twice.** A plan where the confirmed edge and the `duress` edge of a window lead
  to one attestation is refused (`duress_shares_friends`): what the step asks would show which
  reply it was.
- **Friends asked after the reply.** A quorum on the track counts an attestation asked for on the track. A
  plan whose quorum after a duress reply counts friends asked before it is refused
  (`duress_needs_fresh_attestation`): the runtime counts none of their words there, so the help could
  never come (I0545).
- **Too late for the window.** A duress reply that comes after the window ended asks for help like one
  that came in time: it opens a track under the same conditions, with a quorum of its own. In
  everything the principal sees it is an ordinary late reply, which stands the visible cycle down.
  *Decided here and reported to the owner:* an earlier text let such a reply only call the visible
  cycle off, so a person who said they were coerced stopped their own help.
- **Sent twice.** An ordinary reply after a duress reply with the same bindings is told as a repeat,
  as it would be after an ordinary one. Otherwise whoever holds the device could find out which was
  sent by asking for another answer.
- **Precedence.** A valid duress reply outranks a confirmation received earlier in the same
  window: the confirmation may be a code anyone holding the plan computed. A stand-down
  received before the duress reply stops nothing on its track.
- **What someone holding the device can and cannot tell.**
  - They can tell the replies apart on the wire. The signature verifies against exactly one of
    the two statements, under the public key the plan carries. This design does not hide which
    reply was sent from anyone who reads it as sent and holds the plan.
  - They cannot tell from anything the plan shows the principal afterwards. The state, the
    cycles, the next challenge and the answer to a cancel are the same as after a
    confirmation.
  - They can see what others receive. The friends are asked to attest and the coordinators to
    acknowledge, and someone who watches those people sees it.
  - A design that hides the reply itself, a sealed or memorised-secret proof that only the
    evaluator can tell from a confirmation, is recorded as I0425. Until it lands, no page may
    claim that a duress reply is undetectable.

### 4. Pinned content and recipients

- Under semantics 2, every document an effect releases carries `manifest_digest`: the sha256 of
  its synthetic content manifest.
- The plan digest covers effect kind, document, manifest digest, recipients, hold and
  coordination, so the authorization pins them all. A change to any of them after signing
  fails `bad_authorization`. Tests name the content and the recipient explicitly.
- A notice authorization never covers a release: they are distinct effects with distinct
  classes, and S1/S1a/S1b refuse a path that uses one for the other.

### 5. Publication is its own policy

> Not built (I0543). Under semantics 2 every class D effect is refused (`needs_publication`), in the
> validator and again at runtime.

- Under semantics 2, a class D effect needs a `publication` block on its action. It names:
  - `content_digest` (the approved text);
  - `preview` (a document of the plan whose manifest is pinned);
  - `approval`: the principal's own signature over `gf.publish/v1 { plan, action,
    content_digest, preview_digest }`, distinct from the plan's authorization;
  - `decisive_after` (a duration after the hold starts);
  - `withdraw` (how a stand-down stops it).
- No default template carries a class D effect.
- These paths can never reach class D, under S1 (static) and R1 (runtime):
  - a path through `unknown`;
  - a path through `sos` or `duress`;
  - a cycle with a refused piece of evidence, an outage, or an escalation notice whose
    delivery failed or is unclear.

### 6. Guarded stand-down

- Under semantics 2, an action on a path through `duress` must declare
  `stand_down: corroborated { friends, threshold }` (`needs_corroborated_stand_down`). A path
  without duress keeps `plain` (`corroborated_off_duress` refuses the other).
  - `plain`: today's rule. A signed cancel, or a signed late reply, at or before the end of the
    hold wins, and a tie goes to the stand-down.
  - `corroborated`: a stand-down stops the action only together with `threshold`
    corroborations from the listed friends. Until then it is recorded as
    `cancel.awaiting_corroboration`; a late reply is told with the time it came and when the
    window was decided.
  - The friends can also end the track by themselves: their attestations of `contact` close it, as on
    silence, and no wish of the principal is needed for that. It takes at least as many as the rule
    asks for (`contact_below_corroboration` refuses a plan where fewer would).
  - When too many of the listed friends gave up their own keys to reach the threshold, or enough spoke
    and no revocation data covers their words, a wish to stop pauses the track
    (`cancel.corroboration_undecided`). A friend's key that the principal's key took away does not count
    here: a key that made corroboration impossible gains nothing by it, and the effect goes on.
  - The rule holds only on a path through `duress`. On silence a plain stand-down stops the action
    whatever the action declares, so nobody loses the stop they have today.
- **What counts as a stand-down under semantics 2.**
  - A cancel signs `gf.cancel/v2 { plan, digest, cycle, nonce, expires_at }`. The nonce is one
    of the cycle's challenge nonces, and a cancel that arrives before that challenge was issued is
    refused (`challenge_not_issued`). **It can still be signed ahead:** a nonce is derived from the
    plan, so whoever holds the plan and the key can compute the nonces of cycles to come. What
    bounds such a cancel is its expiry, at most one day after it arrives (`expires_too_late`); a
    cancel past its expiry is refused. An earlier text of this decision claimed that a cancel
    cannot be signed before its challenge exists. That was wrong.
  - A plan whose guarded effect leaves the person no channel to sign on is refused
    (`no_signed_stand_down`).
  - A late reply stands a cycle down only as a signature (`code_is_not_a_stand_down`).
  - A corroboration signs `gf.corroborate/v1 { plan, digest, cycle, action, nonce, friend,
    expires_at }`. It is not an attestation; a signature over an attestation statement
    corroborates nothing. Under `revocation: required` it counts once complete revocation
    data covers it. Each is read once, and one whose friend's key was revoked before the hold ended
    counts no more.
- **On a duress reply's track.** A stand-down the principal's key gives in any node before the
  action waits for the action's corroboration. A revocation the principal's key signs after
  the reply is read as such a stand-down and binds nothing on the track: the coordinators and
  friends the action needs keep their keys there. A coerced principal therefore cannot stop
  the action by revoking them. **The limit:** a revocation signed *before* the reply still binds for the
  quorum and the rounds. Whoever had the key before the reply could leave too few friends or
  coordinators for the help to come about; nothing tells such a revocation from an honest one.
- **Silence needs a way to stop.** Under semantics 2 a window counts silence before a guarded effect only
  when a channel the principal's own key can sign on was healthy for the whole of it; otherwise it
  is `unknown`, which pauses. Without one, both late codes are refused and the person has no reply
  left that stops the plan. A window that leads only to notices needs no such channel.
  *The cost (I0546):* when a plan has one channel the person signs on, an outage of it for an hour
  anywhere in the window makes the silence `unknown`. The plan then pauses until a new revision is
  signed, and the engine tells nobody, so a person who really is in trouble gets no help from
  it. The pause stays, for an unknown must not reach an effect (I0541 records the notice that would
  tell somebody). The validator warns of such a plan (`single_stop_channel`); a second signature
  channel on another service is what lowers the risk.
- **Under semantics 1 nothing changes.** Every action is `plain`, a late code reply still
  stands a cycle down, and INV-011 holds as proved.

### 7. Revocation

- **Who speaks of the data.** Under `revocation: required` only a coordinator that some action of the plan
  asks may say whether the data is complete. One the plan lists and no action names is refused
  (`evidence.rejected.coordinator_not_named`), so it neither vouches nor blocks (I0548).

- `Evidence::Revocation { verifier, issued_at, signature }` revokes a verifier's key for the
  rest of the plan. Its statement is `gf.revoke/v2 { plan, verifier, issued_at }`. It is bound
  to the plan id, not the digest, so it outlives every revision of the plan. It counts only
  from `issued_at` to one day after it, so one signed long ago and held back fires nothing.
- It is signed by:
  - the revoked key itself;
  - or, for a friend or coordinator, by the principal.
- A key that is revoked signs nothing more that counts, a revocation included: a revoked
  principal revokes nobody. One exception: after the principal's key revoked somebody, that
  person's own later revocation still counts. The track of a duress reply does not read the
  principal's, and a key its holder gave up must bind there too.
- **During the hold.** At the end of the hold the acknowledgments and the words of every quorum on the
  path are counted again, by what is then known of their keys. An acknowledgment of the round that
  agreed which comes after the agreement, before that round's deadline, counts there too
  (`coordination.ack_in_hold`): one coordinator who gives up a key does not pause an action that enough
  others stand for (I0547). A coordinator who votes to hold that round, before or after saying proceed,
  stands in for nobody. Such a vote counts only before the round's own deadline: one cast later in the
  hold is not read, though the coordinator can still revoke its key. From a coordinator on whom the
  agreement already stands it changes nothing (I0550). With too few left the action pauses
  (`hold.word_taken_back`), on silence and on the track alike.
- After it is received, evidence from that verifier is refused with
  `evidence.rejected.revoked`, and counts among the window's refusals. A revoked friend is
  asked nothing more.
- **The principal's own key (a deviation from the review's B2, decided here).** The review
  asked that the principal's key never revoke itself. It may, because a seized phone needs a
  way to stop speaking for its owner (D13). The revocation is a lock, not a lever:
  - every later entry the principal's key signs is refused;
  - silence proves nothing any more, so a guarded effect on the silence path pauses with
    `principal.revoked` (review M1), while a class A notice of lost contact may still go;
  - while a duress reply's track is open, the revocation is a stand-down that waits for
    corroboration.
  Whoever holds the phone and its key reaches the same lost-contact notice by revoking it, and
  nothing more. There is no way back on this branch: a new key needs a revision signed by the
  revoked one. A recovery key is I0424.
- A quorum never lowers its threshold to fit the identities that remain. With fewer eligible
  friends than the threshold, the quorum is `unknown`.
- **When revocation data is required.** A plan may declare `revocation: required`. Then an
  attestation, an ack or a corroboration counts only inside a span covered by
  `Evidence::RevocationStatus { issuer, from, to, complete, signature }`, signed by one of the
  plan's coordinators over `gf.revocation_status/v1`; otherwise it waits, with
  `evidence.revocation_unverified`.
- **Who may speak for the data.** A status counts only from a coordinator whose key holds when it
  arrives and still holds at the moment of judging, so an incomplete one lapses with its issuer's key. It
  speaks of no moment later than its own arrival, whatever its `to` says. Every status that
  speaks of a moment is read, and one that calls the data incomplete leaves the moment uncovered,
  whichever came first.
- **How many must vouch.** As many distinct coordinators as the plan's most demanding action needs
  acknowledgments. One coordinator can therefore stop an effect that requires such data, for as long as
  its key holds. It cannot push one through alone in a plan whose actions need two or more
  acknowledgments. In a plan with one coordinator, or with a threshold of 1, that one vouches
  alone, as it agrees alone. The price is that too few reporting coordinators
  pause a plan that asked for such data.
- **A word too many.** A friend's word that no data covers undoes no quorum the covered words meet.
- **A revision.** Under semantics 2 a revision after the first names its parent's digest
  (`needs_parent_digest`). `validate_revision(prev, next)` refuses:
  - another plan (`revision_other_plan`);
  - a parent other than `prev` (`revision_parent_mismatch`);
  - a revision that is not the next one (`revision_not_next`);
  - a lower semantics (`semantics_downgrade`);
  - an authorization that does not verify under `prev`'s principal key
    (`revision_not_signed_by_parent`).
  The host calls it before it accepts a revision; the engine evaluates one revision. A
  revision accepted while a duress reply's track is open is not yet bound to that track. This
  is I0426, and until it lands, no page may claim that a revision cannot end a duress action.

### 8. Delivery states

> Not built (I0542). A plan with a `fallback` is refused as `schema`.

- A simulated effect goes through these states:
  - `prepared`, when the coordinators agree;
  - `started`, when the hold ends;
  - `acknowledged`, `failed` or `unclear`.
- **A test injects them.** The scenario behaviour `delivery` takes one of:
  - `acknowledged`;
  - `failed`;
  - `unclear`;
  - `late_ack`.
  The friends' escalation notices get delivery reports too.
- **After `unclear`** the engine never repeats the effect blindly. It records
  `effect.delivery_unclear` and waits for reconciliation evidence. A later `failed` report
  reconciles it as failed.
- **A fallback is a new effect with its own deadline.** It runs only when all of these hold:
  - the action declares it;
  - its recipients are a subset of the primary's;
  - its document is the same;
  - the failure is reported within `fallback.within` of the start (default one day,
    bounded to 10 minutes .. 7 days); a later one gives `effect.fallback_expired`;
  - under a plain stand-down, no stand-down came between the start and the failure
    (`effect.fallback_withheld`).
  It is recorded as `effect.fallback`.
- **A late acknowledgment** from the primary while the fallback runs is recorded as
  `effect.delivered_twice`. No page promises exactly-once delivery.
- A delivery report names an effect id (`fx-` and 16 hex digits). Text from the log reaches
  the trace only once the plan names it.

### 9. One effect per run stays

- A run still ends at its first effect. The duress replies of a run are read apart, in the order of the
  log over all its cycles, and the help they ask for also ends at its first effect. So a run gives
  at most one visible effect and one sealed one, in whatever cycles the replies came.
- A scenario that needs several effects ships as separate single-effect variants. Each variant
  has its own plan, authorization, stand-down and trace.
- No page calls a composed pass functional until a later ADR implements and tests it.
- **Why the effect was given** is derived from the path it took: verified silence keeps the
  semantics 1 words, and a duress path says so.
- **A notice of an unverified state** (`reason: unverified`) is not built (I0541). It is to be a class A notice that
  only an `unknown` edge reaches. It says that contact cannot be verified, never that a
  check-in was missed. Semantics 1 keeps refusing every effect after `unknown`.
- **The settle time.** With no channel reports, a window decides `unknown` one hour
  (`HEALTH_SETTLE`) after it ends, so reports for its last moments can still arrive. It is not
  scaled to the window: semantics 1 traces pin it. For the 3-hour window of D05 it is a third
  more.

### 10. What the copy may claim

- Every defensive page states, from the registry:
  - the capability status;
  - what is simulated;
  - the stated limits.
- The status is derived from the adapter registry and the scenario run, never typed:
  - `designed`;
  - `simulated` (the engine runs it and the trace is pinned);
  - `operational` (a real adapter is verified; none is today).
- A photograph or an article never changes a status.
- The copy never promises:
  - that the system will save anyone;
  - that it detects coercion;
  - that a publication cannot be stopped;
  - that a discreet mode cannot be detected.

## Consequences

- The defensive family runs on the existing engine, registries, templates and site.
- Plans under semantics 1, their digests and their traces do not change. The pinned traces in
  `crates/gf-engine/tests/fixtures.rs` prove it.
- Coercion stays out of scope as a thing the system detects. A duress reply is a signal the
  person sends, not a detection.
- The limits are part of the product text:
  - one effect per run;
  - simulated channels;
  - inert adapters;
  - browser storage that keeps no watch while the browser sleeps.

## Evidence (filled as it lands)

- Static checks S1b, `needs_semantics_2` and the rest of the codes: `crates/gf-model/src/validate.rs`
  and `passes.rs`; each code has its refused plan in `crates/gf-model/tests/every_refusal.rs`, and
  every combination of outcomes is judged in `crates/gf-model/tests/passes.rs`.
- Runtime checks R1b, the corroborated stand-down and revocation: `crates/gf-engine/src/eval.rs`.
- Tests: `crates/gf-engine/tests/defense.rs`. They cover each finding of the reviews of this semantics
  that held, and three properties over random logs: no effect off its path, nothing in the
  principal's view that a duress reply changes, and nothing there that the answers to its track change.
- Semantics 1: the plan digests and traces pinned in `crates/gf-engine/tests/fixtures.rs` are unchanged,
  and `crates/gf-engine/tests/semantics_1.rs` holds the digest of 200 random runs computed on the trunk before.
- Scenarios: `fixtures/scenarios/defense-*.scenario.json`, one main run and one refused run for each scenario, checked by
  `cargo test -p gf-engine` and by every build of the site. Every exception a page of the family claims is a run of
  `registry/exceptions.toml`.
- Pages: the block `defense` of `registry/use_cases.toml`, judged by `xtask/src/defense.rs`; the status, the effect, its
  recipients, the track and the warning `single_stop_channel` are derived from the plan and its run.
- Formal: `formal/GrandFinale/GrandFinale/Duress.lean`, rows INV-020 to INV-023 in
  `formal/invariants.toml`; S1b is part of INV-018 (`Static.lean`).
