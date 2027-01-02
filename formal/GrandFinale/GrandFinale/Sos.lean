import GrandFinale.Model

/-!
# A call for help

Models the SOS of ADR 0015: `crates/gf-engine/src/eval.rs` (`Ev::sos_valid`, the scan of an open
window, `Ev::action`) and `crates/gf-model/src/validate.rs` (`path_refusal`, the invariants S1a and
the class boundary). The evaluator's model (`Eval.lean`) keeps the plans without an SOS edge; this
file states what the edge adds.

An SOS is the principal's signature over the plan digest and the cycle. Verification is any
function, as in `Crypto`. What a window reads besides an SOS is reduced to what decides it: a valid
stand-down, a valid answer, or anything else.
-/

namespace GrandFinale.Sos

/-- The statement an SOS signs (`evidence.rs`, `sos_statement`). -/
structure Call where
  planDigest : Digest
  cycle : Nat
  deriving DecidableEq, Repr

/-- One log entry as an open window reads it. -/
inductive Read
  | sos (cycle : Nat) (signature : Sig)
  | standDown
  | answer
  | other
  deriving DecidableEq, Repr

/-- How the scan of a window ends. `waited`: nothing decided it before its end. -/
inductive Decision
  | cancelled | sos | confirmed | waited
  deriving DecidableEq, Repr

/-- What a window knows of its plan. -/
structure Window where
  /-- `verify_statement(principal key, sos_statement, signature).is_ok()`. -/
  verify : Call → Sig → Bool
  planDigest : Digest
  cycle : Nat
  /-- The plan has an edge that leaves the window on `sos`. -/
  routed : Bool
  /-- `required_confirmations`. -/
  required : Nat

/-- `Ev::sos_valid(..) == Some(Ok(()))`: signed over this plan's digest and this cycle. -/
def Window.valid (w : Window) (cycle : Nat) (signature : Sig) : Bool :=
  cycle == w.cycle && w.verify ⟨w.planDigest, w.cycle⟩ signature

/-- The scan of an open window, in log order, with the answers counted so far. -/
def Window.scan (w : Window) : Nat → List Read → Decision
  | _, [] => .waited
  | n, .sos c s :: rest => if w.routed && w.valid c s then .sos else w.scan n rest
  | _, .standDown :: _ => .cancelled
  | n, .answer :: rest => if n + 1 ≥ w.required then .confirmed else w.scan (n + 1) rest
  | n, .other :: rest => w.scan n rest

/-- A window ends in `sos` only on a verified call of its own cycle, and only when the plan
routes one. -/
theorem sos_needs_a_verified_call (w : Window) (log : List Read) :
    ∀ n, w.scan n log = .sos →
      w.routed = true ∧ ∃ s, .sos w.cycle s ∈ log ∧ w.verify ⟨w.planDigest, w.cycle⟩ s = true := by
  induction log with
  | nil => intro n h; simp [Window.scan] at h
  | cons e rest ih =>
    intro n h
    have later : w.scan n rest = .sos ∨ w.scan (n + 1) rest = .sos →
        w.routed = true ∧
          ∃ s, .sos w.cycle s ∈ e :: rest ∧ w.verify ⟨w.planDigest, w.cycle⟩ s = true := by
      intro hr
      obtain ⟨hw, s, hs, hv⟩ := hr.elim (ih n) (ih (n + 1))
      exact ⟨hw, s, List.mem_cons_of_mem _ hs, hv⟩
    cases e with
    | sos c s =>
      simp only [Window.scan] at h
      split at h
      · rename_i hc
        simp only [Window.valid, Bool.and_eq_true, beq_iff_eq] at hc
        obtain ⟨hw, hcycle, hv⟩ := hc
        exact ⟨hw, s, by simp [hcycle], hv⟩
      · exact later (Or.inl h)
    | standDown => simp [Window.scan] at h
    | answer =>
      simp only [Window.scan] at h
      split at h
      · simp at h
      · exact later (Or.inr h)
    | other => exact later (Or.inl (by simpa [Window.scan] using h))

/-- A forged call, or one of another cycle, changes nothing: the window ends as without it. -/
theorem refused_call_changes_nothing (w : Window) (n c : Nat) (s : Sig) (rest : List Read)
    (h : w.valid c s = false) : w.scan n (.sos c s :: rest) = w.scan n rest := by
  simp [Window.scan, h]

/-- A plan that routes no SOS from the window is decided as if none had come. -/
theorem unrouted_call_changes_nothing (w : Window) (n c : Nat) (s : Sig) (rest : List Read)
    (h : w.routed = false) : w.scan n (.sos c s :: rest) = w.scan n rest := by
  simp [Window.scan, h]

/-- What an action would do, as far as the judgement of its path tells them apart: a notice that help
was asked for, that contact was lost or that the reply agreed for duress came, a simulated release or
message, or anything else (access, ownership, a publication). -/
inductive Effect
  | sosNotice | lostContactNotice | duressNotice | handover | other
  deriving DecidableEq, Repr

/-- The outcomes a path takes. -/
inductive Left
  | elapsed | met | unknown | sos | duress | another
  deriving DecidableEq, Repr

/-- One step of a cycle's path: the node's kind and the outcome that left it. -/
abbrev Step := Kind × Left

/-- Whether a quorum was met after the first duress reply of a path. One met before it says nothing of
the danger the reply tells of. -/
def metAfter : List Step → Bool
  | [] => false
  | s :: rest => if s == (.window, .duress) then rest.contains (.quorum, .met) else metAfter rest

/-- `path_refusal` over the path a cycle took (`Ev::action`): may the effect follow it? -/
def allowed (e : Effect) (path : List Step) : Bool :=
  let sos := path.contains (.window, .sos)
  let duress := path.contains (.window, .duress)
  let elapsed := path.contains (.window, .elapsed)
  let met := path.contains (.quorum, .met)
  let unknown := path.any (·.2 == .unknown)
  match e with
  | .sosNotice => sos && !duress && !unknown
  | .lostContactNotice => elapsed && !sos && !duress && !unknown
  | .duressNotice => duress && !sos && !unknown
  | .handover => !sos && !unknown && (if duress then metAfter path else elapsed && met)
  | .other => !sos && !duress && elapsed && met && !unknown

theorem metAfter_iff (path : List Step) : metAfter path = true ↔
    ∃ before after, path = before ++ (.window, .duress) :: after ∧
      (Kind.window, Left.duress) ∉ before ∧ (Kind.quorum, Left.met) ∈ after := by
  induction path with
  | nil => simp [metAfter]
  | cons s rest ih =>
    unfold metAfter
    split
    · rename_i hs
      have hs := eq_of_beq hs
      subst hs
      constructor
      · exact fun h => ⟨[], rest, rfl, List.not_mem_nil, List.contains_iff_mem.mp h⟩
      · rintro ⟨before, after, hp, hn, hm⟩
        cases before with
        | nil =>
          simp only [List.nil_append, List.cons.injEq, true_and] at hp
          exact List.contains_iff_mem.mpr (hp ▸ hm)
        | cons b bs =>
          simp only [List.cons_append, List.cons.injEq] at hp
          exact absurd (hp.1 ▸ List.mem_cons_self) hn
    · rename_i hs
      rw [ih]
      constructor
      · rintro ⟨before, after, rfl, hn, hm⟩
        refine ⟨s :: before, after, rfl, fun h => ?_, hm⟩
        rcases List.mem_cons.mp h with h | h
        · exact hs (beq_iff_eq.mpr h.symm)
        · exact hn h
      · rintro ⟨before, after, hp, hn, hm⟩
        cases before with
        | nil =>
          simp only [List.nil_append, List.cons.injEq] at hp
          exact absurd (beq_iff_eq.mpr hp.1) hs
        | cons b bs =>
          simp only [List.cons_append, List.cons.injEq] at hp
          exact ⟨bs, after, hp.2, fun h => hn (List.mem_cons_of_mem _ h), hm⟩

/-- A quorum met anywhere behind a duress reply is met after the first one. -/
theorem metAfter_of_mem (before after : List Step) (h : (Kind.window, Left.duress) ∈ before)
    (hm : (Kind.quorum, Left.met) ∈ after) : metAfter (before ++ after) = true := by
  induction before with
  | nil => exact absurd h List.not_mem_nil
  | cons s rest ih =>
    rw [List.cons_append]
    unfold metAfter
    split
    · exact List.contains_iff_mem.mpr (List.mem_append_right _ hm)
    · rename_i hs
      rcases List.mem_cons.mp h with h | h
      · exact absurd (beq_iff_eq.mpr h.symm) hs
      · exact ih h

/-- After a call for help only the notice about it may follow, whatever else the path passed. -/
theorem only_the_notice_follows (e : Effect) (path : List Step)
    (hs : (Kind.window, Left.sos) ∈ path) (h : allowed e path = true) : e = .sosNotice := by
  cases e with
  | sosNotice => rfl
  | lostContactNotice => simp [allowed, hs] at h
  | duressNotice => simp [allowed, hs] at h
  | handover => simp [allowed, hs] at h
  | other => simp [allowed, hs] at h

/-- A notice about a call for help is never sent on a path without one. -/
theorem no_notice_without_a_call (path : List Step) (h : allowed .sosNotice path = true) :
    (Kind.window, Left.sos) ∈ path := by
  simp only [allowed, Bool.and_eq_true] at h
  exact List.contains_iff_mem.mp h.1.1

end GrandFinale.Sos

namespace GrandFinale

/-- INV-017. A call for help raises a notice and nothing else: a window ends in `sos` only on the
principal's verified call of that very cycle, in a plan that routes one, and on a path that left a
window that way no other effect is allowed. -/
theorem inv017_sos_raises_only_a_notice (w : Sos.Window) (log : List Sos.Read)
    (path : List Sos.Step) (e : Sos.Effect) (hw : w.scan 0 log = .sos)
    (hp : (Kind.window, Sos.Left.sos) ∈ path) (h : Sos.allowed e path = true) :
    e = .sosNotice ∧ w.routed = true ∧
      ∃ s, .sos w.cycle s ∈ log ∧ w.verify ⟨w.planDigest, w.cycle⟩ s = true :=
  ⟨Sos.only_the_notice_follows e path hp h, Sos.sos_needs_a_verified_call w log 0 hw⟩

/-- INV-017 is not vacuous: after a forged call and one of another cycle, the signed one raises the
notice, and the same path refuses a release that passed a quorum too. -/
example :
    let w : Sos.Window := ⟨fun c s => c.cycle == 3 && s == 7, 1, 3, true, 1⟩
    let path : List Sos.Step := [(.window, .sos), (.quorum, .met), (.window, .elapsed)]
    w.scan 0 [.other, .sos 3 8, .sos 2 7, .sos 3 7, .answer] = .sos ∧
      Sos.allowed .sosNotice path = true ∧ Sos.allowed .handover path = false ∧
      Sos.allowed .other path = false := by decide

end GrandFinale
