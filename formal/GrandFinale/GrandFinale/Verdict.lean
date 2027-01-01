/-!
# The verdict of a verification report (ADR 0023)

A model of `judge` in `crates/gf-verify/src/judge.rs`: from the expected matrix and the runs a
report holds, a verdict of `failed`, `incomplete` or `passed`. The theorems say what a green
verdict rests on.

**What is modelled.** An expectation is an id and whether it is mandatory. A run is the id of
its expectation, its state, its test outcomes and its proof states. Producers, paths, times,
digests and every text are left out: the verdict reads none of them. The ids are natural numbers
here and strings in Rust; only their equality is used.

**What is assumed.** That the Rust `judge` computes this function. The correspondence is not
proved. It is held by the unit and property tests of `judge.rs`, which check each clause below
on generated reports, and by review. The proofs are about this model, never about a run of CI.

The theorems, and the Rust tests of `judge.rs` that exercise the same clause:
- `failure_is_never_passed`, `failure_outranks_missing`: a failed or errored test, a refused
  proof or a broken run gives `failed` (`a_failure_outranks_missing_evidence_and_both_are_listed`,
  `a_broken_producer_is_a_failure`, `proofs_refused_fail_and_open_ones_are_listed`, and the
  property test `the_verdict_is_monotone_and_order_free`);
- `missing_is_never_passed`: a mandatory expectation with no run, or only missing runs, is never
  `passed` (`missing_partial_or_unrun_evidence_is_incomplete_never_passed`);
- `passed_has_every_mandatory_run`: `passed` implies that every mandatory expectation has a run
  that is neither missing nor partial, and that no expected run fails or lists a test that never
  ran (`everything_complete_and_passing_is_passed_and_flaky_is_listed`);
- `empty_matrix_is_never_passed`: a report that expects nothing never passes;
- `covered_never_exceeds_total`: summing the integer counts of disjoint files keeps the covered
  lines at or under the total. `coverage.rs` sums counts and never averages percentages.

Optional expectations and unexpected runs are modelled as the Rust treats them: an optional
expectation's failure still fails the report, its absence never decides
(`optional_and_unexpected_runs_never_decide`), and a run no expectation names is not read.
-/

namespace GrandFinale.Verdict

inductive Outcome where
  | passed | flaky | failed | errored | skipped | notRun
  deriving DecidableEq, Repr

inductive RunState where
  | complete | «partial» | broken | missing
  deriving DecidableEq, Repr

inductive ProofState where
  | accepted | «open» | refused
  deriving DecidableEq, Repr

inductive Completeness where
  | passed | incomplete | failed
  deriving DecidableEq, Repr

structure Expect where
  id : Nat
  mandatory : Bool

structure Run where
  id : Nat
  state : RunState
  tests : List Outcome
  proofs : List ProofState

/-- A test outcome that fails the report. -/
def Outcome.fails : Outcome → Bool
  | .failed | .errored => true
  | _ => false

/-- A run that fails the report: it broke before testing, or holds a failure or a refused proof. -/
def Run.fails (r : Run) : Bool :=
  r.state == .broken || r.tests.any Outcome.fails || r.proofs.any (· == .refused)

/-- The runs of one expectation. -/
def runsOf (rs : List Run) (e : Expect) : List Run := rs.filter (·.id == e.id)

/-- A mandatory expectation whose evidence is missing: no run, only missing runs, or a partial run. -/
def Expect.lacking (rs : List Run) (e : Expect) : Bool :=
  e.mandatory &&
    ((runsOf rs e).all (·.state == .missing) || (runsOf rs e).any (·.state == .«partial»))

/-- An expected run lists a test that never ran. -/
def Expect.notRun (rs : List Run) (e : Expect) : Bool :=
  (runsOf rs e).any (fun r => r.tests.any (· == .notRun))

/-- The verdict: a known failure first, then missing evidence, then a pass. -/
def judge (es : List Expect) (rs : List Run) : Completeness :=
  if es.any (fun e => (runsOf rs e).any Run.fails) then .failed
  else if es.any (Expect.lacking rs) || es.any (Expect.notRun rs) || es.isEmpty then .incomplete
  else .passed

theorem mem_runsOf {rs : List Run} {e : Expect} {r : Run} (hr : r ∈ rs) (hid : r.id = e.id) :
    r ∈ runsOf rs e := by
  simp [runsOf, List.mem_filter, hr, hid]

/-- A run of an expected id that fails makes the whole report `failed`. -/
theorem failure_outranks_missing {es : List Expect} {rs : List Run} {e : Expect} {r : Run}
    (he : e ∈ es) (hr : r ∈ rs) (hid : r.id = e.id) (hf : r.fails = true) :
    judge es rs = .failed := by
  have hany : es.any (fun e => (runsOf rs e).any Run.fails) = true :=
    List.any_eq_true.mpr ⟨e, he, List.any_eq_true.mpr ⟨r, mem_runsOf hr hid, hf⟩⟩
  simp [judge, hany]

/-- A failed or errored test of an expected run is never `passed`. -/
theorem failure_is_never_passed {es : List Expect} {rs : List Run} {e : Expect} {r : Run}
    {o : Outcome} (he : e ∈ es) (hr : r ∈ rs) (hid : r.id = e.id) (ho : o ∈ r.tests)
    (hfail : o.fails = true) : judge es rs ≠ .passed := by
  have hf : r.fails = true := by
    simp only [Run.fails, Bool.or_eq_true]
    exact Or.inl (Or.inr (List.any_eq_true.mpr ⟨o, ho, hfail⟩))
  rw [failure_outranks_missing he hr hid hf]
  decide

/-- A mandatory expectation with no run, or with only missing runs, is never `passed`. -/
theorem missing_is_never_passed {es : List Expect} {rs : List Run} {e : Expect}
    (he : e ∈ es) (hm : e.mandatory = true)
    (hmissing : ∀ r ∈ rs, r.id = e.id → r.state = .missing) : judge es rs ≠ .passed := by
  have hall : (runsOf rs e).all (·.state == .missing) = true := by
    apply List.all_eq_true.mpr
    intro r hr
    simp only [runsOf, List.mem_filter, beq_iff_eq] at hr
    simp [hmissing r hr.1 hr.2]
  have hlack : es.any (Expect.lacking rs) = true :=
    List.any_eq_true.mpr ⟨e, he, by simp [Expect.lacking, hm, hall]⟩
  unfold judge
  split
  · decide
  · simp [hlack]

/-- A report that expects nothing never passes. -/
theorem empty_matrix_is_never_passed (rs : List Run) : judge [] rs ≠ .passed := by
  simp [judge]

/-- `passed` means: no failure, and every mandatory expectation has a run that is neither
missing nor partial, and no expected run lists a test that never ran. -/
theorem passed_has_every_mandatory_run {es : List Expect} {rs : List Run}
    (h : judge es rs = .passed) :
    es ≠ [] ∧ ∀ e ∈ es,
      (e.mandatory = true →
        (∃ r ∈ rs, r.id = e.id ∧ r.state ≠ .missing) ∧
        (∀ r ∈ rs, r.id = e.id → r.state ≠ .«partial»)) ∧
      (∀ r ∈ rs, r.id = e.id → r.fails = false ∧ .notRun ∉ r.tests) := by
  unfold judge at h
  split at h
  · cases h
  · rename_i hnofail
    split at h
    · cases h
    · rename_i hrest
      simp only [Bool.or_eq_true, not_or] at hrest
      obtain ⟨⟨hnolack, hnonotrun⟩, hne⟩ := hrest
      refine ⟨by simpa [List.isEmpty_iff] using hne, ?_⟩
      intro e he
      have hl : Expect.lacking rs e = false := by
        cases hc : Expect.lacking rs e
        · rfl
        · exact absurd (List.any_eq_true.mpr ⟨e, he, hc⟩) hnolack
      have hn : Expect.notRun rs e = false := by
        cases hc : Expect.notRun rs e
        · rfl
        · exact absurd (List.any_eq_true.mpr ⟨e, he, hc⟩) hnonotrun
      have hf : (runsOf rs e).any Run.fails = false := by
        cases hc : (runsOf rs e).any Run.fails
        · rfl
        · exact absurd (List.any_eq_true.mpr ⟨e, he, hc⟩) hnofail
      refine ⟨?_, ?_⟩
      · intro hm
        simp only [Expect.lacking, hm, Bool.true_and, Bool.or_eq_false_iff] at hl
        obtain ⟨hall, hpart⟩ := hl
        refine ⟨?_, ?_⟩
        · have := List.all_eq_false.mp hall
          obtain ⟨r, hr, hs⟩ := this
          simp only [runsOf, List.mem_filter, beq_iff_eq] at hr
          exact ⟨r, hr.1, hr.2, by simpa using hs⟩
        · intro r hr hid hs
          have : (runsOf rs e).any (·.state == .«partial») = true :=
            List.any_eq_true.mpr ⟨r, mem_runsOf hr hid, by simp [hs]⟩
          rw [hpart] at this
          cases this
      · intro r hr hid
        have hmem := mem_runsOf hr hid
        refine ⟨?_, ?_⟩
        · cases hrf : r.fails
          · rfl
          · have : (runsOf rs e).any Run.fails = true := List.any_eq_true.mpr ⟨r, hmem, hrf⟩
            rw [hf] at this
            cases this
        · intro hin
          have : Expect.notRun rs e = true :=
            List.any_eq_true.mpr ⟨r, hmem, List.any_eq_true.mpr ⟨.notRun, hin, by decide⟩⟩
          rw [hn] at this
          cases this

/-- The covered and total lines of a list of disjoint files, summed as integers. -/
def sumCounts : List (Nat × Nat) → Nat × Nat
  | [] => (0, 0)
  | (c, t) :: rest => ((sumCounts rest).1 + c, (sumCounts rest).2 + t)

/-- When no file covers more lines than it has, neither does their sum. -/
theorem covered_never_exceeds_total :
    ∀ fs : List (Nat × Nat), (∀ f ∈ fs, f.1 ≤ f.2) → (sumCounts fs).1 ≤ (sumCounts fs).2
  | [], _ => Nat.le_refl 0
  | (c, t) :: rest, h => by
    have hhead : c ≤ t := h (c, t) (List.mem_cons_self ..)
    have htail := covered_never_exceeds_total rest (fun f hf => h f (List.mem_cons_of_mem _ hf))
    simp only [sumCounts]
    omega

end GrandFinale.Verdict
