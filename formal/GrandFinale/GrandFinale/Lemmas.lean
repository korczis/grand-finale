import GrandFinale.Eval

/-!
# Lemmas about the evaluator

Facts about the step function and the scans of `GrandFinale.Eval` that the invariants in
`GrandFinale.Invariants` are assembled from.
-/

namespace GrandFinale

/-- The state a step result carries. -/
def Res.state : Res → St
  | .next s => s
  | .stop _ s => s

/-- Does a step result end the cycle with an effect? -/
def Res.isEffected : Res → Bool
  | .stop (.effected _) _ => true
  | _ => false

/-! ## The walk -/

/-- `runCycle` ends either by a step that stops, from a state reached through `.next` steps, or
by running out of fuel. Any property preserved by `.next` steps holds at that state. -/
theorem runCycle_last {cfg : Cfg} {k m : Nat} (P : St → Prop)
    (hP : ∀ s s', P s → stepNode cfg k m s = .next s' → P s') :
    ∀ (fuel : Nat) (s0 : St) (e : End) (s' : St), P s0 → runCycle cfg k m fuel s0 = (e, s') →
      (∃ s, P s ∧ stepNode cfg k m s = .stop e s') ∨ (e = .paused s'.node ∧ P s') := by
  intro fuel
  induction fuel with
  | zero =>
    intro s0 e s' h0 h
    simp only [runCycle, Prod.mk.injEq] at h
    obtain ⟨rfl, rfl⟩ := h
    exact Or.inr ⟨rfl, h0⟩
  | succ n ih =>
    intro s0 e s' h0 h
    simp only [runCycle] at h
    split at h
    · rename_i e2 s2 hs
      simp only [Prod.mk.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      exact Or.inl ⟨s0, h0, hs⟩
    · rename_i s2 hs
      exact ih s2 e s' (hP s0 s2 h0 hs) h

/-- The state at the end of a cycle satisfies every property that every step preserves. -/
theorem runCycle_state {cfg : Cfg} {k m : Nat} (P : St → Prop)
    (hP : ∀ s, P s → P (stepNode cfg k m s).state) :
    ∀ (fuel : Nat) (s0 : St), P s0 → P (runCycle cfg k m fuel s0).2 := by
  intro fuel
  induction fuel with
  | zero => intro s0 h0; simpa [runCycle] using h0
  | succ n ih =>
    intro s0 h0
    simp only [runCycle]
    have h1 := hP s0 h0
    split
    · rename_i e2 s2 hs
      rw [hs] at h1
      simpa [Res.state] using h1
    · rename_i s2 hs
      rw [hs] at h1
      exact ih s2 (by simpa [Res.state] using h1)

theorem advance_state (cfg : Cfg) (s : St) (kind : Kind) (o : Outcome) (t : Instant) :
    (advance cfg s kind o t).state.path = ⟨s.node, kind, o⟩ :: s.path ∧
    (advance cfg s kind o t).state.challenges = s.challenges ∧
    (advance cfg s kind o t).state.attests = s.attests ∧
    (advance cfg s kind o t).state.intents = s.intents ∧
    (advance cfg s kind o t).isEffected = false := by
  unfold advance
  split <;> simp [Res.state, Res.isEffected]

theorem routeUnknown_state (cfg : Cfg) (s : St) (kind : Kind) :
    (routeUnknown cfg s kind).state.path = ⟨s.node, kind, .unknown⟩ :: s.path ∧
    (routeUnknown cfg s kind).state.challenges = s.challenges ∧
    (routeUnknown cfg s kind).state.attests = s.attests ∧
    (routeUnknown cfg s kind).state.intents = s.intents ∧
    (routeUnknown cfg s kind).isEffected = false := by
  unfold routeUnknown
  split
  · simp [Res.state, Res.isEffected]
  · split <;> simp [Res.state, Res.isEffected]

theorem isEffected_of_eq {r : Res} {he : Instant} {s' : St} (h : r = .stop (.effected he) s') :
    r.isEffected = true := by
  subst h; rfl

@[simp] theorem advance_isEffected (cfg : Cfg) (s : St) (kind : Kind) (o : Outcome) (t : Instant) :
    (advance cfg s kind o t).isEffected = false := (advance_state ..).2.2.2.2

@[simp] theorem routeUnknown_isEffected (cfg : Cfg) (s : St) (kind : Kind) :
    (routeUnknown cfg s kind).isEffected = false := (routeUnknown_state ..).2.2.2.2

/-- `stopAmong` only ever cancels or pauses. -/
theorem stopAmong_end {cfg : Cfg} {k : Nat} {s : St} :
    ∀ (l pre : List Entry) (e : End), stopAmong cfg k s pre l = some e →
      (∃ c, e = .cancelled c) ∨ e = .paused s.node := by
  intro l
  induction l with
  | nil => intro pre e h; simp [stopAmong] at h
  | cons x rest ih =>
    intro pre e h
    simp only [stopAmong] at h
    split at h
    · simp only [Option.some.injEq] at h; exact Or.inl ⟨_, h.symm⟩
    · split at h
      · exact ih _ _ h
      · simp only [Option.some.injEq] at h; exact Or.inr h.symm

theorem stopAmong_not_effected {cfg : Cfg} {k : Nat} {s s' : St} {l pre : List Entry} {e : End}
    (h : stopAmong cfg k s pre l = some e) : (Res.stop e s').isEffected = false := by
  rcases stopAmong_end _ _ _ h with ⟨c, rfl⟩ | rfl <;> rfl

@[simp] theorem unlessWithdrawn_not_effected (vs : List Vouched) (l : List Entry) (r : Res) (s : St)
    (h : r.isEffected = false) : (unlessWithdrawn vs l r s).isEffected = false := by
  unfold unlessWithdrawn; split
  · exact h
  · rfl

@[simp] theorem challengeStep_not_effected (cfg : Cfg) (k : Nat) (s : St) (cs : List Ident)
    (p : Ident) : (challengeStep cfg k s cs p).isEffected = false := by
  unfold challengeStep; dsimp only
  repeat' split
  all_goals first | rfl | simp

@[simp] theorem windowOver_not_effected (cfg : Cfg) (k : Nat) (s : St) (ch : ChallengeInfo) (d : Span)
    (req mh : Nat) : (windowOver cfg k s ch d req mh).isEffected = false := by
  unfold windowOver; dsimp only
  repeat' split
  all_goals first | rfl | (simp; done) | (apply stopAmong_not_effected; assumption)

@[simp] theorem windowStep_not_effected (cfg : Cfg) (k : Nat) (s : St) (c : Ident) (d : Span)
    (req mh : Nat) : (windowStep cfg k s c d req mh).isEffected = false := by
  unfold windowStep; dsimp only
  repeat' split
  all_goals simp

@[simp] theorem branchStep_not_effected (cfg : Cfg) (k m : Nat) (s : St) (rs : List Ident) :
    (branchStep cfg k m s rs).isEffected = false := by
  unfold branchStep
  repeat' split
  all_goals first | rfl | simp

@[simp] theorem attestStep_not_effected (cfg : Cfg) (k m : Nat) (s : St) (fs : List Ident)
    (d : Span) (g : Bool) (lo hi : Span) (ct : Nat) :
    (attestStep cfg k m s fs d g lo hi ct).isEffected = false := by
  unfold attestStep; dsimp only
  split
  · simp
  · split
    · exact unlessWithdrawn_not_effected _ _ _ _ rfl
    · exact unlessWithdrawn_not_effected _ _ _ _ (by simp)
    · apply unlessWithdrawn_not_effected
      split
      · rfl
      · simp

@[simp] theorem quorumStep_not_effected (cfg : Cfg) (k m : Nat) (s : St) (a : Ident) (thr : Nat)
    (raise : Bool) : (quorumStep cfg k m s a thr raise).isEffected = false := by
  unfold quorumStep
  repeat' split
  all_goals first | rfl | simp

/-- Only an action node ends a cycle with an effect, and only through `actionEval`. -/
theorem stepNode_effected {cfg : Cfg} {k m : Nat} {s s' : St} {he : Instant}
    (h : stepNode cfg k m s = .stop (.effected he) s') :
    ∃ n eff coord hold, cfg.plan.node? s.node = some n ∧ n.spec = .action eff coord hold ∧
      actionEval cfg k s eff coord hold = .stop (.effected he) s' := by
  unfold stepNode at h
  split at h
  · simp at h
  · rename_i n hn
    split at h
    all_goals first
      | (rename_i eff coord hold hsp; exact ⟨n, eff, coord, hold, hn, hsp, h⟩)
      | (simp at h; done)
      | (exfalso; have h2 := isEffected_of_eq h; simp at h2)

/-- `actionEval` changes nothing but the intents. -/
theorem actionEval_state (cfg : Cfg) (k : Nat) (s : St) (eff : Effect) (coord : Coordination)
    (hold : Span) :
    (actionEval cfg k s eff coord hold).state.path = s.path ∧
    (actionEval cfg k s eff coord hold).state.node = s.node ∧
    (actionEval cfg k s eff coord hold).state.t = s.t ∧
    (actionEval cfg k s eff coord hold).state.challenges = s.challenges ∧
    (actionEval cfg k s eff coord hold).state.attests = s.attests ∧
    (actionEval cfg k s eff coord hold).state.vouched = s.vouched := by
  unfold actionEval unlessWithdrawn; dsimp only
  repeat' split
  all_goals simp [Res.state]

end GrandFinale
