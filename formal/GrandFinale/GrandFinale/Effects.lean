import GrandFinale.Model

/-!
# Effect classes, and the effects for delegation and state change

Models `crates/gf-model/src/plan.rs` (`Effect`, `EffectClass`, `Effect::class`,
`Effect::reversibility`, `Effect::recipients`) and `crates/gf-model/src/validate.rs`
(`path_refusal`, the static invariants S1 and S1a and the class boundary of ADR 0015 decision 4),
with the three effects of I0302: granting access, handing over ownership and making a resource
public.

The evaluator's model (`Model.lean`, `Effect`) keeps the two effects the fixtures use. This module
states every effect of `plan.rs` and proves, for every one of them and every path, that a class C
or D effect is reached only through a window's `elapsed`, a friends' quorum `met` and no `unknown`
or `sos` edge. The runtime checks the same function on the path a cycle took (`eval.rs`,
`Ev::action`, which calls `path_refusal`), so what is proved here holds statically and at runtime.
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

/-- `plan.rs`, `Access`. -/
inductive Access
  | read | write | admin
  deriving DecidableEq, Repr

/-- `plan.rs`, `StateChange`. -/
inductive StateChange
  | makePublic
  deriving DecidableEq, Repr

/-- `plan.rs`, `Reversibility`. -/
inductive Reversibility
  | revocable | irreversible
  deriving DecidableEq, Repr

/-- `plan.rs`, `NoticeReason`. -/
inductive NoticeReason
  | sos | contactLost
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
structure PathFlags where
  elapsed : Bool
  met : Bool
  unknown : Bool
  sos : Bool
  deriving DecidableEq, Repr

/-- The refusal codes of `path_refusal`. -/
inductive Refusal
  | unsafeNoticePath | classBoundary | unsafePath
  deriving DecidableEq, Repr

/-- `validate.rs`, `path_refusal`: why a path with these flags may not reach the effect. -/
def pathRefusal (e : PlanEffect) (f : PathFlags) : Option Refusal :=
  match e with
  | .safetyNotice _ .sos => if !f.sos || f.unknown then some .unsafeNoticePath else none
  | .safetyNotice _ .contactLost =>
    if !f.elapsed || f.sos || f.unknown then some .unsafeNoticePath else none
  | _ =>
    if f.sos then some .classBoundary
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

/-- **S1 and R1 for a guarded effect.** A path to a class C or D effect that is not refused
passed a window's `elapsed` and a quorum's `met`, and took no `unknown` and no `sos` edge. -/
theorem guarded_needs_the_full_path {e : PlanEffect} {f : PathFlags}
    (hg : e.cls.guarded = true) (h : pathRefusal e f = none) :
    f.elapsed = true ∧ f.met = true ∧ f.unknown = false ∧ f.sos = false := by
  cases e with
  | safetyNotice _ r => simp [PlanEffect.cls, EffectClass.guarded] at hg
  | _ =>
    simp only [pathRefusal] at h
    cases hs : f.sos <;> cases he : f.elapsed <;> cases hm : f.met <;> cases hu : f.unknown <;>
      simp_all

/-- Every effect of I0302 is unreachable from a safety trigger. -/
theorem delegation_unreachable_from_sos {e : PlanEffect} {f : PathFlags}
    (h : e.delegation = true) (hs : f.sos = true) : pathRefusal e f = some .classBoundary :=
  guarded_unreachable_from_sos ((guarded_iff_c_or_d _).mpr (delegation_class_c_or_d h)) hs

/-- Every effect of I0302 is guarded like a release. -/
theorem delegation_needs_the_full_path {e : PlanEffect} {f : PathFlags}
    (h : e.delegation = true) (hn : pathRefusal e f = none) :
    f.elapsed = true ∧ f.met = true ∧ f.unknown = false ∧ f.sos = false :=
  guarded_needs_the_full_path ((guarded_iff_c_or_d _).mpr (delegation_class_c_or_d h)) hn

/-- INV-019. Access, ownership and visibility change only after the full path: whatever the plan, a
route on which one of these effects is not refused passed a window's verified silence and the
friends' quorum, and took neither an unknown outcome nor a call for help. -/
theorem inv019_delegation_needs_the_full_path (e : PlanEffect) (f : PathFlags)
    (h : e.delegation = true) (hn : pathRefusal e f = none) :
    f.elapsed = true ∧ f.met = true ∧ f.unknown = false ∧ f.sos = false :=
  delegation_needs_the_full_path h hn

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
    pathRefusal (.grantAccess 1 [2] .write 3) ⟨true, true, false, false⟩ = none ∧
    pathRefusal (.transferOwnership 1 [2] 3) ⟨true, true, false, false⟩ = none ∧
    pathRefusal (.changeState 1 .makePublic 3) ⟨true, true, false, false⟩ = none ∧
    pathRefusal (.changeState 1 .makePublic 3) ⟨true, true, false, true⟩ = some .classBoundary ∧
    pathRefusal (.safetyNotice [2] .sos) ⟨false, false, false, true⟩ = none := by
  decide

end GrandFinale
