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
  refused as `schema`. No plan, scenario or page of the defensive family ships yet (I0401 to I0423).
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
  (`bad_code`), and a window with `duress: true` needs a signature channel in its challenge
  (`duress_needs_signature_channel`).
- **What it proves.** A valid duress reply proves only that this signal was received for this
  challenge in this model. It proves no accusation, no crime and no legal fact; a hash or a
  signature adds nothing to that.
- **What it may reach** (static check S1b, runtime check R1b):
  - a class A notice, directly;
  - a class C release whose recipients are all named by the action, only through a friends'
    quorum on the duress path (`window→duress`, then `quorum→met`), never on the reply alone;
  - a simulated message to people the action names, under the same quorum;
  - **nothing else.** The list is exhaustive (owner, 2026-12-30): a duress path never publishes,
    grants access or hands over ownership, and no other notice follows it. A new effect is out of
    reach until somebody adds it to the list. An action both a duress route and a route on silence
    reach is refused (`mixed_duress_path`), and so is a challenge after a duress reply
    (`challenge_after_duress`): it would ask the person again in front of whoever forces them.
- **Its own track.** The first valid duress reply of a window, received in its time, opens a track
  that the engine walks from the window's `duress` edge, apart from the cycle the principal sees. Every event
  and intent of the track is marked `sealed`, and the trace carries its state in `duress`. The
  principal's own cycle goes on exactly as after a confirmation: the reply is recorded as a
  deliberate confirmation, the cycle closes confirmed, the next challenge arrives, and a later
  stand-down is answered the same way. `principal_view` is what the principal's device shows,
  and a test holds it equal for a duress reply and a confirmation, with and without a
  stand-down, over random logs too. Each window opens a track of its own, one at most.
- **Too late for the window.** A duress reply that comes after the window ended opens no track. It is
  recorded under the seal, and in everything the principal sees it is an ordinary late reply: it
  stands the cycle down just the same. A cycle that has moved on to the friends already asks for
  help; a second, hidden path to the same people would only race it.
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
  - The friends' quorum of the same track is not such a stop: fewer contacts than the rule asks for
    end nothing (`contact_below_corroboration` refuses a plan where they would).
  - When too few of the listed friends are left to reach the threshold, a wish to stop that nobody can
    corroborate any more pauses the track (`cancel.corroboration_undecided`).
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
  the action by revoking them.
- **Under semantics 1 nothing changes.** Every action is `plain`, a late code reply still
  stands a cycle down, and INV-011 holds as proved.

### 7. Revocation

- `Evidence::Revocation { verifier, issued_at, signature }` revokes a verifier's key for the
  rest of the plan. Its statement is `gf.revoke/v2 { plan, verifier, issued_at }`. It is bound
  to the plan id, not the digest, so it outlives every revision of the plan. It counts only
  from `issued_at` to one day after it, so one signed long ago and held back fires nothing.
- It is signed by:
  - the revoked key itself;
  - or, for a friend or coordinator, by the principal.
- A key that is revoked signs nothing more that counts, a revocation included: a revoked
  principal revokes nobody.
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
- **Who may speak for the data.** A status counts only from a coordinator whose key still holds when it
  arrives, and it vouches for nothing later than that moment. Every status that speaks of a moment is
  read: one that calls the data incomplete leaves the moment uncovered, whichever came first. A
  coordinator can therefore stop an effect that requires such data and can never push one through.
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

- A run still ends at its first effect. The duress reply's track is evaluated apart, and it too
  ends at its first effect, so a run gives at most one visible effect and one sealed one.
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
  that held, and two properties over random logs: no effect off its path, and nothing in the
  principal's view that a duress reply changes.
- Semantics 1: the plan digests and traces pinned in `crates/gf-engine/tests/fixtures.rs` are unchanged.
- Scenarios: none yet. The defensive family comes with its plans and pages.
- Formal: `formal/GrandFinale/GrandFinale/Duress.lean`, rows INV-020 to INV-023 in
  `formal/invariants.toml`; S1b is part of INV-018 (`Static.lean`).
