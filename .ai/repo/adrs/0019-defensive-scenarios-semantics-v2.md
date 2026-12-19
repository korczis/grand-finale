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
- **Date:** 2026-12-19
- **Order:** the owner's brief of 2026-12-19, "Grand Finale — obranné scénáře, jednotné šablony
  a fotorealistické ilustrace" (session d9c5357a-9355-4dbd-8bac-f5a2a81c54f7). It covers
  blackmail, duress, detention, threatened evidence, identity takeover and safe handover of
  control.
- **Measured at:** `76ee7226` (main).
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
- **What it proves.** A valid duress reply proves only that this signal was received for this
  challenge in this model. It proves no accusation, no crime and no legal fact; a hash or a
  signature adds nothing to that.
- **What it may reach** (static check S1b, runtime check R1b):
  - a class A notice;
  - a class C release whose recipients are all named by the action.
  - **Never class D.** A duress path never publishes.

### 4. Pinned content and recipients

- Under semantics 2, every document an effect releases carries `manifest_digest`: the sha256 of
  its synthetic content manifest.
- The plan digest covers effect kind, document, manifest digest, recipients, hold and
  coordination, so the authorization pins them all. A change to any of them after signing
  fails `bad_authorization`. Tests name the content and the recipient explicitly.
- A notice authorization never covers a release: they are distinct effects with distinct
  classes, and S1/S1a/S1b refuse a path that uses one for the other.

### 5. Publication is its own policy

- Under semantics 2, a class D effect needs a `publication` block on its action. It names:
  - `content_digest` (the approved text);
  - `preview` (a document id);
  - `decisive_after` (a duration after the hold starts);
  - `withdraw` (how a stand-down stops it).
- No default template carries a class D effect.
- These paths can never reach class D, under S1 (static) and R1 (runtime):
  - a path through `unknown`;
  - a path through `sos` or `duress`;
  - a path through an outage, a forged-evidence refusal or an undelivered notice.

### 6. Guarded stand-down

- Under semantics 2, an action on a path through `duress` must declare `stand_down`:
  - `plain`: today's rule. A signed cancel, or a valid late reply, at or before the end of the
    hold wins, and a tie goes to the stand-down.
  - `corroborated { friends, threshold }`: inside the hold, a cancel or a late reply stops the
    action only together with `threshold` `contact` attestations from the listed friends for
    this cycle. Until then the stand-down is recorded as `cancel.awaiting_corroboration`.
- **What `corroborated` does.** An ordinary reply alone is not read as proof that the pressure
  ended. The person keeps a way to stop an effect that has not run: the one agreed beforehand,
  with its cost (a friend must vouch) shown in the editor.
- **Under semantics 1 nothing changes.** Every action is `plain`, and INV-011 holds as proved.

### 7. Revocation

- `Evidence::Revocation { verifier, signature }` revokes a verifier's key for the rest of the
  plan. Its statement is `gf.revoke/v1 { plan, digest, verifier }`.
- It is signed by:
  - the revoked key itself;
  - or, for a friend or coordinator, by the principal.
- After it is received, evidence from that verifier is refused with
  `evidence.rejected.revoked`.
- A quorum never lowers its threshold to fit the identities that remain. With fewer eligible
  friends than the threshold, the quorum is `unknown`.
- **When revocation data is required.** A plan may declare `revocation: required`. Then an
  attestation or an ack counts only inside a span covered by
  `Evidence::RevocationStatus { from, to, complete }`; otherwise it is `unknown` with
  `evidence.revocation_unverified`.
- A pinned plan revision never outranks a received revocation.

### 8. Delivery states

- A simulated effect goes through these states:
  - `prepared`;
  - `started`;
  - `acknowledged`, `failed` or `unclear`.
- **A test injects them.** The scenario behaviour `delivery` takes one of:
  - `acknowledged`;
  - `failed`;
  - `unclear`;
  - `late_ack`.
- **After `unclear`** the engine never repeats the effect blindly. It records
  `effect.delivery_unclear` and waits for reconciliation evidence.
- **A fallback runs only when all three hold:**
  - the action declares it;
  - its recipients are a subset of the primary's;
  - its document is the same.
  It is recorded as `effect.fallback`.
- **A late acknowledgment** from the primary while the fallback runs is recorded as
  `effect.delivered_twice`. No page promises exactly-once delivery.

### 9. One effect per run stays

- A run still ends at its first effect.
- A scenario that needs several effects ships as separate single-effect variants. Each variant
  has its own plan, authorization, stand-down and trace.
- No page calls a composed pass functional until a later ADR implements and tests it.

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

- Static checks S1b and `needs_semantics_2`: `crates/gf-model/src/validate.rs`.
- Runtime checks R1b, corroborated stand-down, revocation and delivery states:
  `crates/gf-engine/src/eval.rs`.
- Scenarios: `fixtures/scenarios/defense-*.scenario.json`, pinned in
  `crates/gf-engine/tests/fixtures.rs`.
- Formal: `formal/GrandFinale/GrandFinale/Defense.lean`, rows INV-016 onwards in
  `formal/invariants.toml`.
