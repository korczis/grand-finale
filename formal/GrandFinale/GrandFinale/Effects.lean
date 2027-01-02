import GrandFinale.Invariants
import GrandFinale.Static

/-!
# Effect classes, and the effects for delegation and state change

Models `crates/gf-model/src/plan.rs` (`Effect`, `EffectClass`, `Effect::class`,
`Effect::reversibility`, `Effect::recipients`) and `crates/gf-model/src/validate.rs`
(`path_refusal`, the static invariants S1, S1a and S1b and the class boundary of ADR 0015 decision 4),
with the three effects of I0302: granting access, handing over ownership and making a resource
public.

This module states every effect of `plan.rs` and proves, for every one of them and every path, that
a class C or D effect is reached only through a friends' quorum `met`, no `unknown` or `sos` edge and
a window's `elapsed`, or, for a release and a message alone, its `duress`. That is a statement about
five flags. Two theorems tie it to the rest:

- `refusal_agrees_with_the_validator`: `pathRefusal` is the judgement the route model of `Static.lean`
  makes, so INV-018 speaks of these effects too;
- INV-019, over the evaluator's own model (`Eval.lean`, `runCycle`), which carries the three effects:
  a cycle that ends with one of them had verified silence, the friends' quorum, the coordinators'
  agreement and a hold that ran out with no stand-down.

The evaluator's model has no `duress` outcome, which needs semantics 2, and no `sos` outcome; that a call for help never leads here is
`delegation_unreachable_from_sos` with INV-017.
-/

namespace GrandFinale

/-- `plan.rs`, `EffectClass`: the four authorization classes of ADR 0015 decision 4. -/
inductive EffectClass
  | safetyNotice | locationDisclosure | sensitiveRelease | publicDisclosure
  deriving DecidableEq, Repr

/-- `EffectClass::guarded`: classes C and D. -/
def EffectClass.guarded : EffectClass → Bool
  | .sensitiveRelease | .publicDisclosure => true
  | .safetyNotice | .locationDisclosure => false

/-- `plan.rs`, `Reversibility`. -/
inductive Reversibility
  | revocable | irreversible
  deriving DecidableEq, Repr

/-- `plan.rs`, `NoticeReason`. -/
inductive NoticeReason
  | sos | contactLost | duress
  deriving DecidableEq, Repr

/-- `plan.rs`, `Effect`: every variant. A purpose is text in Rust; the model needs only that one
is named, so it is an identifier. -/
inductive PlanEffect
  | release (document : Ident) (recipients : List Ident)
  | notify (recipients : List Ident)
  | publish (document : Ident)
  | safetyNotice (recipients : List Ident) (reason : NoticeReason)
  | grantAccess (resource : Ident) (recipients : List Ident) (access : Access) (purpose : Ident)
  | transferOwnership (resource : Ident) (recipients : List Ident) (purpose : Ident)
  | changeState (resource : Ident) (change : StateChange) (purpose : Ident)
  deriving DecidableEq, Repr

/-- `Effect::class`: derived from the type, never declared by the plan. -/
def PlanEffect.cls : PlanEffect → EffectClass
  | .release .. | .notify .. => .sensitiveRelease
  | .publish .. => .publicDisclosure
  | .safetyNotice .. => .safetyNotice
  | .grantAccess .. | .transferOwnership .. => .sensitiveRelease
  | .changeState _ .makePublic _ => .publicDisclosure

/-- `Effect::reversibility`. -/
def PlanEffect.reversibility : PlanEffect → Reversibility
  | .grantAccess .. => .revocable
  | _ => .irreversible

/-- `Effect::recipients`: none for a publication, which reaches everyone. -/
def PlanEffect.recipients : PlanEffect → List Ident
  | .release _ rs | .notify rs | .safetyNotice rs _ => rs
  | .grantAccess _ rs _ _ | .transferOwnership _ rs _ => rs
  | .publish _ | .changeState .. => []

/-- The effects of I0302. -/
def PlanEffect.delegation : PlanEffect → Bool
  | .grantAccess .. | .transferOwnership .. | .changeState .. => true
  | _ => false

/-- The path flags `validate.rs` and `eval.rs` compute for one schedule-to-action path. -/
abbrev PathFlags := Static.Flags

/-- The refusal codes of `path_refusal`. -/
inductive Refusal
  | unsafeNoticePath | classBoundary | unsafePath
  deriving DecidableEq, Repr

/-- `validate.rs`, `path_refusal`: why a path with these flags may not reach the effect. -/
def pathRefusal (e : PlanEffect) (f : PathFlags) : Option Refusal :=
  match e with
  | .safetyNotice _ .duress =>
    if !f.duress || f.sos || f.unknown then some .unsafeNoticePath else none
  | .safetyNotice _ .sos =>
    if f.duress || !f.sos || f.unknown then some .unsafeNoticePath else none
  | .safetyNotice _ .contactLost =>
    if f.duress || !f.elapsed || f.sos || f.unknown then some .unsafeNoticePath else none
  | .release .. | .notify .. =>
    if f.sos then some .classBoundary
    else if f.duress then if !f.after || f.unknown then some .classBoundary else none
    else if !f.elapsed || !f.met || f.unknown then some .unsafePath
    else none
  | _ =>
    if f.sos then some .classBoundary
    else if f.duress then some .classBoundary
    else if !f.elapsed || !f.met || f.unknown then some .unsafePath
    else none

/-- Every effect of I0302 is class C or D by its type. -/
theorem delegation_class_c_or_d {e : PlanEffect} (h : e.delegation = true) :
    e.cls = .sensitiveRelease ∨ e.cls = .publicDisclosure := by
  cases e with
  | grantAccess => exact Or.inl rfl
  | transferOwnership => exact Or.inl rfl
  | changeState _ c _ => cases c; exact Or.inr rfl
  | _ => simp [PlanEffect.delegation] at h

/-- A guarded effect is exactly one of class C or D, and every class C or D effect is guarded. -/
theorem guarded_iff_c_or_d (c : EffectClass) :
    c.guarded = true ↔ c = .sensitiveRelease ∨ c = .publicDisclosure := by
  cases c <;> simp [EffectClass.guarded]

/-- **The class boundary.** No path through a window's `sos` reaches a guarded effect: the
validator refuses it (`class_boundary`), and the runtime refuses it on the path a cycle took. -/
theorem guarded_unreachable_from_sos {e : PlanEffect} {f : PathFlags}
    (hg : e.cls.guarded = true) (hs : f.sos = true) : pathRefusal e f = some .classBoundary := by
  cases e with
  | safetyNotice _ r => simp [PlanEffect.cls, EffectClass.guarded] at hg
  | _ => simp [pathRefusal, hs]

/-- The effects a duress reply may lead to behind the friends' quorum. -/
def PlanEffect.handover : PlanEffect → Bool
  | .release .. | .notify .. => true
  | _ => false

/-- **S1, S1b and R1 for a guarded effect.** A path to a class C or D effect that is not refused
took no `unknown` and no `sos` edge, and passed a window's `elapsed` and a quorum's `met` or, to a
release or a message, a window's `duress` and a quorum's `met` after it. -/
theorem guarded_needs_the_full_path {e : PlanEffect} {f : PathFlags}
    (hg : e.cls.guarded = true) (h : pathRefusal e f = none) :
    (f.elapsed = true ∧ f.met = true ∧ f.duress = false ∨
      e.handover = true ∧ f.duress = true ∧ f.after = true) ∧
      f.unknown = false ∧ f.sos = false := by
  cases e with
  | safetyNotice _ r => simp [PlanEffect.cls, EffectClass.guarded] at hg
  | _ =>
    simp only [pathRefusal] at h
    cases hs : f.sos <;> cases he : f.elapsed <;> cases hm : f.met <;> cases hu : f.unknown <;>
      cases hd : f.duress <;> cases hb : f.after <;> simp_all [PlanEffect.handover]

/-- Every effect of I0302 is unreachable from a safety trigger. -/
theorem delegation_unreachable_from_sos {e : PlanEffect} {f : PathFlags}
    (h : e.delegation = true) (hs : f.sos = true) : pathRefusal e f = some .classBoundary :=
  guarded_unreachable_from_sos ((guarded_iff_c_or_d _).mpr (delegation_class_c_or_d h)) hs

/-- No effect of I0302 follows a duress reply: it is a release or a message that may. -/
theorem delegation_is_no_handover {e : PlanEffect} (h : e.delegation = true) :
    e.handover = false := by
  cases e <;> simp_all [PlanEffect.delegation, PlanEffect.handover]

/-- Every effect of I0302 is guarded like a release on silence. -/
theorem delegation_needs_the_full_path {e : PlanEffect} {f : PathFlags}
    (h : e.delegation = true) (hn : pathRefusal e f = none) :
    f.elapsed = true ∧ f.met = true ∧ f.unknown = false ∧ f.sos = false := by
  obtain ⟨hw, hu, hs⟩ :=
    guarded_needs_the_full_path ((guarded_iff_c_or_d _).mpr (delegation_class_c_or_d h)) hn
  rcases hw with ⟨he, hm, -⟩ | ⟨hd, -⟩
  · exact ⟨he, hm, hu, hs⟩
  · rw [delegation_is_no_handover h] at hd
    exact absurd hd Bool.false_ne_true

/-- Which question the route model asks about an effect: each notice has its own, and a release and a
message share one. -/
def PlanEffect.asked : PlanEffect → Sos.Effect
  | .safetyNotice _ .sos => .sosNotice
  | .safetyNotice _ .contactLost => .lostContactNotice
  | .safetyNotice _ .duress => .duressNotice
  | .release .. | .notify .. => .handover
  | _ => .other

/-- `pathRefusal` refuses exactly the flags `Static.allows` does not allow. The validator's verdict of
INV-018 is therefore about these effects as well. -/
theorem refusal_agrees_with_the_validator (e : PlanEffect) (f : PathFlags) :
    pathRefusal e f = none ↔ Static.allows e.asked f = true := by
  obtain ⟨el, me, un, so, du, af⟩ := f
  rcases e with _ | _ | _ | ⟨_, _ | _ | _⟩ | _ | _ | _ <;>
    cases el <;> cases me <;> cases un <;> cases so <;> cases du <;> cases af <;>
    simp [pathRefusal, PlanEffect.asked, Static.allows]

/-- An effect of the evaluator's model, as `plan.rs` has it. -/
def Effect.inPlan : Effect → PlanEffect
  | .release d rs => .release d rs
  | .notify rs => .notify rs
  | .grantAccess res rs a p => .grantAccess res rs a p
  | .transferOwnership res rs p => .transferOwnership res rs p
  | .changeState res c p => .changeState res c p

/-- The flags of the path a cycle took. The evaluator's model has no `sos` and no `duress`
outcome. -/
def flagsTaken (path : List Step) : PathFlags :=
  ⟨path.any (fun st => st.kind == .window && st.outcome == .elapsed),
    path.any (fun st => st.kind == .quorum && st.outcome == .met),
    path.any (fun st => st.outcome == .unknown), false, false, false⟩

/-- R1 of the evaluator's model is `pathRefusal` on the path taken, for every effect it carries. -/
theorem r1_iff_not_refused (e : Effect) (path : List Step) :
    r1 path = true ↔ pathRefusal e.inPlan (flagsTaken path) = none := by
  cases e <;> simp [r1, Effect.inPlan, pathRefusal, flagsTaken, and_assoc]

/-- **INV-019 Access, ownership and visibility change only after the full path.**
Models `crates/gf-engine/src/eval.rs`, fn `Ev::run_cycle` and fn `Ev::action`, for the effects of
I0302 (`crates/gf-model/src/plan.rs`, `Effect`).

If a cycle ends at an action that grants access, hands over ownership or makes a resource public,
then its path is one `path_refusal` allows; a channel was reported healthy and complete, and a window
on the path stood on verified channels; a quorum on the path was met by the friends' valid
attestations; `threshold` distinct coordinators acknowledged exactly this action within one round; and
the effect happened at the end of the hold, with no stand-down received from the second of the
agreement up to that second. The statement does not say when in the round the agreement came, and a
stand-down before it is the subject of the earlier invariants. Hypothesis: positive windows
(`validate.rs`, fn `validate`). -/
theorem inv019_delegation_needs_the_full_path {cfg : Cfg} {k m fuel : Nat} {sched : Ident}
    {opn he : Instant} {ints : List Intent} {vs : List Vouched} {s' : St} {n : Node} {eff : Effect}
    {coord : Coordination} {hold : Span} (hw : WindowsPositive cfg.plan)
    (h : runCycle cfg k m fuel (St.init sched opn ints vs) = (.effected he, s'))
    (hn : cfg.plan.node? s'.node = some n) (hs : n.spec = .action eff coord hold)
    (hd : eff.inPlan.delegation = true) :
    (pathRefusal eff.inPlan (flagsTaken s'.path) = none ∧ (flagsTaken s'.path).elapsed = true ∧
      (flagsTaken s'.path).met = true ∧ (flagsTaken s'.path).unknown = false) ∧
    VerifiedReport cfg ∧ (∃ w ∈ s'.path, WindowMet cfg w.node) ∧
    (∃ q ∈ s'.path, QuorumMet cfg k q.node) ∧
    ∃ agreed r, r < coord.rounds ∧
      (∃ S : List Ident, S.Nodup ∧ coord.threshold ≤ S.length ∧ ∀ c ∈ S, ∃ e ∈ cfg.log,
        s'.t + coord.ackWindow * r ≤ e.recv ∧
        e.recv < s'.t + coord.ackWindow * r + coord.ackWindow ∧
        GoodAck cfg k s'.node coord r (positionAt cfg.rawTimes (s'.t + coord.ackWindow * r))
          (s'.t + coord.ackWindow * r + coord.ackWindow) c e) ∧
      he = agreed + hold ∧ he < cfg.now ∧
      ∀ e ∈ cfg.log, agreed ≤ e.recv → e.recv ≤ he →
        standDown cfg k s'.challenges e ≠ some true := by
  obtain ⟨-, hr1, -⟩ := runCycle_effected (inv_init cfg k sched opn ints vs) h
  have hnone := (r1_iff_not_refused eff s'.path).mp hr1
  obtain ⟨h1, h2, h3, -⟩ := delegation_needs_the_full_path hd hnone
  obtain ⟨hv, hwin, hquo⟩ := inv012_insufficient_evidence_never_authorizes hw h
  obtain ⟨-, -, -, n1, eff1, coord1, hold1, agreed, r, hn1, hs1, hrest⟩ :=
    inv001_no_effect_without_authorization h
  rw [hn] at hn1
  cases hn1
  rw [hs] at hs1
  cases hs1
  exact ⟨⟨hnone, h1, h2, h3⟩, hv, hwin, hquo, agreed, r, hrest⟩

/-- Only a granted access can be taken back. -/
theorem revocable_only_access {e : PlanEffect} (h : e.reversibility = .revocable) :
    ∃ res rs a p, e = .grantAccess res rs a p := by
  cases e with
  | grantAccess res rs a p => exact ⟨res, rs, a, p, rfl⟩
  | _ => simp [PlanEffect.reversibility] at h

/-- A class D effect names no recipients: it reaches everyone. -/
theorem public_names_no_recipients {e : PlanEffect} (h : e.cls = .publicDisclosure) :
    e.recipients = [] := by
  cases e with
  | publish => rfl
  | changeState => rfl
  | safetyNotice => simp [PlanEffect.cls] at h
  | release => simp [PlanEffect.cls] at h
  | notify => simp [PlanEffect.cls] at h
  | grantAccess => simp [PlanEffect.cls] at h
  | transferOwnership => simp [PlanEffect.cls] at h

/-- The boundary is not vacuous: the full path reaches each effect of I0302, and an SOS reaches a
class A notice. -/
theorem delegation_witnesses :
    pathRefusal (.grantAccess 1 [2] .write 3) ⟨true, true, false, false, false, false⟩ = none ∧
    pathRefusal (.transferOwnership 1 [2] 3) ⟨true, true, false, false, false, false⟩ = none ∧
    pathRefusal (.changeState 1 .makePublic 3) ⟨true, true, false, false, false, false⟩ = none ∧
    pathRefusal (.changeState 1 .makePublic 3) ⟨true, true, false, true, false, false⟩ = some .classBoundary ∧
    pathRefusal (.safetyNotice [2] .sos) ⟨false, false, false, true, false, false⟩ = none ∧
    pathRefusal (.release 1 [2]) ⟨false, true, false, false, true, true⟩ = none ∧
    pathRefusal (.release 1 [2]) ⟨true, true, false, false, true, false⟩ = some .classBoundary ∧
    pathRefusal (.grantAccess 1 [2] .write 3) ⟨true, true, false, false, true, true⟩ =
      some .classBoundary := by
  decide

end GrandFinale
