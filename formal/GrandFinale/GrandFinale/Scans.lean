import GrandFinale.Lemmas

/-!
# Lemmas about the evidence scans

What each scan of `GrandFinale.Eval` guarantees about the evidence behind its answer: the
coordination round (`scanRound`), the rounds (`runRounds`), the hold (`findCancel`), the
attestation window (`scanAttest`) and the health check (`healthScan`, `healthy`).
-/

namespace GrandFinale

theorem mem_insertId {x c : Ident} {l : List Ident} : x ∈ insertId c l ↔ x = c ∨ x ∈ l := by
  unfold insertId
  split
  · rename_i h
    rw [List.contains_iff_mem] at h
    constructor
    · intro hx; exact Or.inr hx
    · rintro (rfl | hx)
      · exact h
      · exact hx
  · simp

theorem nodup_insertId {c : Ident} {l : List Ident} (h : l.Nodup) : (insertId c l).Nodup := by
  unfold insertId
  split
  · exact h
  · rename_i hc
    rw [List.contains_iff_mem] at hc
    exact List.nodup_cons.mpr ⟨hc, h⟩

/-! ## Coordination -/

/-- What an acknowledgment that counts towards agreement is: by a registered coordinator, for
this cycle, action, round, evidence position and deadline, a `proceed` vote, and signed with that
coordinator's own key over the statement binding the plan digest to all of them. -/
def GoodAck (cfg : Cfg) (k : Nat) (node : Ident) (coord : Coordination) (r pos : Nat)
    (dl : Instant) (c : Ident) (e : Entry) : Prop :=
  c ∈ coord.coordinators ∧ ∃ sig v, e.ev = .ack c k node r pos dl .proceed sig ∧
    cfg.plan.verifier? c = some v ∧
    cfg.crypto.verify v.pk (.ack cfg.digest k node r pos dl c .proceed) sig = true

theorem ackOk_true {cfg : Cfg} {coord : Coordination} {c : Ident} {cyc : Nat} {act : Ident}
    {rd pos : Nat} {dl : Instant} {vote : Vote} {sig : Sig}
    (h : ackOk cfg coord (.ack c cyc act rd pos dl vote sig) = true) :
    c ∈ coord.coordinators ∧ ∃ v, cfg.plan.verifier? c = some v ∧
      cfg.crypto.verify v.pk (.ack cfg.digest cyc act rd pos dl c vote) sig = true := by
  unfold ackOk at h
  cases hv : cfg.plan.verifier? c with
  | none => simp [hv] at h
  | some v =>
    simp only [hv, Bool.and_eq_true, List.contains_iff_mem] at h
    exact ⟨h.1, v, rfl, h.2⟩

/-- A disputed round never agrees. -/
theorem scanDisputed_not_agreed {cfg : Cfg} {k : Nat} {chs : List (Ident × ChallengeInfo)}
    {rest : List Entry} {t : Instant} : scanDisputed cfg k chs rest ≠ .agreed t := by
  unfold scanDisputed
  split <;> simp

/-- A round agrees only when `threshold` distinct coordinators sent a `GoodAck` in the scanned
evidence. -/
theorem scanRound_agreed {cfg : Cfg} {k : Nat} {node : Ident} {coord : Coordination}
    {r pos : Nat} {dl : Instant} {chs : List (Ident × ChallengeInfo)} (L : List Entry) :
    ∀ (l : List Entry) (p : List Ident) (at_ : Instant), (∀ e ∈ l, e ∈ L) → p.Nodup →
      (∀ c ∈ p, ∃ e ∈ L, GoodAck cfg k node coord r pos dl c e) →
      scanRound cfg k node coord r pos dl chs l p = .agreed at_ →
      ∃ S : List Ident, S.Nodup ∧ coord.threshold ≤ S.length ∧
        ∀ c ∈ S, ∃ e ∈ L, GoodAck cfg k node coord r pos dl c e := by
  intro l
  induction l with
  | nil => intro p at_ _ _ _ h; simp [scanRound] at h
  | cons e rest ih =>
    intro p at_ hL hnd hp h
    have hrest : ∀ x ∈ rest, x ∈ L := fun x hx => hL x (List.mem_cons_of_mem _ hx)
    have heL : e ∈ L := hL e List.mem_cons_self
    simp only [scanRound] at h
    split at h
    · simp at h
    · split at h
      · rename_i c cyc act rd epos dl' vote sig hev
        split at h
        · exact ih p at_ hrest hnd hp h
        · rename_i h1
          split at h
          · exact ih p at_ hrest hnd hp h
          · rename_i h2
            split at h
            · exact absurd h scanDisputed_not_agreed
            · rename_i h3
              split at h
              · exact absurd h scanDisputed_not_agreed
              · rename_i h4
                have h1' : (cyc = k ∧ act = node) ∧ rd = r := by simpa using h1
                have h3' : epos = pos ∧ dl' = dl := by simpa using h3
                have h2' : ackOk cfg coord e.ev = true := by simpa using h2
                obtain ⟨⟨rfl, rfl⟩, rfl⟩ := h1'
                obtain ⟨rfl, rfl⟩ := h3'
                have hv : vote = .proceed := by cases vote <;> simp_all
                subst hv
                rw [hev] at h2'
                obtain ⟨hcm, v, hvf, hver⟩ := ackOk_true h2'
                have hgood : GoodAck cfg cyc act coord rd epos dl' c e :=
                  ⟨hcm, sig, v, hev, hvf, hver⟩
                have hnd' := nodup_insertId (c := c) hnd
                have hp' : ∀ c' ∈ insertId c p, ∃ e ∈ L, GoodAck cfg cyc act coord rd epos dl' c' e := by
                  intro c' hc'
                  rcases mem_insertId.mp hc' with rfl | hc'
                  · exact ⟨e, heL, hgood⟩
                  · exact hp c' hc'
                split at h
                · rename_i hth
                  exact ⟨insertId c p, hnd', hth, hp'⟩
                · exact ih _ at_ hrest hnd' hp' h
      · exact ih p at_ hrest hnd hp h

/-- The rounds agree only through one round `r` among the plan's rounds whose scan agreed. -/
theorem runRounds_agreed {cfg : Cfg} {k : Nat} {node : Ident} {coord : Coordination} {t : Instant}
    {chs : List (Ident × ChallengeInfo)} :
    ∀ (n r0 : Nat) (at_ : Instant) (r : Nat),
      runRounds cfg k node coord t chs n r0 = .agreed at_ r →
      r0 ≤ r ∧ r < r0 + n ∧
      scanRound cfg k node coord r (positionAt cfg.rawTimes (t + coord.ackWindow * r))
        (t + coord.ackWindow * r + coord.ackWindow) chs
        (entriesIn cfg.log (t + coord.ackWindow * r) (t + coord.ackWindow * r + coord.ackWindow))
        [] = .agreed at_ := by
  intro n
  induction n with
  | zero => intro r0 at_ r h; simp [runRounds] at h
  | succ n ih =>
    intro r0 at_ r h
    simp only [runRounds] at h
    split at h
    · rename_i a ha
      simp only [RoundsOut.agreed.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      exact ⟨Nat.le_refl _, by omega, ha⟩
    · simp at h
    · obtain ⟨h1, h2, h3⟩ := ih (r0 + 1) at_ r h
      exact ⟨by omega, by omega, h3⟩
    · split at h
      · simp at h
      · obtain ⟨h1, h2, h3⟩ := ih (r0 + 1) at_ r h
        exact ⟨by omega, by omega, h3⟩

/-- No stand-down was found in a list `findCancel` returned `none` for. -/
theorem findCancel_none {cfg : Cfg} {k : Nat} {chs : List (Ident × ChallengeInfo)} :
    ∀ (l : List Entry), findCancel cfg k chs l = none →
      ∀ e ∈ l, standDown cfg k chs e.ev ≠ some true := by
  intro l
  induction l with
  | nil => intro _ e he; simp at he
  | cons x rest ih =>
    intro h e he
    simp only [findCancel] at h
    split at h
    · simp at h
    · rename_i hx
      rcases List.mem_cons.mp he with rfl | he
      · intro hc; rw [hc] at hx; simp at hx
      · exact ih h e he

/-- A stand-down in the list makes `findCancel` find one. -/
theorem findCancel_some {cfg : Cfg} {k : Nat} {chs : List (Ident × ChallengeInfo)} :
    ∀ (l : List Entry) (e : Entry), e ∈ l → standDown cfg k chs e.ev = some true →
      ∃ c, findCancel cfg k chs l = some c := by
  intro l e he hs
  cases h : findCancel cfg k chs l with
  | some c => exact ⟨c, rfl⟩
  | none => exact absurd hs (findCancel_none l h e he)

/-- A stand-down anywhere in a round's evidence is heard: the round ends cancelled, or it had agreed
before (the hold is then scanned by `findCancel`). It never ends disputed or open, whatever the
coordinators sent. -/
theorem scanRound_hears_standDown {cfg : Cfg} {k : Nat} {node : Ident} {coord : Coordination}
    {r pos : Nat} {dl : Instant} {chs : List (Ident × ChallengeInfo)} :
    ∀ (l : List Entry) (p : List Ident),
      (∃ e ∈ l, standDown cfg k chs e.ev = some true) →
      (∃ t, scanRound cfg k node coord r pos dl chs l p = .cancelled t) ∨
      ∃ t, scanRound cfg k node coord r pos dl chs l p = .agreed t := by
  intro l
  induction l with
  | nil => intro p h; obtain ⟨e, he, _⟩ := h; simp at he
  | cons x rest ih =>
    intro p h
    obtain ⟨e, he, hs⟩ := h
    by_cases hx : standDown cfg k chs x.ev = some true
    · exact .inl ⟨x.recv, by simp [scanRound, hx]⟩
    · have hr : ∃ e ∈ rest, standDown cfg k chs e.ev = some true := by
        rcases List.mem_cons.mp he with rfl | he
        · exact absurd hs hx
        · exact ⟨e, he, hs⟩
      have hd : ∃ t, scanDisputed cfg k chs rest = .cancelled t := by
        obtain ⟨e', he', hs'⟩ := hr
        obtain ⟨t, ht⟩ := findCancel_some rest e' he' hs'
        exact ⟨t, by simp [scanDisputed, ht]⟩
      have hx' : (standDown cfg k chs x.ev == some true) = false := by simp [hx]
      simp only [scanRound, hx', Bool.false_eq_true, ↓reduceIte]
      split
      · split
        · exact ih p hr
        · split
          · exact ih p hr
          · split
            · exact .inl hd
            · split
              · exact .inl hd
              · split
                · exact .inr ⟨_, rfl⟩
                · exact ih _ hr
      · exact ih p hr

/-- When `stopAmong` finds nothing, the list held no stand-down, and every window's silence that stood
before it stands after it. -/
theorem stopAmong_none {cfg : Cfg} {k : Nat} {s : St} :
    ∀ (l pre : List Entry), stopAmong cfg k s pre l = none →
      findCancel cfg k s.challenges l = none ∧
      (allStand s.vouched pre = true → allStand s.vouched (pre ++ l) = true) := by
  intro l
  induction l with
  | nil => intro pre _; exact ⟨rfl, by simp⟩
  | cons x rest ih =>
    intro pre h
    simp only [stopAmong] at h
    split at h
    · simp at h
    · rename_i hx
      split at h
      · rename_i hst
        obtain ⟨h1, h2⟩ := ih _ h
        refine ⟨by simpa [findCancel, hx] using h1, fun _ => ?_⟩
        have := h2 hst
        simpa using this
      · simp at h

/-- Fewer entries deny fewer channels: what stands by a log stands by any part of it. -/
theorem allStand_sub {vs : List Vouched} {l l' : List Entry} (hsub : ∀ e ∈ l, e ∈ l')
    (h : allStand vs l' = true) : allStand vs l = true := by
  unfold allStand at h ⊢
  rw [List.all_eq_true] at h ⊢
  intro v hv
  have := h v hv
  simp only [Vouched.stands, decide_eq_true_eq] at this ⊢
  refine Nat.le_trans this (List.countP_mono_left ?_)
  intro c _ hc
  simp only [Bool.not_eq_true', List.any_eq_false] at hc ⊢
  exact fun e he => hc e (hsub e he)

/-- While the silence stands by the whole log, only a stand-down stops the cycle. -/
theorem stopAmong_cancels {cfg : Cfg} {k : Nat} {s : St} :
    ∀ (l pre : List Entry) (e : End), stopAmong cfg k s pre l = some e →
      (∀ x ∈ pre ++ l, x ∈ cfg.log) → allStand s.vouched cfg.log = true →
      ∃ c, e = .cancelled c := by
  intro l
  induction l with
  | nil => intro pre e h; simp [stopAmong] at h
  | cons x rest ih =>
    intro pre e h hin hall
    simp only [stopAmong] at h
    split at h
    · simp only [Option.some.injEq] at h; exact ⟨_, h.symm⟩
    · split at h
      · exact ih _ _ h (by simpa using hin) hall
      · rename_i hno
        exact absurd (allStand_sub (fun y hy => hin y (by
          rcases List.mem_append.mp hy with hy | hy
          · exact List.mem_append_left _ hy
          · simp only [List.mem_singleton] at hy; subst hy; simp)) hall) hno

/-- What an effect needs (`Ev::action`): R1 on the path, an agreeing round, no stand-down from
the agreement to the end of the hold, every window's silence standing by every entry received by then,
the end of the hold reached, and exactly one new intent. -/
theorem actionEval_effected {cfg : Cfg} {k : Nat} {s s' : St} {eff : Effect}
    {coord : Coordination} {hold : Span} {he : Instant}
    (h : actionEval cfg k s eff coord hold = .stop (.effected he) s') :
    r1 s.path = true ∧ ∃ agreed r,
      runRounds cfg k s.node coord s.t s.challenges coord.rounds 0 = .agreed agreed r ∧
      findCancel cfg k s.challenges (entriesInIncl cfg.log agreed (agreed + hold)) = none ∧
      allStand s.vouched (cfg.log.filter (fun e => decide (e.recv < agreed)) ++
        entriesInIncl cfg.log agreed (agreed + hold)) = true ∧
      he = agreed + hold ∧ he < cfg.now ∧
      s' = { s with intents := s.intents ++
        [⟨effectId (cfg.hash.effect cfg.digest k s.node (effectParts eff).1), (effectParts eff).1, k,
          s.node, he, (effectParts eff).2.1, (effectParts eff).2.2⟩] } := by
  unfold actionEval at h
  split at h
  · simp at h
  · rename_i hr
    simp only [Bool.not_eq_true', Bool.not_eq_false] at hr
    split at h
    · have := unlessWithdrawn_not_effected s.vouched (beforeStandDown cfg k s)
        (.stop (.cancelled ‹Instant›) s) s rfl
      exfalso; rw [h] at this; simp [Res.isEffected] at this
    · have := unlessWithdrawn_not_effected s.vouched cfg.log (.stop (.pending s.node ‹Instant›) s) s rfl
      exfalso; rw [h] at this; simp [Res.isEffected] at this
    · simp at h
    · rename_i agreed r hrr
      simp only at h
      split at h
      · simp at h
      · rename_i hbefore
        simp only [Bool.not_eq_true', Bool.not_eq_false] at hbefore
        split at h
        · rename_i e he'
          simp only [Res.stop.injEq] at h
          obtain ⟨rfl, -⟩ := h
          rcases stopAmong_end _ _ _ he' with ⟨c, hc⟩ | hc <;> simp at hc
        · rename_i hst
          obtain ⟨hfc, hall⟩ := stopAmong_none _ _ hst
          split at h
          · simp at h
          · rename_i hnow
            simp only [Res.stop.injEq, End.effected.injEq] at h
            obtain ⟨rfl, rfl⟩ := h
            exact ⟨hr, agreed, r, hrr, hfc, hall hbefore, rfl, Int.not_le.mp hnow, rfl⟩

end GrandFinale
