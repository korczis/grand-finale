import GrandFinale.Model

/-!
# Evidence ingestion

Models the ingest loop of `crates/gf-engine/src/eval.rs`, fn `evaluate_with` ("Ingest: positions,
monotonic receive times, duplicates, future entries"): an entry without a valid receive time is
refused; the first entry received after `now` stops ingestion (it does not exist yet); every
entry up to there counts towards positions (`raw_times`), except one received earlier than the last
accepted entry, which has no known receive time (I0494); a misnumbered entry (`seq` differs from
its index) is refused as `bad_position`; a receive time earlier than the previous accepted one is
refused as `non_monotonic`; evidence identical to an earlier entry is a duplicate and dropped, unless
`Evidence.mayRepeat` keeps it: a stand-down, a health report, and what a person signs for one cycle,
because the earlier copy may have come before its cycle opened. That such a copy still counts once is
a matter of the step that reads it (`ChallengeInfo.hasHeard`, and the `_copy` theorems of `Checks`).
-/

namespace GrandFinale

/-- The ingest state: the accepted log, the known receive times up to `now` (`raw_times`: none
earlier than the last accepted one, I0494), the last accepted receive time (`last`, `none` for
`i64::MIN`), the next index, and whether a future entry stopped the loop. -/
structure IngestSt where
  log : List Entry
  raw : List Instant
  last : Option Instant
  idx : Nat
  stopped : Bool
  deriving DecidableEq, Repr

/-- The empty ingest state. -/
def IngestSt.init : IngestSt := ⟨[], [], none, 0, false⟩

/-- Is the receive time earlier than the last accepted one? -/
def before (last : Option Instant) (t : Instant) : Bool :=
  match last with
  | some l => decide (t < l)
  | none => false

/-- One iteration of the ingest loop of `eval.rs`, fn `evaluate_with`. -/
def ingestStep (now : Instant) (st : IngestSt) (e : RawEntry) : IngestSt :=
  if st.stopped then st else
  match e.recv with
  | none => { st with idx := st.idx + 1 }
  | some t =>
    if t > now then { st with stopped := true } else
    -- An entry earlier than the last accepted one has no known receive time (I0494).
    let st1 := { st with raw := if before st.last t then st.raw else st.raw ++ [t] }
    if e.seq != st.idx then { st1 with idx := st.idx + 1 }
    else if before st.last t then { st1 with idx := st.idx + 1 }
    else if st.log.any (fun x => x.ev == e.ev) && !e.ev.mayRepeat then
      { st1 with last := some t, idx := st.idx + 1 }
    else
      { st1 with last := some t, idx := st.idx + 1, log := st.log ++ [⟨e.seq, t, e.ev⟩] }

/-- Ingest a raw log at virtual time `now`. -/
def ingest (now : Instant) (raw : List RawEntry) : IngestSt :=
  raw.foldl (ingestStep now) IngestSt.init

/-- Well-formed ingest state (INV-014): every accepted entry was received at or before `now` and
at or before the last accepted time; accepted entries are in non-decreasing receive time, with
strictly increasing positions and pairwise distinct evidence, except where `Evidence.mayRepeat` keeps
a repeat; every position is below the next index; and the last accepted time is not in the future. -/
def IngestSt.WF (now : Instant) (st : IngestSt) : Prop :=
  (∀ e ∈ st.log, e.recv ≤ now) ∧
  (∀ e ∈ st.log, ∃ l, st.last = some l ∧ e.recv ≤ l) ∧
  st.log.Pairwise (fun a b => a.recv ≤ b.recv ∧ a.seq < b.seq ∧ (a.ev = b.ev → b.ev.mayRepeat = true)) ∧
  (∀ e ∈ st.log, e.seq < st.idx) ∧
  (∀ l, st.last = some l → l ≤ now)

end GrandFinale

namespace GrandFinale

theorem IngestSt.wf_init (now : Instant) : IngestSt.init.WF now := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩ <;> simp [IngestSt.init]

/-- An entry received earlier than the last accepted one leaves the receive times as they were,
whatever it claims, so it never counts towards a position (I0494; the engine's test
`an_entry_refused_out_of_order_never_changes_what_a_round_announced`). -/
theorem ingestStep_raw_of_before {now : Instant} {st : IngestSt} {e : RawEntry} {t : Instant}
    (hr : e.recv = some t) (hb : before st.last t = true) :
    (ingestStep now st e).raw = st.raw := by
  unfold ingestStep
  split
  · rfl
  · simp only [hr]
    -- `split` has already settled every `before st.last t` by `hb`.
    split
    · rfl
    · simp

theorem not_before {last : Option Instant} {t : Instant} (h : ¬ before last t = true) :
    ∀ l, last = some l → l ≤ t := by
  intro l hl
  subst hl
  simp only [before, decide_eq_true_eq] at h
  exact Int.not_lt.mp h

/-- One ingest step preserves well-formedness. -/
theorem ingestStep_wf (now : Instant) (st : IngestSt) (e : RawEntry) (h : st.WF now) :
    (ingestStep now st e).WF now := by
  obtain ⟨hA, hB, hC, hD, hE⟩ := h
  unfold ingestStep
  split
  · exact ⟨hA, hB, hC, hD, hE⟩
  · split
    · exact ⟨hA, hB, hC, fun x hx => Nat.lt_succ_of_lt (hD x hx), hE⟩
    · rename_i t _
      split
      · exact ⟨hA, hB, hC, hD, hE⟩
      · rename_i hnow
        have htn : t ≤ now := Int.not_lt.mp hnow
        simp only
        split
        · exact ⟨hA, hB, hC, fun x hx => Nat.lt_succ_of_lt (hD x hx), hE⟩
        · rename_i hseq
          have hseq' : e.seq = st.idx := by simpa using hseq
          split
          · exact ⟨hA, hB, hC, fun x hx => Nat.lt_succ_of_lt (hD x hx), hE⟩
          · rename_i hbef
            have hlt := not_before hbef
            have hB' : ∀ x ∈ st.log, x.recv ≤ t := by
              intro x hx
              obtain ⟨l, hl, hxl⟩ := hB x hx
              exact Int.le_trans hxl (hlt l hl)
            split
            · refine ⟨hA, ?_, hC, fun x hx => Nat.lt_succ_of_lt (hD x hx), ?_⟩
              · intro x hx; exact ⟨t, rfl, hB' x hx⟩
              · intro l hl; simp only [Option.some.injEq] at hl; subst hl; exact htn
            · rename_i hdup
              refine ⟨?_, ?_, ?_, ?_, ?_⟩
              · intro x hx
                rcases List.mem_append.mp hx with hx | hx
                · exact hA x hx
                · simp only [List.mem_singleton] at hx; subst hx; exact htn
              · intro x hx
                rcases List.mem_append.mp hx with hx | hx
                · exact ⟨t, rfl, hB' x hx⟩
                · simp only [List.mem_singleton] at hx; subst hx; exact ⟨t, rfl, Int.le_refl _⟩
              · rw [List.pairwise_append]
                refine ⟨hC, List.pairwise_singleton _ _, ?_⟩
                intro a ha b hb
                simp only [List.mem_singleton] at hb
                subst hb
                refine ⟨hB' a ha, ?_, ?_⟩
                · rw [hseq']; exact hD a ha
                · intro heq
                  cases hc : e.ev.mayRepeat with
                  | true => rfl
                  | false =>
                    exfalso
                    apply hdup
                    have hany : st.log.any (fun x => x.ev == e.ev) = true := by
                      rw [List.any_eq_true]
                      exact ⟨a, ha, by simpa using heq⟩
                    simp [hany, hc]
              · intro x hx
                rcases List.mem_append.mp hx with hx | hx
                · exact Nat.lt_succ_of_lt (hD x hx)
                · simp only [List.mem_singleton] at hx; subst hx; rw [hseq']; exact Nat.lt_succ_self _
              · intro l hl; simp only [Option.some.injEq] at hl; subst hl; exact htn

/-- Evidence that may repeat and is received in order is always kept, whatever was received before. -/
theorem ingestStep_keeps_repeat (now : Instant) (st : IngestSt) (e : RawEntry) (t : Instant)
    (hstop : st.stopped = false) (hrecv : e.recv = some t) (hnow : t ≤ now)
    (hseq : e.seq = st.idx) (hlast : before st.last t = false) (hc : e.ev.mayRepeat = true) :
    (⟨e.seq, t, e.ev⟩ : Entry) ∈ (ingestStep now st e).log := by
  have hn : ¬ t > now := Int.not_lt.mpr hnow
  simp [ingestStep, hstop, hrecv, hn, hseq, hlast, hc]

theorem foldl_ingest_wf (now : Instant) :
    ∀ (raw : List RawEntry) (st : IngestSt), st.WF now → (raw.foldl (ingestStep now) st).WF now := by
  intro raw
  induction raw with
  | nil => intro st h; exact h
  | cons e rest ih => intro st h; exact ih _ (ingestStep_wf now st e h)

/-- The ingested log is well-formed. -/
theorem ingest_wf (now : Instant) (raw : List RawEntry) : (ingest now raw).WF now :=
  foldl_ingest_wf now raw _ (IngestSt.wf_init now)

end GrandFinale
