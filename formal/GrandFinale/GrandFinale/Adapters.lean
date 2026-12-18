import GrandFinale.Eval

/-!
# The effect ledger

Models `crates/gf-engine/src/adapters.rs`: `OutboxSink::execute` executes an intent only when its
effect id is not yet in the store's executed set, then marks it executed; `apply_intents` runs a
trace's intents through the sink. The outbox is kept newest first.
-/

namespace GrandFinale

/-- The store's executed effect ids (`Store::executed`) and the sink's outbox. -/
structure Ledger where
  executed : List (List Char)
  outbox : List Intent
  deriving DecidableEq, Repr

/-- `OutboxSink::execute`: `true` when executed now, `false` when the id was already executed. -/
def execute (lg : Ledger) (i : Intent) : Ledger × Bool :=
  if lg.executed.contains i.effectId then (lg, false)
  else (⟨i.effectId :: lg.executed, i :: lg.outbox⟩, true)

/-- `apply_intents`: execute every intent once per effect id; the count of new executions. -/
def applyIntents : Ledger → List Intent → Ledger × Nat
  | lg, [] => (lg, 0)
  | lg, i :: is =>
    let r := execute lg i
    let r2 := applyIntents r.1 is
    (r2.1, r2.2 + if r.2 then 1 else 0)

/-- A well-formed ledger: no effect id appears twice in the outbox, and every executed effect is
recorded in the store. -/
def Ledger.WF (lg : Ledger) : Prop :=
  (lg.outbox.map (·.effectId)).Nodup ∧ ∀ i ∈ lg.outbox, i.effectId ∈ lg.executed

theorem execute_wf {lg : Ledger} (i : Intent) (h : lg.WF) : (execute lg i).1.WF := by
  unfold execute
  split
  · exact h
  · rename_i hc
    rw [List.contains_iff_mem] at hc
    refine ⟨?_, ?_⟩
    · simp only [List.map_cons]
      refine List.nodup_cons.mpr ⟨?_, h.1⟩
      intro hm
      obtain ⟨j, hj, hjid⟩ := List.mem_map.mp hm
      exact hc (hjid ▸ h.2 j hj)
    · intro j hj
      rcases List.mem_cons.mp hj with rfl | hj
      · exact List.mem_cons_self
      · exact List.mem_cons_of_mem _ (h.2 j hj)

theorem execute_executed {lg : Ledger} (i : Intent) :
    i.effectId ∈ (execute lg i).1.executed ∧ ∀ x ∈ lg.executed, x ∈ (execute lg i).1.executed := by
  unfold execute
  split
  · rename_i hc
    exact ⟨List.contains_iff_mem.mp hc, fun x hx => hx⟩
  · exact ⟨List.mem_cons_self, fun x hx => List.mem_cons_of_mem _ hx⟩

theorem applyIntents_wf : ∀ (is : List Intent) (lg : Ledger), lg.WF → (applyIntents lg is).1.WF := by
  intro is
  induction is with
  | nil => intro lg h; exact h
  | cons i is ih => intro lg h; exact ih _ (execute_wf i h)

theorem applyIntents_executed : ∀ (is : List Intent) (lg : Ledger),
    (∀ x ∈ lg.executed, x ∈ (applyIntents lg is).1.executed) ∧
    ∀ i ∈ is, i.effectId ∈ (applyIntents lg is).1.executed := by
  intro is
  induction is with
  | nil => intro lg; exact ⟨fun x hx => hx, fun i hi => by simp at hi⟩
  | cons i is ih =>
    intro lg
    obtain ⟨h1, h2⟩ := execute_executed (lg := lg) i
    obtain ⟨g1, g2⟩ := ih (execute lg i).1
    refine ⟨fun x hx => g1 x (h2 x hx), ?_⟩
    intro j hj
    rcases List.mem_cons.mp hj with rfl | hj
    · exact g1 _ h1
    · exact g2 j hj

theorem applyIntents_done : ∀ (is : List Intent) (lg : Ledger),
    (∀ i ∈ is, i.effectId ∈ lg.executed) → applyIntents lg is = (lg, 0) := by
  intro is
  induction is with
  | nil => intro lg _; rfl
  | cons i is ih =>
    intro lg h
    have hc : lg.executed.contains i.effectId = true :=
      List.contains_iff_mem.mpr (h i List.mem_cons_self)
    have hex : execute lg i = (lg, false) := by simp only [execute, hc, ↓reduceIte]
    simp only [applyIntents, hex, ih lg (fun j hj => h j (List.mem_cons_of_mem _ hj))]
    rfl

/-- Applying the same intents a second time executes nothing and changes nothing. -/
theorem applyIntents_idempotent (is : List Intent) (lg : Ledger) :
    applyIntents (applyIntents lg is).1 is = ((applyIntents lg is).1, 0) :=
  applyIntents_done is _ (applyIntents_executed is lg).2

/-- The lowercase hex digits. -/
def hexAlphabet : List Char :=
  ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f']

theorem hexChar_mem (d : Nat) (h : d < 16) : hexChar d ∈ hexAlphabet := by
  have : d = 0 ∨ d = 1 ∨ d = 2 ∨ d = 3 ∨ d = 4 ∨ d = 5 ∨ d = 6 ∨ d = 7 ∨ d = 8 ∨ d = 9 ∨
      d = 10 ∨ d = 11 ∨ d = 12 ∨ d = 13 ∨ d = 14 ∨ d = 15 := by omega
  rcases this with h | h | h | h | h | h | h | h | h | h | h | h | h | h | h | h <;>
    (subst h; decide)

theorem hexDigits_length : ∀ (k n : Nat), (hexDigits k n).length = k := by
  intro k
  induction k with
  | zero => intro n; rfl
  | succ k ih => intro n; simp [hexDigits, ih]

theorem hexDigits_mem : ∀ (k n : Nat), ∀ c ∈ hexDigits k n, c ∈ hexAlphabet := by
  intro k
  induction k with
  | zero => intro n c hc; simp [hexDigits] at hc
  | succ k ih =>
    intro n c hc
    simp only [hexDigits, List.mem_append, List.mem_singleton] at hc
    rcases hc with hc | rfl
    · exact ih _ c hc
    · exact hexChar_mem _ (Nat.mod_lt _ (by decide))

/-- `effect_id` has the format `fx-` followed by exactly 16 lowercase hex digits. -/
theorem effectId_format (h : Nat) : ∃ hex, effectId h = ['f', 'x', '-'] ++ hex ∧
    hex.length = 16 ∧ ∀ c ∈ hex, c ∈ hexAlphabet :=
  ⟨hexDigits 16 h, rfl, hexDigits_length 16 h, hexDigits_mem 16 h⟩

end GrandFinale
