import GrandFinale.Scans

/-!
# Invariants of the walk

`CycleInv` ties every step a cycle took to the evidence behind it: a quorum passed by `met` had
enough distinct friends' valid no-contact attestations in the log; a window passed by `elapsed`
had enough channels verified healthy and complete. `IntentsInv` says every intent is bound to the
pinned plan digest and names the recipients the plan declares for it. `stepNode` preserves both,
so every state a cycle reaches satisfies them.
-/

namespace GrandFinale

/-- Friend `f` sent a valid, signed no-contact attestation for cycle `k`, received in the log. -/
def ValidNoContact (cfg : Cfg) (k : Nat) (f : Ident) : Prop :=
  ∃ e ∈ cfg.log, ∃ n basis exp sig v, e.ev = .attestation f k n .noContact basis exp sig ∧
    cfg.plan.verifier? f = some v ∧
    cfg.crypto.verify v.pk (.attest cfg.digest k n f .noContact basis exp) sig = true

/-- Quorum node `q` is met by evidence: at least its threshold of distinct friend keys behind
valid no-contact attestations of cycle `k`. -/
def QuorumMet (cfg : Cfg) (k : Nat) (q : Ident) : Prop :=
  ∃ n att thr raise, cfg.plan.node? q = some n ∧ n.spec = .quorum att thr raise ∧
    ∃ fs : List Ident, (∀ f ∈ fs, ValidNoContact cfg k f) ∧ thr ≤ distinctKeys cfg.plan fs

/-- Window node `w` elapsed on evidence: at least `minHealthy` distinct channels verified healthy and
complete, by entries of the log, for a whole window of its duration. -/
def WindowMet (cfg : Cfg) (w : Ident) : Prop :=
  ∃ n c d req mh, cfg.plan.node? w = some n ∧ n.spec = .window c d req mh ∧
    ∃ (chs : List Ident) (a : Instant) (seen : List Entry), chs.Nodup ∧ (∀ e ∈ seen, e ∈ cfg.log) ∧
      mh ≤ (chs.filter (fun c => healthy c a (a + d) seen)).length

/-- A step of the path is backed by evidence. -/
def StepOK (cfg : Cfg) (k : Nat) (st : Step) : Prop :=
  (st.kind = .quorum → st.outcome = .met → QuorumMet cfg k st.node) ∧
  (st.kind = .window → st.outcome = .elapsed → WindowMet cfg st.node)

/-- The invariant of the cycle state. -/
structure CycleInv (cfg : Cfg) (k : Nat) (s : St) : Prop where
  path : ∀ st ∈ s.path, StepOK cfg k st
  attests : ∀ a r, (a, r) ∈ s.attests → ∀ f ∈ r.noContact, ValidNoContact cfg k f
  challenges : ∀ c ch, (c, ch) ∈ s.challenges →
    ch.nonce = cfg.hash.nonce cfg.digest k c (some ch.purpose)

/-- An intent is bound to the pinned digest and names the recipients the plan declares. -/
def IntentOK (cfg : Cfg) (i : Intent) : Prop :=
  i.effectId = effectId (cfg.hash.effect cfg.digest i.cycle i.node i.kind) ∧
  (i.kind = .challenge → i.recipients = [cfg.plan.principal] ∧ i.document = none) ∧
  (i.kind = .escalationNotice → i.document = none ∧ ∃ n fs d g lo hi ct,
    cfg.plan.node? i.node = some n ∧ n.spec = .attestation fs d g lo hi ct ∧ i.recipients = fs) ∧
  (i.kind ≠ .challenge → i.kind ≠ .escalationNotice → ∃ n eff coord hold,
    cfg.plan.node? i.node = some n ∧ n.spec = .action eff coord hold ∧ effectParts eff = (i.kind, i.recipients, i.document))

/-- Every intent so far was carried in from `base` (earlier cycles) or is `IntentOK`. -/
def IntentsInv (cfg : Cfg) (base : List Intent) (s : St) : Prop :=
  ∀ i ∈ s.intents, i ∈ base ∨ IntentOK cfg i

/-- Both invariants. -/
def Inv (cfg : Cfg) (k : Nat) (base : List Intent) (s : St) : Prop :=
  CycleInv cfg k s ∧ IntentsInv cfg base s

theorem inv_init (cfg : Cfg) (k : Nat) (sched : Ident) (opn : Instant) (ints : List Intent)
    (vs : List Vouched) :
    Inv cfg k ints (St.init sched opn ints vs) :=
  ⟨⟨by simp [St.init], by simp [St.init], by simp [St.init]⟩, fun _ hi => Or.inl hi⟩

theorem inv_advance {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {kind : Kind} {o : Outcome} {t : Instant}
    (h : Inv cfg k base s) (hs : StepOK cfg k ⟨s.node, kind, o⟩) :
    Inv cfg k base (advance cfg s kind o t).state := by
  obtain ⟨hp, hc, ha, hi, -⟩ := advance_state cfg s kind o t
  refine ⟨⟨?_, ?_, ?_⟩, ?_⟩
  · rw [hp]; intro st hst
    rcases List.mem_cons.mp hst with rfl | hst
    · exact hs
    · exact h.1.path st hst
  · rw [ha]; exact h.1.attests
  · rw [hc]; exact h.1.challenges
  · unfold IntentsInv; rw [hi]; exact h.2

theorem stepOK_trivial {cfg : Cfg} {k : Nat} {node : Ident} {kind : Kind} {o : Outcome}
    (h1 : kind ≠ .quorum ∨ o ≠ .met) (h2 : kind ≠ .window ∨ o ≠ .elapsed) :
    StepOK cfg k ⟨node, kind, o⟩ := by
  constructor
  · intro hk ho; simp at hk ho; subst hk; subst ho; simp at h1
  · intro hk ho; simp at hk ho; subst hk; subst ho; simp at h2

theorem inv_routeUnknown {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {kind : Kind} (h : Inv cfg k base s) :
    Inv cfg k base (routeUnknown cfg s kind).state := by
  obtain ⟨hp, hc, ha, hi, -⟩ := routeUnknown_state cfg s kind
  refine ⟨⟨?_, ?_, ?_⟩, ?_⟩
  · rw [hp]; intro st hst
    rcases List.mem_cons.mp hst with rfl | hst
    · exact stepOK_trivial (Or.inr (by simp)) (Or.inr (by simp))
    · exact h.1.path st hst
  · rw [ha]; exact h.1.attests
  · rw [hc]; exact h.1.challenges
  · unfold IntentsInv; rw [hi]; exact h.2

theorem inv_stop {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {e : End} (h : Inv cfg k base s) :
    Inv cfg k base (Res.stop e s).state := h

theorem inv_unlessWithdrawn {cfg : Cfg} {k : Nat} {base : List Intent} {vs : List Vouched}
    {l : List Entry} {r : Res} {s : St} (hr : Inv cfg k base r.state) (hs : Inv cfg k base s) :
    Inv cfg k base (unlessWithdrawn vs l r s).state := by
  unfold unlessWithdrawn; split
  · exact hr
  · exact hs

theorem challengeStep_inv {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {cs : List Ident} {p : Ident}
    (h : Inv cfg k base s) : Inv cfg k base (challengeStep cfg k s cs p).state := by
  unfold challengeStep; dsimp only
  split
  · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))
  · apply inv_advance _ (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))
    refine ⟨⟨h.1.path, h.1.attests, ?_⟩, ?_⟩
    · intro c ch hm
      rcases List.mem_cons.mp hm with hm | hm
      · simp only [Prod.mk.injEq] at hm
        obtain ⟨rfl, rfl⟩ := hm
        rfl
      · exact h.1.challenges c ch hm
    · intro i hi
      rcases List.mem_append.mp hi with hi | hi
      · exact h.2 i hi
      · simp only [List.mem_singleton] at hi
        subst hi
        refine Or.inr ⟨rfl, fun _ => ⟨rfl, rfl⟩, ?_, ?_⟩
        · intro hk; simp at hk
        · intro hk; simp at hk

/-- The entries a settled window reads after its end come from the list it was given. -/
theorem settled_got {chs : List Ident} {a b limit now : Instant} {early : List Entry} :
    ∀ (rest : List Entry) (t : Instant) (got : List Entry) (r : Instant × List Entry),
      settled chs a b limit now early t got rest = some r → ∀ e ∈ r.2, e ∈ got ∨ e ∈ rest := by
  intro rest
  induction rest with
  | nil =>
    intro t got r h e he
    unfold settled at h
    split at h
    · simp only [Option.some.injEq] at h; subst h; exact Or.inl he
    · dsimp only at h
      split at h
      · simp at h
      · simp only [Option.some.injEq] at h; subst h; exact Or.inl he
  | cons x rest ih =>
    intro t got r h e he
    unfold settled at h
    split at h
    · simp only [Option.some.injEq] at h; subst h; exact Or.inl he
    · rcases ih _ _ _ h e he with h' | h'
      · rcases List.mem_append.mp h' with h' | h'
        · exact Or.inl h'
        · simp only [List.mem_singleton] at h'; subst h'; exact Or.inr List.mem_cons_self
      · exact Or.inr (List.mem_cons_of_mem _ h')

/-- What a window has heard changes neither invariant: no challenge gets another nonce or purpose. -/
theorem inv_hears {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} (c : Ident) (l : List Entry)
    (h : Inv cfg k base s) : Inv cfg k base (s.hears c l) := by
  refine ⟨⟨h.1.path, h.1.attests, ?_⟩, h.2⟩
  intro c' ch hm
  obtain ⟨⟨c₀, ch₀⟩, hm₀, heq⟩ := List.mem_map.mp hm
  have hold := h.1.challenges c₀ ch₀ hm₀
  by_cases hc : (c₀ == c) = true
  · simp only [hc, ite_true, Prod.mk.injEq] at heq
    obtain ⟨rfl, rfl⟩ := heq; exact hold
  · simp only [hc] at heq
    obtain ⟨rfl, rfl⟩ := heq; exact hold

theorem windowOver_inv {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {c : Ident} {ch : ChallengeInfo}
    {d : Span} {req mh : Nat}
    {n : Node} (hn : cfg.plan.node? s.node = some n) (hsp : n.spec = .window c d req mh)
    (h : Inv cfg k base s) : Inv cfg k base (windowOver cfg k s ch d req mh).state := by
  unfold windowOver; dsimp only
  · split
    · exact h
    · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inr (by simp)))
    · split
      · exact h
      · split
        · exact h
        · split
          · split
            · exact h
            · exact h
          · rename_i t got hgot
            split
            · exact h
            · split
              · rename_i hh
                have hv : Inv cfg k base { s with vouched := ⟨s.node, s.t, s.t + d,
                    (dedupNat ch.channels).filter (fun c => healthy c s.t (s.t + d)
                      (cfg.log.filter (fun e => decide (e.recv < s.t + d)) ++ got)), mh⟩ :: s.vouched } :=
                  ⟨⟨h.1.path, h.1.attests, h.1.challenges⟩, h.2⟩
                apply inv_advance hv
                refine ⟨fun hk => by simp at hk, fun _ _ => ⟨n, c, d, req, mh, hn, hsp, dedupNat ch.channels,
                  s.t, _, nodup_dedupNat _, ?_, hh⟩⟩
                intro e he
                rcases List.mem_append.mp he with he | he
                · exact (List.mem_filter.mp he).1
                · have := settled_got _ _ _ _ hgot e he
                  simp only [List.not_mem_nil, false_or] at this
                  exact (List.mem_filter.mp this).1
              · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inr (by simp)))

theorem windowStep_inv {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {c : Ident} {d : Span} {req mh : Nat}
    {n : Node} (hn : cfg.plan.node? s.node = some n) (hsp : n.spec = .window c d req mh)
    (h : Inv cfg k base s) : Inv cfg k base (windowStep cfg k s c d req mh).state := by
  unfold windowStep; dsimp only
  split
  · exact inv_routeUnknown h
  · split
    · exact inv_routeUnknown h
    · exact windowOver_inv hn hsp (inv_hears _ _ h)

theorem branchStep_inv {cfg : Cfg} {k m : Nat} {base : List Intent} {s : St} {rs : List Ident} (h : Inv cfg k base s) :
    Inv cfg k base (branchStep cfg k m s rs).state := by
  unfold branchStep
  split
  · split
    · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))
    · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))
  · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))

theorem attestOk_true {cfg : Cfg} {k : Nat} {friends : List Ident} {nonce : Nat} {ee : Instant}
    {f : Ident} {c n : Nat} {obs : Observation} {basis : Digest} {exp : Instant} {sig : Sig}
    (h : attestOk cfg k friends nonce ee (.attestation f c n obs basis exp sig) = true) :
    f ∈ friends ∧ c = k ∧ n = nonce ∧ exp = ee ∧ ∃ v, cfg.plan.verifier? f = some v ∧
      cfg.crypto.verify v.pk (.attest cfg.digest k n f obs basis exp) sig = true := by
  unfold attestOk at h
  cases hv : cfg.plan.verifier? f with
  | none => simp [hv] at h
  | some v =>
    simp only [hv, Bool.and_eq_true, List.contains_iff_mem, beq_iff_eq] at h
    obtain ⟨⟨⟨⟨h1, h2⟩, h3⟩, h4⟩, h5⟩ := h
    exact ⟨h1, h2, h3, h4, v, rfl, h5⟩

/-- Every friend the attestation scan collects as `no contact` sent a valid no-contact
attestation for this cycle. -/
theorem scanAttest_collected {cfg : Cfg} {k : Nat} {friends : List Ident} {nonce : Nat}
    {ee : Instant} {ct : Nat} {chs : List (Ident × ChallengeInfo)} :
    ∀ (l : List Entry) (seen : List (Ident × Observation)) (res res' : AttestResult),
      (∀ e ∈ l, e ∈ cfg.log) → (∀ f ∈ res.noContact, ValidNoContact cfg k f) →
      scanAttest cfg k friends nonce ee ct chs l seen res = .collected res' →
      ∀ f ∈ res'.noContact, ValidNoContact cfg k f := by
  intro l
  induction l with
  | nil =>
    intro seen res res' _ hres h
    simp only [scanAttest, AttOut.collected.injEq] at h
    subst h; exact hres
  | cons e rest ih =>
    intro seen res res' hl hres h
    have hrest : ∀ x ∈ rest, x ∈ cfg.log := fun x hx => hl x (List.mem_cons_of_mem _ hx)
    simp only [scanAttest] at h
    split at h
    · simp at h
    · split at h
      · rename_i friend c n obs basis exp sig hev
        split at h
        · rename_i hok
          rw [hev] at hok
          split at h
          · split at h
            · exact ih _ _ _ hrest hres h
            · refine ih _ _ _ hrest ?_ h
              intro f hf
              simp only [List.mem_filter] at hf
              exact hres f hf.1
          · split at h
            · refine ih _ _ _ hrest ?_ h
              intro f hf
              rcases List.mem_cons.mp hf with rfl | hf
              · obtain ⟨-, rfl, -, -, v, hv, hver⟩ := attestOk_true hok
                exact ⟨e, hl e List.mem_cons_self, n, basis, exp, sig, v, hev, hv, hver⟩
              · exact hres f hf
            · split at h
              · simp at h
              · exact ih _ _ _ hrest hres h
        · exact ih _ _ _ hrest hres h
      · exact ih _ _ _ hrest hres h

theorem entriesIn_sub {log : List Entry} {a b : Instant} : ∀ e ∈ entriesIn log a b, e ∈ log := by
  intro e he; exact (List.mem_filter.mp he).1

theorem entriesInIncl_mem {log : List Entry} {a b : Instant} {e : Entry} :
    e ∈ entriesInIncl log a b ↔ e ∈ log ∧ a ≤ e.recv ∧ e.recv ≤ b := by
  simp [entriesInIncl, List.mem_filter]

theorem entriesIn_mem {log : List Entry} {a b : Instant} {e : Entry} :
    e ∈ entriesIn log a b ↔ e ∈ log ∧ a ≤ e.recv ∧ e.recv < b := by
  simp [entriesIn, List.mem_filter]

theorem attestStep_inv {cfg : Cfg} {k m : Nat} {base : List Intent} {s : St} {fs : List Ident} {d : Span} {g : Bool}
    {lo hi : Span} {ct : Nat} {n : Node} (hn : cfg.plan.node? s.node = some n)
    (hsp : n.spec = .attestation fs d g lo hi ct) (h : Inv cfg k base s) :
    Inv cfg k base (attestStep cfg k m s fs d g lo hi ct).state := by
  unfold attestStep; dsimp only
  split
  · exact inv_routeUnknown h
  · rename_i dd hdd
    -- the state after the escalation notice
    have h1 : Inv cfg k base (if s.intents.any (fun i => i.kind == .escalationNotice && i.cycle == k &&
        i.node == s.node) = true then s else { s with intents := s.intents ++
          [⟨effectId (cfg.hash.effect cfg.digest k s.node .escalationNotice), .escalationNotice, k,
            s.node, s.t, fs, none⟩] }) := by
      split
      · exact h
      · refine ⟨⟨h.1.path, h.1.attests, h.1.challenges⟩, ?_⟩
        intro i hmem
        rcases List.mem_append.mp hmem with hmem | hmem
        · exact h.2 i hmem
        · simp only [List.mem_singleton] at hmem
          subst hmem
          refine Or.inr ⟨rfl, fun hk => by simp at hk, fun _ => ⟨rfl, n, fs, d, g, lo, hi, ct, hn, hsp, rfl⟩,
            fun _ hk => absurd rfl hk⟩
    split
    · exact inv_unlessWithdrawn h1 h1
    · exact inv_unlessWithdrawn
        (inv_advance h1 (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))) h1
    · rename_i res hres
      apply inv_unlessWithdrawn _ h1
      split
      · exact h1
      · apply inv_advance _ (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))
        refine ⟨⟨h1.1.path, ?_, h1.1.challenges⟩, h1.2⟩
        intro a r hm
        rcases List.mem_cons.mp hm with hm | hm
        · simp only [Prod.mk.injEq] at hm
          obtain ⟨rfl, rfl⟩ := hm
          exact scanAttest_collected _ _ _ _ entriesIn_sub (by simp) hres
        · exact h1.1.attests a r hm

theorem quorumNeed_ge {cfg : Cfg} {k m : Nat} {node : Ident} {thr : Nat} {raise : Bool}
    {fr : Nat} {v : Int} (h : quorumNeed cfg k m node thr raise fr = some v) : (thr : Int) ≤ v := by
  unfold quorumNeed at h
  split at h
  · split at h
    · split at h
      · rename_i w _ hb
        simp only [Option.some.injEq] at h
        subst h
        simp only [Bool.and_eq_true, decide_eq_true_eq] at hb
        exact hb.1
      · simp at h
    · simp at h
  · simp only [Option.some.injEq] at h
    subst h
    exact Int.le_refl _

theorem quorumStep_inv {cfg : Cfg} {k m : Nat} {base : List Intent} {s : St} {a : Ident} {thr : Nat} {raise : Bool}
    {n : Node} (hn : cfg.plan.node? s.node = some n) (hsp : n.spec = .quorum a thr raise)
    (h : Inv cfg k base s) : Inv cfg k base (quorumStep cfg k m s a thr raise).state := by
  unfold quorumStep
  split
  · exact inv_advance h (stepOK_trivial (Or.inr (by simp)) (Or.inl (by simp)))
  · exact inv_advance h (stepOK_trivial (Or.inr (by simp)) (Or.inl (by simp)))
  · rename_i need r hneed hr
    split
    · exact inv_advance h (stepOK_trivial (Or.inr (by simp)) (Or.inl (by simp)))
    · split
      · rename_i hge
        apply inv_advance h
        refine ⟨fun _ _ => ⟨n, a, thr, raise, hn, hsp, r.noContact,
          h.1.attests a r (lk_mem hr), ?_⟩, fun hk => by simp at hk⟩
        have := quorumNeed_ge hneed
        omega
      · exact inv_advance h (stepOK_trivial (Or.inr (by simp)) (Or.inl (by simp)))

theorem actionEval_intents (cfg : Cfg) (k : Nat) (s : St) (eff : Effect) (coord : Coordination)
    (hold : Span) :
    (actionEval cfg k s eff coord hold).state.intents = s.intents ∨
    ∃ he s', actionEval cfg k s eff coord hold = .stop (.effected he) s' := by
  unfold actionEval unlessWithdrawn; dsimp only
  repeat' split
  all_goals first | exact Or.inl rfl | exact Or.inr ⟨_, _, rfl⟩

theorem actionEval_inv {cfg : Cfg} {k : Nat} {base : List Intent} {s : St} {eff : Effect} {coord : Coordination}
    {hold : Span} {n : Node} (hn : cfg.plan.node? s.node = some n)
    (hsp : n.spec = .action eff coord hold) (h : Inv cfg k base s) :
    Inv cfg k base (actionEval cfg k s eff coord hold).state := by
  obtain ⟨hp, -, -, hc, ha, -⟩ := actionEval_state cfg k s eff coord hold
  refine ⟨⟨?_, ?_, ?_⟩, ?_⟩
  · rw [hp]; exact h.1.path
  · rw [ha]; exact h.1.attests
  · rw [hc]; exact h.1.challenges
  · rcases actionEval_intents cfg k s eff coord hold with hi | ⟨he, s', hr⟩
    · unfold IntentsInv; rw [hi]; exact h.2
    · rw [hr]
      obtain ⟨-, agreed, r, -, -, -, -, -, rfl⟩ := actionEval_effected hr
      intro i hmem
      rcases List.mem_append.mp hmem with hmem | hmem
      · exact h.2 i hmem
      · simp only [List.mem_singleton] at hmem
        subst hmem
        refine Or.inr ⟨rfl, ?_, ?_, ?_⟩
        · intro hk; cases eff <;> simp [effectParts] at hk
        · intro hk; cases eff <;> simp [effectParts] at hk
        · intro _ _; exact ⟨n, eff, coord, hold, hn, hsp, rfl⟩

/-- The step function preserves both invariants. -/
theorem stepNode_inv {cfg : Cfg} {k m : Nat} {base : List Intent} {s : St} (h : Inv cfg k base s) :
    Inv cfg k base (stepNode cfg k m s).state := by
  unfold stepNode
  split
  · exact h
  · rename_i n hn
    split
    · exact inv_advance h (stepOK_trivial (Or.inl (by simp)) (Or.inl (by simp)))
    · exact challengeStep_inv h
    · rename_i hsp; exact windowStep_inv hn hsp h
    · exact branchStep_inv h
    · rename_i hsp; exact attestStep_inv hn hsp h
    · rename_i hsp; exact quorumStep_inv hn hsp h
    · rename_i hsp; exact actionEval_inv hn hsp h
    · exact h
    · exact h

/-- Every window step passed by `elapsed` left behind what its silence stands on: as many verified
channels as that window's node needs, over a span of its duration; and what the missed cycles before
stood on (`vs`) is still held. -/
def VouchInv (cfg : Cfg) (vs : List Vouched) (s : St) : Prop :=
  (∀ v ∈ vs, v ∈ s.vouched) ∧
  ∀ st ∈ s.path, st.kind = .window → st.outcome = .elapsed → ∃ v ∈ s.vouched, v.node = st.node ∧
    ∃ n c d req, cfg.plan.node? st.node = some n ∧ n.spec = .window c d req v.need ∧ v.b = v.a + d

theorem vouch_same {cfg : Cfg} {vs : List Vouched} {s s' : St} (h : VouchInv cfg vs s) (hp : s'.path = s.path)
    (hv : s'.vouched = s.vouched) : VouchInv cfg vs s' := by
  unfold VouchInv; rw [hp, hv]; exact h

theorem vouch_cons {cfg : Cfg} {vs : List Vouched} {s s' : St} {st : Step} (h : VouchInv cfg vs s)
    (ho : st.kind ≠ .window ∨ st.outcome ≠ .elapsed) (hp : s'.path = st :: s.path)
    (hv : s'.vouched = s.vouched) : VouchInv cfg vs s' := by
  unfold VouchInv; rw [hp, hv]
  refine ⟨h.1, ?_⟩
  intro x hx hk he
  rcases List.mem_cons.mp hx with rfl | hx
  · rcases ho with ho | ho
    · exact absurd hk ho
    · exact absurd he ho
  · exact h.2 x hx hk he

theorem advance_vouched (cfg : Cfg) (s : St) (kind : Kind) (o : Outcome) (t : Instant) :
    (advance cfg s kind o t).state.vouched = s.vouched := by
  unfold advance; dsimp only; split <;> rfl

theorem vouch_advance {cfg : Cfg} {vs : List Vouched} {s : St} {kind : Kind} {o : Outcome} {t : Instant}
    (h : VouchInv cfg vs s) (ho : kind ≠ .window ∨ o ≠ .elapsed) :
    VouchInv cfg vs (advance cfg s kind o t).state :=
  vouch_cons h (st := ⟨s.node, kind, o⟩) ho (advance_state cfg s kind o t).1
    (advance_vouched cfg s kind o t)

theorem vouch_routeUnknown {cfg : Cfg} {vs : List Vouched} {s : St} {kind : Kind} (h : VouchInv cfg vs s) :
    VouchInv cfg vs (routeUnknown cfg s kind).state :=
  vouch_cons h (st := ⟨s.node, kind, .unknown⟩) (Or.inr (by simp)) (routeUnknown_state cfg s kind).1
    (by unfold routeUnknown; dsimp only; repeat' split
        all_goals rfl)

theorem vouch_unlessWithdrawn {cfg : Cfg} {vs ws : List Vouched} {l : List Entry} {r : Res} {s : St}
    (hr : VouchInv cfg vs r.state) (hs : VouchInv cfg vs s) :
    VouchInv cfg vs (unlessWithdrawn ws l r s).state := by
  unfold unlessWithdrawn; split
  · exact hr
  · exact hs

theorem windowOver_vouch {cfg : Cfg} {vs : List Vouched} {k : Nat} {s : St} {c : Ident} {ch : ChallengeInfo}
    {d : Span} {req mh : Nat}
    {n : Node} (hn : cfg.plan.node? s.node = some n) (hsp : n.spec = .window c d req mh)
    (h : VouchInv cfg vs s) : VouchInv cfg vs (windowOver cfg k s ch d req mh).state := by
  unfold windowOver; dsimp only
  · split
    · exact h
    · exact vouch_advance h (Or.inr (by simp))
    · split
      · exact h
      · split
        · exact h
        · split
          · split
            · exact h
            · exact h
          · split
            · exact h
            · split
              · unfold VouchInv
                rw [(advance_state ..).1, advance_vouched]
                refine ⟨fun v hv => List.mem_cons_of_mem _ (h.1 v hv), ?_⟩
                intro x hx hk he
                rcases List.mem_cons.mp hx with rfl | hx
                · exact ⟨_, List.mem_cons_self, rfl, n, c, d, req, hn, hsp, rfl⟩
                · obtain ⟨v, hv, hrest⟩ := h.2 x hx hk he
                  exact ⟨v, List.mem_cons_of_mem _ hv, hrest⟩
              · exact vouch_advance h (Or.inr (by simp))

theorem windowStep_vouch {cfg : Cfg} {vs : List Vouched} {k : Nat} {s : St} {c : Ident} {d : Span} {req mh : Nat}
    {n : Node} (hn : cfg.plan.node? s.node = some n) (hsp : n.spec = .window c d req mh)
    (h : VouchInv cfg vs s) : VouchInv cfg vs (windowStep cfg k s c d req mh).state := by
  unfold windowStep; dsimp only
  split
  · exact vouch_routeUnknown h
  · split
    · exact vouch_routeUnknown h
    · exact windowOver_vouch hn hsp (vouch_same h rfl rfl)

/-- The step function keeps what every elapsed window stands on. -/
theorem stepNode_vouch {cfg : Cfg} {vs : List Vouched} {k m : Nat} {s : St} (h : VouchInv cfg vs s) :
    VouchInv cfg vs (stepNode cfg k m s).state := by
  unfold stepNode
  split
  · exact h
  · rename_i n hn
    split
    · exact vouch_advance h (Or.inl (by simp))
    · unfold challengeStep; dsimp only
      split
      · exact vouch_advance h (Or.inl (by simp))
      · exact vouch_advance (vouch_same h rfl rfl) (Or.inl (by simp))
    · rename_i hsp; exact windowStep_vouch hn hsp h
    · unfold branchStep
      repeat' split
      all_goals exact vouch_advance h (Or.inl (by simp))
    · unfold attestStep; dsimp only
      split
      · exact vouch_routeUnknown h
      · have h1 : ∀ (b : Bool) (x : List Intent),
            VouchInv cfg vs (if b = true then s else { s with intents := x }) := by
          intro b x; split
          · exact h
          · exact vouch_same h rfl rfl
        split
        · exact vouch_unlessWithdrawn (h1 _ _) (h1 _ _)
        · exact vouch_unlessWithdrawn (vouch_advance (h1 _ _) (Or.inl (by simp))) (h1 _ _)
        · apply vouch_unlessWithdrawn _ (h1 _ _)
          split
          · exact h1 _ _
          · exact vouch_advance (vouch_same (h1 _ _) rfl rfl) (Or.inl (by simp))
    · unfold quorumStep
      repeat' split
      all_goals exact vouch_advance h (Or.inl (by simp))
    · rename_i eff coord hold _
      obtain ⟨hp, -, -, -, -, hv⟩ := actionEval_state cfg k s eff coord hold
      exact vouch_same h hp hv
    · exact h
    · exact h

/-- Every state a cycle ends in satisfies both invariants. -/
theorem runCycle_inv {cfg : Cfg} {k m : Nat} {base : List Intent} (fuel : Nat) (s0 : St)
    (h : Inv cfg k base s0) : Inv cfg k base (runCycle cfg k m fuel s0).2 :=
  runCycle_state (Inv cfg k base) (fun _ hs => stepNode_inv hs) fuel s0 h

end GrandFinale
