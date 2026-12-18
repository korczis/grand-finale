import GrandFinale.Health

/-!
# Whole cycles and whole evaluations

From the step lemmas to statements about `runCycle` (one cycle), `evalCycles` (the cycle loop) and
`evaluate` (`crates/gf-engine/src/eval.rs`, fn `evaluate`).
-/

namespace GrandFinale

/-- `r1` spelled out. -/
theorem r1_spec {path : List Step} (h : r1 path = true) :
    (∃ w ∈ path, w.kind = .window ∧ w.outcome = .elapsed) ∧
    (∃ q ∈ path, q.kind = .quorum ∧ q.outcome = .met) ∧
    (∀ st ∈ path, st.outcome ≠ .unknown) := by
  simp only [r1, Bool.and_eq_true, Bool.not_eq_true', List.any_eq_true, beq_iff_eq,
    List.any_eq_false] at h
  obtain ⟨⟨⟨w, hw, hw1, hw2⟩, ⟨q, hq, hq1, hq2⟩⟩, hu⟩ := h
  refine ⟨⟨w, hw, hw1, hw2⟩, ⟨q, hq, hq1, hq2⟩, ?_⟩
  intro st hst heq
  exact hu st hst (by simp [heq])

/-- A cycle that ends with an effect ended it by an action step from a state the walk reached. -/
theorem runCycle_effected_step {cfg : Cfg} {k m : Nat} {base : List Intent} {fuel : Nat}
    {s0 s' : St} {he : Instant} (h0 : Inv cfg k base s0)
    (h : runCycle cfg k m fuel s0 = (.effected he, s')) :
    ∃ s, Inv cfg k base s ∧ stepNode cfg k m s = .stop (.effected he) s' := by
  have hP : ∀ s s', Inv cfg k base s → stepNode cfg k m s = .next s' → Inv cfg k base s' := by
    intro s s' hs hn
    have := stepNode_inv (m := m) hs
    rw [hn] at this
    exact this
  rcases runCycle_last (Inv cfg k base) hP fuel s0 _ _ h0 h with ⟨s, hs, hst⟩ | ⟨he', -⟩
  · exact ⟨s, hs, hst⟩
  · cases he'

/-- Everything an effect at the end of a cycle implies, read off the final state. -/
theorem runCycle_effected {cfg : Cfg} {k m : Nat} {base : List Intent} {fuel : Nat}
    {s0 s' : St} {he : Instant} (h0 : Inv cfg k base s0)
    (h : runCycle cfg k m fuel s0 = (.effected he, s')) :
    Inv cfg k base s' ∧ r1 s'.path = true ∧
    ∃ n eff coord hold agreed r, cfg.plan.node? s'.node = some n ∧
      n.spec = .action eff coord hold ∧
      runRounds cfg k s'.node coord s'.t s'.challenges coord.rounds 0 = .agreed agreed r ∧
      findCancel cfg k s'.challenges (entriesInIncl cfg.log agreed (agreed + hold)) = none ∧
      allStand s'.vouched (cfg.log.filter (fun e => decide (e.recv < agreed)) ++
        entriesInIncl cfg.log agreed (agreed + hold)) = true ∧
      he = agreed + hold ∧ he < cfg.now := by
  obtain ⟨s, hs, hst⟩ := runCycle_effected_step h0 h
  obtain ⟨n, eff, coord, hold, hn, hsp, ha⟩ := stepNode_effected hst
  obtain ⟨hr1, agreed, r, hrr, hfc, hall, hhe, hnow, rfl⟩ := actionEval_effected ha
  have hinv : Inv cfg k base (runCycle cfg k m fuel s0).2 := runCycle_inv fuel s0 h0
  rw [h] at hinv
  exact ⟨hinv, hr1, n, eff, coord, hold, agreed, r, hn, hsp, hrr, hfc, hall, hhe, hnow⟩

/-- An entry that does not deny a channel and speaks of it within the span says it was healthy and seen
completely. -/
theorem healthy_of_not_denies {c : Ident} {a b f x : Instant} {st : HealthStatus} {complete : Bool}
    {e : Entry} (h : denies c a b e = false)
    (hev : e.ev = .channelHealth c (some f) (some x) st complete) (hx : a < x) (hf : f < b) :
    st = .healthy ∧ complete = true := by
  simp only [denies, hev, beq_self_eq_true, Bool.true_and, hx, hf, decide_true] at h
  cases st <;> cases complete <;> simp_all

/-- Enough channels of `chs` are left of which no entry received by `he` says, for the span `[a, b)`,
anything but that they were healthy and seen completely. -/
def Uncontradicted (cfg : Cfg) (he : Instant) (a b : Instant) (need : Nat) (chs : List Ident) : Prop :=
  ∃ left : List Ident, (∀ c ∈ left, c ∈ chs) ∧ need ≤ left.length ∧ ∀ c ∈ left, ∀ e ∈ cfg.log,
    e.recv ≤ he → ∀ f x st complete,
      e.ev = .channelHealth c (some f) (some x) st complete → a < x → f < b →
      st = .healthy ∧ complete = true

/-- At the moment of an effect, every silence the cycle holds is uncontradicted: its own windows' and
those of the missed cycles before it. -/
theorem runCycle_effected_vouched {cfg : Cfg} {k m fuel : Nat} {sched : Ident} {opn he : Instant}
    {ints : List Intent} {vs : List Vouched} {s' : St}
    (h : runCycle cfg k m fuel (St.init sched opn ints vs) = (.effected he, s')) :
    ∀ v ∈ s'.vouched, Uncontradicted cfg he v.a v.b v.need v.channels := by
  intro v hvm
  obtain ⟨-, -, _, _, _, _, agreed, _, -, -, -, -, hall, hhe, -⟩ :=
    runCycle_effected (inv_init cfg k sched opn ints vs) h
  have hst := List.all_eq_true.mp hall v hvm
  simp only [Vouched.stands, decide_eq_true_eq, List.countP_eq_length_filter] at hst
  refine ⟨_, fun c hc => (List.mem_filter.mp hc).1, hst, ?_⟩
  intro ch hch e hel her f x st complete hev hx hf
  have hno := (List.mem_filter.mp hch).2
  simp only [Bool.not_eq_true', List.any_eq_false, Bool.not_eq_true] at hno
  refine healthy_of_not_denies (hno e ?_) hev hx hf
  rcases Int.lt_or_le e.recv agreed with hlt | hge
  · exact List.mem_append_left _ (List.mem_filter.mpr ⟨hel, by simpa using hlt⟩)
  · exact List.mem_append_right _ (entriesInIncl_mem.mpr ⟨hel, hge, by rw [← hhe]; exact her⟩)

/-- An effect stands on silence that nothing contradicts (ADR 0017): for every window the cycle passed
by `elapsed`, as many channels as that window needs are left uncontradicted over a span of its
duration; and so is every silence the cycle was handed by the missed cycles before it (`vs`). -/
theorem runCycle_effected_silence {cfg : Cfg} {k m fuel : Nat} {sched : Ident} {opn he : Instant}
    {ints : List Intent} {vs : List Vouched} {s' : St}
    (h : runCycle cfg k m fuel (St.init sched opn ints vs) = (.effected he, s')) :
    (∀ w ∈ s'.path, w.kind = .window → w.outcome = .elapsed →
      ∃ n c d req mh, cfg.plan.node? w.node = some n ∧ n.spec = .window c d req mh ∧
        ∃ a chs, Uncontradicted cfg he a (a + d) mh chs) ∧
    (∀ v ∈ vs, Uncontradicted cfg he v.a v.b v.need v.channels) := by
  have hv : VouchInv cfg vs (runCycle cfg k m fuel (St.init sched opn ints vs)).2 :=
    runCycle_state (VouchInv cfg vs) (fun _ hs => stepNode_vouch hs) fuel _
      ⟨fun _ hv => hv, by simp [St.init]⟩
  rw [h] at hv
  refine ⟨?_, fun v hm => runCycle_effected_vouched h v (hv.1 v hm)⟩
  intro w hw hk ho
  obtain ⟨v, hvm, -, n, c, d, req, hn, hsp, hb⟩ := hv.2 w hw hk ho
  exact ⟨n, c, d, req, v.need, hn, hsp, v.a, v.channels, hb ▸ runCycle_effected_vouched h v hvm⟩

/-- Every intent the cycle loop produces is `IntentOK`. -/
theorem evalCycles_intents (cfg : Cfg) (sched : Ident) (first every : Instant) :
    ∀ (fuel k : Nat) (opn : Instant) (missed : Nat) (ints : List Intent) (vs : List Vouched),
      (∀ i ∈ ints, IntentOK cfg i) →
      ∀ i ∈ (evalCycles cfg sched first every fuel k opn missed ints vs).2, IntentOK cfg i := by
  intro fuel
  induction fuel with
  | zero => intro k opn missed ints vs hints; simpa [evalCycles] using hints
  | succ n ih =>
    intro k opn missed ints vs hints
    simp only [evalCycles]
    split
    · exact hints
    · have hr := (runCycle_inv (m := missed) (cfg.plan.nodes.length + 1) _
        (inv_init cfg k sched opn ints vs)).2
      have hall : ∀ i ∈ (runCycle cfg k missed (cfg.plan.nodes.length + 1)
          (St.init sched opn ints vs)).2.intents, IntentOK cfg i :=
        fun i hi => (hr i hi).elim (hints i) id
      split
      · exact hall
      · exact hall
      · exact hall
      · exact ih _ _ _ _ _ hall
      · exact ih _ _ _ _ _ hall

/-- Every intent `evaluate` returns is `IntentOK` for the context it built. -/
theorem evaluate_intents {crypto : Crypto} {pol : Policies} {hash : Hashes}
    {digestOf : Plan → Digest} {valid : Plan → Bool} {p : Plan} {raw : List RawEntry}
    {now : Instant} {st : Status} {ints : List Intent}
    (h : evaluate crypto pol hash digestOf valid p raw now = (st, ints)) :
    ∀ i ∈ ints, IntentOK (mkCfg crypto pol hash digestOf p raw now) i := by
  unfold evaluate at h
  split at h
  · simp only [Prod.mk.injEq] at h; obtain ⟨-, rfl⟩ := h; simp
  · split at h
    · rename_i sched every first _
      split at h
      · simp only [Prod.mk.injEq] at h; obtain ⟨-, rfl⟩ := h; simp
      · have := evalCycles_intents (mkCfg crypto pol hash digestOf p raw now) sched first every
          MAX_CYCLES 0 first 0 [] [] (by simp)
        rw [h] at this
        exact this
    · simp only [Prod.mk.injEq] at h; obtain ⟨-, rfl⟩ := h; simp

/-- An unauthorized revision produces no intent at all. -/
theorem evaluate_unauthorized {crypto : Crypto} {pol : Policies} {hash : Hashes}
    {digestOf : Plan → Digest} {valid : Plan → Bool} {p : Plan} {raw : List RawEntry}
    {now : Instant} (hauth : authValid crypto p (digestOf p) = false) :
    (evaluate crypto pol hash digestOf valid p raw now).2 = [] := by
  unfold evaluate
  split
  · rfl
  · split
    · simp [hauth]
    · rfl

end GrandFinale
