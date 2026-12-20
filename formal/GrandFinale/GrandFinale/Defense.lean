/-!
# Plan semantics 2 (ADR 0019): INV-016 .. INV-023

A self-contained model of the decisions semantics 2 adds to the engine, over natural numbers and
booleans, core Lean only. It does not import the semantics 1 model (`Eval.lean`): every
definition here names the Rust function it abstracts, and every theorem is about this model.

**Assumptions, stated once.**
- Signatures and confirmation codes are modelled by `Proof`: a proof is valid for exactly the
  statement kind and the context it was made for (unforgeability is assumed, not proved; the
  engine relies on Ed25519 and SHA-256 for it).
- A path is the set of outcomes a cycle took, as `validate.rs` `path_refusal` reads its flags.
- `Run.hold` is the effective hold: for a publication, the larger of the hold and its decisive
  moment (`eval.rs` `Ev::action`).
- Times are receive times assigned by the host; the log is append-only and monotonic
  (`Ingest.lean` holds that part for semantics 1).
- `Run.contacts` holds one receive time per listed friend whose contact attestation verified
  for the cycle (the engine counts a friend once and refuses an unlisted one).

**What it does not cover.** The Rhai policies, the channel health and late outages (modelled for
semantics 1 in `Health.lean`), the coordination rounds themselves (`agreed` is taken as given:
coordinator agreement is an assumption here, not a result), the acknowledgments under
`revocation: required`, the simulator, and every real carrier: all carriers are simulated and
every real adapter is inert. A theorem here proves a property of this model; it is not a claim
that the product is formally safe.

**Limits after the security review of I0400**, each held by a Rust test instead:
- Unforgeable proofs say nothing about indistinguishability: on the wire a signature verifies
  against exactly one of the two statements (ADR 0019 decision 3, I0425). The duress reply's
  sealed track and the equality of `principal_view` are tested in `defense.rs`, not modelled.
- A code is modelled as a proof like a signature; `checkResponse` takes the channel's kind, and a
  duress reply counts only on a signature channel.
- Revisions (`validate_revision`), the freshness of a revocation and its binding to the plan id,
  the principal's self-revocation as a lock, and a principal-signed revocation read as a
  stand-down on a duress track are not modelled.
- The rule that an action on a duress path takes only a corroborated stand-down is the
  validator's (`needs_corroborated_stand_down`); `gates` here asks only for some rule.
-/

namespace GrandFinale

namespace Defense

/-- The bindings of a challenge a reply answers (`eval.rs` `check_response`): plan digest,
cycle, nonce, purpose, channel, verifier and expiry. -/
structure Ctx where
  digest : Nat
  cycle : Nat
  nonce : Nat
  purpose : Nat
  channel : Nat
  verifier : Nat
  expiry : Nat
  deriving DecidableEq, Repr

/-- The two statements a reply can prove: `gf.confirm/v1` and `gf.duress/v1`. -/
inductive Stmt where
  | confirm
  | duress
  deriving DecidableEq, Repr

/-- An abstract proof: valid for exactly the statement and the context it was made for. -/
structure Proof where
  stmt : Stmt
  ctx : Ctx
  deriving DecidableEq, Repr

inductive Reply where
  | confirmed
  | duress
  | refused
  deriving DecidableEq, Repr

/-- `eval.rs` `Ev::check_response`: the bindings first, then the proof against the confirmation,
then, where the window takes one, against the duress statement. -/
def checkResponse (expected : Ctx) (takesDuress signed : Bool) (claimed : Ctx) (p : Proof) :
    Reply :=
  if claimed = expected then
    if p = ⟨.confirm, expected⟩ then .confirmed
    else if takesDuress = true ∧ signed = true ∧ p = ⟨.duress, expected⟩ then .duress
    else .refused
  else .refused

inductive Notice where
  | sos
  | contactLost
  | duress
  | unverified
  deriving DecidableEq, Repr

/-- The effects of a plan: a class A notice, a class C release, a class D publication. -/
inductive Eff where
  | notice (r : Notice)
  | release
  | publish
  deriving DecidableEq, Repr

inductive Cls where
  | a
  | c
  | d
  deriving DecidableEq, Repr

/-- `plan.rs` `Effect::class`: derived from the effect, never declared. -/
def Eff.cls : Eff → Cls
  | .notice _ => .a
  | .release => .c
  | .publish => .d

/-- The outcomes a path took: `validate.rs` `path_refusal`'s flags. -/
structure Path where
  elapsed : Bool
  met : Bool
  unknown : Bool
  sos : Bool
  duress : Bool
  deriving DecidableEq, Repr

/-- `validate.rs` `path_refusal` is `none`: S1, S1a and S1b. -/
def allowed : Eff → Path → Bool
  | .notice .duress, p => p.duress && !p.sos && !p.unknown
  | .notice .sos, p => p.sos && !p.unknown
  | .notice .contactLost, p => p.elapsed && !p.sos && !p.unknown
  | .notice .unverified, p => p.unknown && !p.sos && !p.duress
  | .release, p => !p.sos && !p.unknown && p.met && (p.duress || p.elapsed)
  | .publish, p => !p.sos && !p.duress && !p.unknown && p.elapsed && p.met

inductive StandDown where
  | plain
  | corroborated (k : Nat)
  deriving DecidableEq, Repr

/-- An action node under semantics 2: its effect, its stand-down rule and whether it declares a
publication policy. -/
structure Action where
  eff : Eff
  standDown : Option StandDown
  publication : Bool
  deriving Repr

/-- What one cycle brought to an action. -/
structure Run where
  /-- `validate.rs`: `AuthState::Valid`. -/
  authorized : Bool
  sem2 : Bool
  path : Path
  /-- When the action started (its first coordination round opened). -/
  start : Nat
  /-- When the coordinators agreed, if they did. -/
  agreed : Option Nat
  hold : Nat
  /-- A refused piece of evidence or a late outage in this cycle. -/
  tainted : Bool
  /-- Receive times of valid stand-downs: signed cancels and valid late replies. -/
  cancels : List Nat
  /-- Receive times of verified contact attestations of listed friends, one per friend. -/
  contacts : List Nat
  /-- Listed friends whose key was not revoked by the end of the hold. -/
  eligible : Nat
  deriving Repr

inductive Outcome where
  | effected (t : Nat)
  | cancelled
  | paused
  | pending
  deriving DecidableEq, Repr

/-- `eval.rs` `Ev::action`, before the rounds: R1, R1b and the publication policy. -/
def gates (a : Action) (r : Run) : Bool :=
  r.authorized && allowed a.eff r.path
    && !(r.sem2 && r.path.duress && a.standDown.isNone)
    && !(r.sem2 && a.eff.cls == .d && (!a.publication || r.tainted))

def within (lo hi t : Nat) : Bool := decide (lo ≤ t) && decide (t ≤ hi)

/-- A plain stand-down: one received from the action's start to the end of the hold, a tie
included (`Ev::stop_among`). -/
def plainStops (lo hi : Nat) (cs : List Nat) : Bool := cs.any (within lo hi)

/-- A corroborated stand-down: one received in the same span, with `k` contact attestations of
listed friends (`Ev::corroborated`). -/
def corrStops (lo hi k : Nat) (cs atts : List Nat) : Bool :=
  cs.any (within lo hi) && decide (k ≤ (atts.filter (within lo hi)).length)

/-- `eval.rs` `Ev::action` after the rounds agreed: the hold, the stand-down rule, the effect.
A stand-down that waits for friends who can no longer vouch pauses. -/
def act (a : Action) (r : Run) (now : Nat) : Outcome :=
  if gates a r then
    match r.agreed with
    | none => .paused
    | some ag =>
      match a.standDown with
      | some (.corroborated k) =>
        if corrStops r.start (ag + r.hold) k r.cancels r.contacts then .cancelled
        else if now ≤ ag + r.hold then .pending
        else if plainStops r.start (ag + r.hold) r.cancels && decide (r.eligible < k) then .paused
        else .effected (ag + r.hold)
      | _ =>
        if plainStops r.start (ag + r.hold) r.cancels then .cancelled
        else if now ≤ ag + r.hold then .pending
        else .effected (ag + r.hold)
  else .paused

/-- Complete revocation data over `[lo, hi)`, received at `recv`. -/
structure Status where
  lo : Nat
  hi : Nat
  recv : Nat
  complete : Bool
  deriving Repr

/-- `eval.rs` `Ev::revocation_covered`: complete data received at or after `a`, by `upTo`,
covers `a`. -/
def covered (ss : List Status) (a upTo : Nat) : Bool :=
  ss.any fun s => s.complete && decide (s.lo ≤ a) && decide (a < s.hi) && decide (a ≤ s.recv)
    && decide (s.recv ≤ upTo)

/-- The quorum node under semantics 2: `none` is `unknown`. Fewer eligible friends than the
threshold is unknown (never a lower threshold), and under `revocation: required` an uncovered
attestation of no contact is unknown. -/
def quorum (required : Bool) (ss : List Status) (t need eligible : Nat) (noContact : List Nat) :
    Option Bool :=
  if eligible < need then none
  else if required && noContact.any (fun a => !covered ss a t) then none
  else some (decide (need ≤ noContact.length))

/-- Ingest under semantics 2 (`evaluate_with`): an entry signed by a key revoked earlier in the
log is refused. A revocation is `(verifier, position)`. -/
def accepted (revocations : List (Nat × Nat)) (signer pos : Nat) : Bool :=
  !(revocations.any fun r => r.1 == signer && decide (r.2 < pos))

inductive Delivery where
  | acknowledged
  | failed
  | unclear
  deriving DecidableEq, Repr

/-- `eval.rs` `Ev::deliver`: the first report decides; a declared fallback runs only after a
failure, never after an unclear report. -/
def fallbackRuns (declared : Bool) : List Delivery → Bool
  | [] => false
  | first :: _ => declared && first == .failed

end Defense

open Defense

/-- What the gates of `act` give. -/
theorem gates_spec {a : Action} {r : Run} (hg : gates a r = true) :
    r.authorized = true ∧ allowed a.eff r.path = true ∧
    (r.sem2 = true → r.path.duress = true → a.standDown ≠ none) ∧
    (r.sem2 = true → a.eff.cls = .d → a.publication = true ∧ r.tainted = false) := by
  simp only [gates, Bool.and_eq_true, Bool.not_eq_true'] at hg
  obtain ⟨⟨⟨h1, h2⟩, h3⟩, h4⟩ := hg
  refine ⟨h1, h2, ?_, ?_⟩
  · intro hs hd hn
    simp [hs, hd, hn] at h3
  · intro hs hc
    cases hp : a.publication <;> cases ht : r.tainted <;> simp_all

/-- The plain branch of `act`: an effect at the end of the hold, after it, with no stand-down
in the span. -/
theorem plain_tail {lo hi now he : Nat} {cs : List Nat}
    (h : (if plainStops lo hi cs = true then Outcome.cancelled
      else if now ≤ hi then Outcome.pending else Outcome.effected hi) = .effected he) :
    he = hi ∧ hi < now ∧ ∀ t ∈ cs, ¬ (lo ≤ t ∧ t ≤ hi) := by
  split at h
  · cases h
  · rename_i hp
    split at h
    · cases h
    · rename_i hn
      cases h
      refine ⟨rfl, by omega, ?_⟩
      intro t ht hw
      apply hp
      simp only [plainStops, List.any_eq_true, within, Bool.and_eq_true, decide_eq_true_eq]
      exact ⟨t, ht, hw⟩

/-- **INV-016 No defensive effect without its authorization.**
Models `crates/gf-engine/src/eval.rs` fn `Ev::action` under semantics 2. An effect implies a
valid authorization, a path S1/S1b allow, a stand-down rule on a duress path, a publication
policy and an untainted cycle for class D, an agreement, the end of the hold strictly before
`now`, and, under the plain rule, no stand-down from the action's start to the end of the hold. -/
theorem inv016_no_defensive_effect_without_authorization {a : Action} {r : Run} {now he : Nat}
    (h : act a r now = .effected he) :
    r.authorized = true ∧ allowed a.eff r.path = true ∧
    (r.sem2 = true → r.path.duress = true → a.standDown ≠ none) ∧
    (r.sem2 = true → a.eff.cls = .d → a.publication = true ∧ r.tainted = false) ∧
    ∃ ag, r.agreed = some ag ∧ he = ag + r.hold ∧ ag + r.hold < now ∧
      ((a.standDown = none ∨ a.standDown = some .plain) →
        ∀ t ∈ r.cancels, ¬ (r.start ≤ t ∧ t ≤ ag + r.hold)) := by
  unfold act at h
  split at h
  · rename_i hg
    obtain ⟨hau, hal, hsd, hpub⟩ := gates_spec hg
    refine ⟨hau, hal, hsd, hpub, ?_⟩
    cases hag : r.agreed with
    | none => rw [hag] at h; cases h
    | some ag =>
      rw [hag] at h
      simp only at h
      refine ⟨ag, rfl, ?_⟩
      cases hs : a.standDown with
      | none =>
        rw [hs] at h
        obtain ⟨h1, h2, h3⟩ := plain_tail h
        exact ⟨h1, h2, fun _ => h3⟩
      | some sd =>
        rw [hs] at h
        cases sd with
        | plain =>
          obtain ⟨h1, h2, h3⟩ := plain_tail h
          exact ⟨h1, h2, fun _ => h3⟩
        | corroborated k =>
          simp only at h
          split at h
          · cases h
          · split at h
            · cases h
            · rename_i hn
              split at h
              · cases h
              · cases h
                refine ⟨rfl, by omega, ?_⟩
                intro hx
                rcases hx with hx | hx <;> cases hx
  · cases h

/-- **INV-017 A duress reply never publishes (S1b), an SOS only warns, unknown only says so.**
Models `crates/gf-model/src/validate.rs` fn `path_refusal` (and its runtime twin in
`Ev::action`): on a path through `duress` the effect is class A or C, never D, and class C only
through the friends' quorum; on a path through `sos` it is class A; a path through `unknown`
reaches only the class A notice that contact cannot be verified. -/
theorem inv017_duress_never_publishes {e : Eff} {p : Path} (h : allowed e p = true) :
    (p.duress = true → e.cls ≠ .d) ∧ (p.duress = true → e.cls = .c → p.met = true) ∧
    (p.sos = true → e.cls = .a) ∧ (p.unknown = true → e = .notice .unverified) := by
  cases e with
  | notice r =>
    cases r <;> simp_all [allowed, Eff.cls]
  | release => simp_all [allowed, Eff.cls]
  | publish => simp_all [allowed, Eff.cls]

/-- **INV-018 A reply for a wrong context is refused.**
Models `crates/gf-engine/src/eval.rs` fn `Ev::check_response`: a reply whose bindings differ
from the challenge (another plan digest, cycle, nonce, purpose, channel, verifier or expiry) is
refused, so is a proof made for another context, a window that agreed no duress reply never
reads one, a code channel never carries one, and a confirmation's proof is never read as
duress. -/
theorem inv018_wrong_context_is_refused (expected claimed : Ctx) (d s : Bool) (p : Proof) :
    (claimed ≠ expected → checkResponse expected d s claimed p = .refused) ∧
    (p.ctx ≠ expected → checkResponse expected d s claimed p = .refused) ∧
    checkResponse expected false s claimed p ≠ .duress ∧
    checkResponse expected d false claimed p ≠ .duress ∧
    (p.stmt = .confirm → checkResponse expected d s claimed p ≠ .duress) := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · intro h
    simp [checkResponse, h]
  · intro h
    have h1 : p ≠ ⟨.confirm, expected⟩ := fun h' => h (by rw [h'])
    have h2 : p ≠ ⟨.duress, expected⟩ := fun h' => h (by rw [h'])
    simp [checkResponse, h1, h2]
  · unfold checkResponse
    by_cases h1 : claimed = expected <;> by_cases h2 : p = ⟨.confirm, expected⟩ <;>
      simp [h1, h2]
  · unfold checkResponse
    by_cases h1 : claimed = expected <;> by_cases h2 : p = ⟨.confirm, expected⟩ <;>
      simp [h1, h2]
  · intro hs
    have h2 : p ≠ ⟨.duress, expected⟩ := fun h' => by rw [h'] at hs; exact Stmt.noConfusion hs
    unfold checkResponse
    by_cases h1 : claimed = expected <;> by_cases h3 : p = ⟨.confirm, expected⟩ <;>
      simp [h1, h2, h3]

/-- **INV-019 A missing required piece of evidence blocks the effect.**
Models `crates/gf-engine/src/eval.rs` the quorum node under semantics 2 (fns
`Ev::revoked_by`, `Ev::revocation_covered`): a met quorum implies at least as many eligible
friends as the threshold, which is never lowered, and, under `revocation: required`, complete
revocation data covering every counted attestation of no contact. Otherwise the quorum is
unknown, and unknown reaches no action (INV-017). -/
theorem inv019_missing_required_evidence_blocks {req : Bool} {ss : List Status}
    {t need eligible : Nat} {nc : List Nat}
    (h : quorum req ss t need eligible nc = some true) :
    need ≤ eligible ∧ need ≤ nc.length ∧ (req = true → ∀ a ∈ nc, covered ss a t = true) := by
  unfold quorum at h
  by_cases h1 : eligible < need
  · simp [h1] at h
  · by_cases h2 : (req && nc.any (fun a => !covered ss a t)) = true
    · simp [h1, h2] at h
    · simp only [h1, h2, ite_false, Bool.false_eq_true] at h
      simp only [Option.some.injEq, decide_eq_true_eq] at h
      refine ⟨by omega, h, ?_⟩
      intro hr a ha
      simp only [hr, Bool.true_and, Bool.not_eq_true', List.any_eq_true] at h2
      cases hc : covered ss a t
      · exact absurd ⟨a, ha, hc⟩ h2
      · rfl

/-- **INV-020 A valid plain stand-down before the decisive moment wins.**
Models `crates/gf-engine/src/eval.rs` fns `Ev::action` and `Ev::stop_among` under the plain
rule: a signed cancel or a valid late reply received from the action's start to the end of the
(effective) hold, the end included, stops the action, whatever else arrived. -/
theorem inv020_plain_stand_down_before_the_decisive_moment_wins {a : Action} {r : Run}
    {now ag t : Nat} (hsd : a.standDown = none ∨ a.standDown = some .plain)
    (hg : gates a r = true) (hag : r.agreed = some ag) (ht : t ∈ r.cancels)
    (h1 : r.start ≤ t) (h2 : t ≤ ag + r.hold) : act a r now = .cancelled := by
  have hstop : plainStops r.start (ag + r.hold) r.cancels = true := by
    simp only [plainStops, List.any_eq_true, within, Bool.and_eq_true, decide_eq_true_eq]
    exact ⟨t, ht, h1, h2⟩
  rcases hsd with h | h <;> simp [act, hg, hag, h, hstop]

/-- **INV-021 A corroborated stand-down needs its friends.**
Models `crates/gf-engine/src/eval.rs` fn `Ev::corroborated`: a stand-down in the span stops the
action once `k` listed friends' contact attestations are in the span too, in either order and on
a tie at the end of the hold; with fewer it never stops it (it is recorded as awaiting
corroboration, and the effect or a safe pause follows). -/
theorem inv021_corroborated_stand_down_needs_its_friends {a : Action} {r : Run}
    {now ag k : Nat} (hsd : a.standDown = some (.corroborated k))
    (hg : gates a r = true) (hag : r.agreed = some ag) :
    ((∃ t ∈ r.cancels, r.start ≤ t ∧ t ≤ ag + r.hold) →
      k ≤ (r.contacts.filter (within r.start (ag + r.hold))).length →
      act a r now = .cancelled) ∧
    ((r.contacts.filter (within r.start (ag + r.hold))).length < k →
      act a r now ≠ .cancelled) := by
  constructor
  · intro ⟨t, ht, h1, h2⟩ hk
    have hc : corrStops r.start (ag + r.hold) k r.cancels r.contacts = true := by
      simp only [corrStops, Bool.and_eq_true, List.any_eq_true, within, decide_eq_true_eq]
      exact ⟨⟨t, ht, h1, h2⟩, hk⟩
    simp [act, hg, hag, hsd, hc]
  · intro hk
    have hc : corrStops r.start (ag + r.hold) k r.cancels r.contacts = false := by
      simp only [corrStops, Bool.and_eq_false_iff]
      right
      simp only [decide_eq_false_iff_not, Nat.not_le]
      exact hk
    intro heq
    simp only [act, hg, hag, hsd, hc] at heq
    by_cases hn : now ≤ ag + r.hold
    · simp [hn] at heq
    · by_cases hq : plainStops r.start (ag + r.hold) r.cancels = true ∧ r.eligible < k
      · simp [hn, hq] at heq
      · simp [hn, hq] at heq

/-- **INV-022 A revoked key signs nothing after its revocation.**
Models `crates/gf-engine/src/eval.rs` fn `evaluate_with` (ingest under semantics 2): an entry
signed by a verifier whose revocation came earlier in the log is refused, whatever it says. -/
theorem inv022_revoked_key_is_refused {revs : List (Nat × Nat)} {signer pos at_ : Nat}
    (h : (signer, at_) ∈ revs) (hlt : at_ < pos) : accepted revs signer pos = false := by
  simp only [accepted, Bool.not_eq_false', List.any_eq_true, Bool.and_eq_true, beq_iff_eq,
    decide_eq_true_eq]
  exact ⟨(signer, at_), h, rfl, hlt⟩

/-- **INV-023 No blind retry: a fallback follows only a failed first delivery.**
Models `crates/gf-engine/src/eval.rs` fn `Ev::deliver`: after an acknowledged or an unclear first
report no second delivery is made; a declared fallback runs only after a failure. -/
theorem inv023_no_blind_retry {declared : Bool} {reports : List Delivery}
    (h : fallbackRuns declared reports = true) :
    declared = true ∧ reports.head? = some .failed := by
  cases reports with
  | nil => simp [fallbackRuns] at h
  | cons first rest =>
    simp only [fallbackRuns, Bool.and_eq_true, beq_iff_eq] at h
    exact ⟨h.1, by simp [h.2]⟩

/-! ## Witnesses: every hypothesis above is satisfiable -/

namespace Defense

def ctx0 : Ctx := ⟨1, 0, 7, 3, 2, 1, 604800⟩

def duressPath : Path := ⟨false, true, false, false, true⟩

def toLawyer : Action := ⟨.release, some .plain, false⟩

def run0 : Run :=
  { authorized := true, sem2 := true, path := duressPath, start := 86400,
    agreed := some 90000, hold := 86400, tainted := false, cancels := [], contacts := [],
    eligible := 2 }

end Defense

theorem defense_witness_duress_reply :
    checkResponse ctx0 true true ctx0 ⟨.duress, ctx0⟩ = .duress := by decide

theorem defense_witness_effect :
    act toLawyer run0 200000 = .effected 176400 := by decide

theorem defense_witness_plain_cancel :
    act toLawyer { run0 with cancels := [176400] } 200000 = .cancelled := by decide

theorem defense_witness_corroborated :
    act { toLawyer with standDown := some (.corroborated 2) }
      { run0 with cancels := [100000], contacts := [120000, 176400] } 200000 = .cancelled := by
  decide

theorem defense_witness_awaiting :
    act { toLawyer with standDown := some (.corroborated 2) }
      { run0 with cancels := [100000], contacts := [120000, 176401] } 200000
      = .effected 176400 := by decide

theorem defense_witness_quorum :
    quorum true [⟨0, 10, 10, true⟩] 10 2 3 [5, 6] = some true := by decide

end GrandFinale
