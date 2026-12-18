import GrandFinale.Cycle

/-!
# Channel health: what makes silence count

`Ev::observed` (`crates/gf-engine/src/eval.rs`) is the only way a window's silence becomes
`elapsed`: silence counts only when healthy and complete reports cover the whole window, each up to
the moment it was received and no further. These lemmas say when it can and cannot be true.
-/

namespace GrandFinale

/-- One overlapping report that is not healthy or not complete makes the scan fail. -/
theorem healthScan_none_of_bad {c : Ident} {a b : Instant} {f x : Instant} {st : HealthStatus}
    {complete : Bool} (hbad : st ≠ .healthy ∨ complete = false) :
    ∀ (l : List Entry) (e : Entry), e ∈ l →
      e.ev = .channelHealth c (some f) (some x) st complete → a < x → f < b →
      healthScan c a b l = none := by
  intro l
  induction l with
  | nil => intro e he; simp at he
  | cons e' rest ih =>
    intro e he hev hx hf
    rcases List.mem_cons.mp he with rfl | hmem
    · have h2 : ¬ x ≤ a := Int.not_le.mpr hx
      have h3 : ¬ b ≤ f := Int.not_le.mpr hf
      simp only [healthScan, hev, ge_iff_le, ite_false, bne_self_eq_false, Bool.false_eq_true,
        h2, h3, decide_false, Bool.or_self]
      rcases hbad with hb | hb
      · simp [hb]
      · simp [hb]
    · have ih' := ih e hmem hev hx hf
      simp only [healthScan]
      split
      · split
        · exact ih'
        · split
          · exact ih'
          · split
            · rfl
            · rw [ih']; rfl
      · exact ih'

/-- INV-003, the engine half: a channel with one overlapping report of unknown or failed
completeness among the entries the decision reads is never verified healthy. -/
theorem healthy_false_of_unverified (c : Ident) (a b : Instant) (seen : List Entry) (e : Entry)
    (he : e ∈ seen) {f x : Instant} {st : HealthStatus} {complete : Bool}
    (hev : e.ev = .channelHealth c (some f) (some x) st complete) (hx : a < x) (hf : f < b)
    (hbad : st ≠ .healthy ∨ complete = false) : healthy c a b seen = false := by
  unfold healthy observed
  rw [healthScan_none_of_bad hbad seen e he hev hx hf]
  rfl

/-- Every interval the scan keeps comes from a healthy and complete report in the list, and ends no
later than that report was received. -/
theorem healthScan_some_mem {c : Ident} {a b : Instant} :
    ∀ (l : List Entry) (good : List (Instant × Instant)), healthScan c a b l = some good →
      ∀ p ∈ good, ∃ e ∈ l, ∃ x, e.ev = .channelHealth c (some p.1) (some x) .healthy true ∧
        p.2 ≤ e.recv := by
  intro l
  induction l with
  | nil =>
    intro good h p hp
    simp only [healthScan, Option.some.injEq] at h
    subst h; simp at hp
  | cons e rest ih =>
    intro good h p hp
    have lift : ∀ g, healthScan c a b rest = some g → p ∈ g →
        ∃ e' ∈ e :: rest, ∃ x, e'.ev = .channelHealth c (some p.1) (some x) .healthy true ∧
          p.2 ≤ e'.recv := by
      intro g hg hpg
      obtain ⟨e', he', hev'⟩ := ih g hg p hpg
      exact ⟨e', List.mem_cons_of_mem _ he', hev'⟩
    simp only [healthScan] at h
    split at h
    · rename_i ch f x st complete hev
      split at h
      · exact lift good h hp
      · rename_i hch
        split at h
        · exact lift good h hp
        · split at h
          · simp at h
          · rename_i hst
            cases hr : healthScan c a b rest with
            | none => rw [hr] at h; simp at h
            | some g =>
              rw [hr] at h
              simp only [Option.map_some, Option.some.injEq] at h
              subst h
              rcases List.mem_cons.mp hp with rfl | hpg
              · have hc : ch = c := by simpa using hch
                have hs : st = .healthy ∧ complete = true := by
                  cases st <;> cases complete <;> simp_all
                obtain ⟨rfl, rfl⟩ := hs
                subst hc
                exact ⟨e, List.mem_cons_self, x, hev, Int.min_le_right _ _⟩
              · exact lift g hr hpg
    · exact lift good h hp

theorem mem_insertPair {p q : Instant × Instant} {l : List (Instant × Instant)}
    (h : q ∈ insertPair p l) : q = p ∨ q ∈ l := by
  induction l with
  | nil => simpa [insertPair] using h
  | cons r rs ih =>
    unfold insertPair at h
    split at h
    · exact List.mem_cons.mp h
    · rcases List.mem_cons.mp h with rfl | h
      · exact Or.inr List.mem_cons_self
      · rcases ih h with h | h
        · exact Or.inl h
        · exact Or.inr (List.mem_cons_of_mem _ h)

theorem mem_sortPairs {q : Instant × Instant} {l : List (Instant × Instant)}
    (h : q ∈ sortPairs l) : q ∈ l := by
  induction l with
  | nil => simp [sortPairs] at h
  | cons p ps ih =>
    rcases mem_insertPair h with rfl | h
    · exact List.mem_cons_self
    · exact List.mem_cons_of_mem _ (ih h)

/-- Intervals cover up to `b` only when one of them reaches it (or the cover started there). -/
theorem coverFrom_reaches {b : Instant} :
    ∀ (l : List (Instant × Instant)) (a : Instant), b ≤ coverFrom a l →
      b ≤ a ∨ ∃ p ∈ l, b ≤ p.2 := by
  intro l
  induction l with
  | nil => intro a h; exact Or.inl h
  | cons p ps ih =>
    intro a h
    unfold coverFrom at h
    split at h
    · exact Or.inl h
    · rcases ih _ h with h | ⟨q, hq, h⟩
      · rcases Int.le_total a p.2 with hle | hle
        · rw [Int.max_eq_right hle] at h
          exact Or.inr ⟨p, List.mem_cons_self, h⟩
        · rw [Int.max_eq_left hle] at h
          exact Or.inl h
      · exact Or.inr ⟨q, List.mem_cons_of_mem _ hq, h⟩

/-- A channel verified healthy over a non-empty interval has a healthy and complete report among
the entries read that was received when the interval was over: verification never comes from silence,
and never from a promise about time that had not passed. -/
theorem healthy_report {c : Ident} {a b : Instant} {seen : List Entry}
    (h : healthy c a b seen = true) (hab : a < b) : ∃ e ∈ seen, ∃ f x,
      e.ev = .channelHealth c (some f) (some x) .healthy true ∧ b ≤ e.recv := by
  unfold healthy observed at h
  split at h
  · simp at h
  · rename_i good hg
    split at h
    · rename_i hb
      rcases coverFrom_reaches _ _ hb with hb | ⟨p, hp, hb⟩
      · exact absurd hab (Int.not_lt.mpr hb)
      · obtain ⟨e, he, x, hev, hr⟩ := healthScan_some_mem seen _ hg p (mem_sortPairs hp)
        exact ⟨e, he, p.1, x, hev, Int.le_trans hb hr⟩
    · simp at h

/-- Some channel health report in the log is healthy and complete. -/
def VerifiedReport (cfg : Cfg) : Prop :=
  ∃ e ∈ cfg.log, ∃ c f x, e.ev = .channelHealth c (some f) (some x) .healthy true

/-- `validate.rs`: every window lasts at least an hour (`span(duration, HOUR, ..)`) and needs at
least one healthy channel (`bad_health_threshold`). Only the positivity matters here. -/
def WindowsPositive (p : Plan) : Prop :=
  ∀ n ∈ p.nodes, ∀ c d req mh, n.spec = .window c d req mh → 0 < d ∧ 1 ≤ mh

/-- `validate.rs`: every quorum threshold is at least 1 (`bad_threshold`). -/
def QuorumPositive (p : Plan) : Prop :=
  ∀ n ∈ p.nodes, ∀ att thr raise, n.spec = .quorum att thr raise → 1 ≤ thr

theorem node?_mem {p : Plan} {id : Ident} {n : Node} (h : p.node? id = some n) : n ∈ p.nodes :=
  List.mem_of_find?_eq_some h

theorem windowMet_verified {cfg : Cfg} {w : Ident} (hw : WindowsPositive cfg.plan)
    (h : WindowMet cfg w) : VerifiedReport cfg := by
  obtain ⟨n, c, d, req, mh, hn, hsp, chs, a, seen, hseen, hmh⟩ := h
  obtain ⟨hd, hm⟩ := hw n (node?_mem hn) c d req mh hsp
  have hpos : 0 < (chs.filter (fun c => healthy c a (a + d) seen)).length := by omega
  obtain ⟨ch, hch⟩ := List.exists_mem_of_length_pos hpos
  have hh := (List.mem_filter.mp hch).2
  have hlt : a < a + d := by
    have : (0 : Int) < d := hd
    exact Int.lt_add_of_pos_right a this
  obtain ⟨e, he, f, x, hev, -⟩ := healthy_report hh hlt
  exact ⟨e, hseen e he, ch, f, x, hev⟩

theorem quorumMet_valid {cfg : Cfg} {k : Nat} {q : Ident} (hq : QuorumPositive cfg.plan)
    (h : QuorumMet cfg k q) : ∃ f, ValidNoContact cfg k f := by
  obtain ⟨n, att, thr, raise, hn, hsp, fs, hfs, hthr⟩ := h
  have h1 := hq n (node?_mem hn) att thr raise hsp
  have hpos : 0 < distinctKeys cfg.plan fs := by omega
  unfold distinctKeys at hpos
  obtain ⟨x, hx⟩ := List.exists_mem_of_length_pos hpos
  rw [mem_dedupNat] at hx
  obtain ⟨f, hf, -⟩ := List.mem_filterMap.mp hx
  exact ⟨f, hfs f hf⟩

end GrandFinale
