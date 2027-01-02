import GrandFinale.Sos

/-!
# The routes of a plan, judged before it runs

Models the static safety invariants S1, S1a and S1b: `crates/gf-model/src/passes.rs` (the flags every
route collects, `Routes::outcomes`), AlgoGlyph's kernel `path_labels`, and the loop of
`crates/gf-model/src/validate.rs` that asks `path_refusal` about each of them.

The validator does not walk the routes one by one. It takes the steps in a topological order and
hands the flags of each step on to the steps it leads to. Proved here: whatever the plan, this finds
the flags of every route and of no other, so a plan it accepts has no route to an effect that
`Sos.allowed` refuses, and one it refuses has such a route. The kernel also counts the routes; the
count decides nothing and is left out.
-/

namespace GrandFinale.Static

open Sos (Step Left)

/-- The bits `ELAPSED`, `MET`, `UNKNOWN`, `SOS` and `DURESS`. -/
structure Flags where
  elapsed : Bool
  met : Bool
  unknown : Bool
  sos : Bool
  duress : Bool
  deriving DecidableEq, Repr

/-- `a | b`. -/
def Flags.or (a b : Flags) : Flags :=
  ⟨a.elapsed || b.elapsed, a.met || b.met, a.unknown || b.unknown, a.sos || b.sos,
    a.duress || b.duress⟩

/-- `label`: the flag of one edge, by the kind of the step it leaves and its outcome. -/
def label (s : Step) : Flags :=
  ⟨s == (.window, .elapsed), s == (.quorum, .met), s.2 == .unknown, s == (.window, .sos),
    s == (.window, .duress)⟩

/-- The flags of a path: those of its edges together. -/
def flagsOf (path : List Step) : Flags :=
  ⟨path.any (label · |>.elapsed), path.any (label · |>.met),
    path.any (label · |>.unknown), path.any (label · |>.sos),
    path.any (label · |>.duress)⟩

theorem flagsOf_snoc (path : List Step) (s : Step) :
    flagsOf (path ++ [s]) = (flagsOf path).or (label s) := by
  simp [flagsOf, Flags.or]

/-- `path_refusal(effect, flags).is_none()`. -/
def allows (e : Sos.Effect) (f : Flags) : Bool :=
  match e with
  | .sosNotice => f.sos && !f.duress && !f.unknown
  | .lostContactNotice => f.elapsed && !f.sos && !f.duress && !f.unknown
  | .duressNotice => f.duress && !f.sos && !f.unknown
  | .handover => !f.sos && (f.duress || f.elapsed) && f.met && !f.unknown
  | .other => !f.sos && !f.duress && f.elapsed && f.met && !f.unknown

theorem contains_eq_any (path : List Step) (s : Step) : path.contains s = path.any (· == s) := by
  induction path with
  | nil => rfl
  | cons a rest ih =>
    rw [List.contains_cons, List.any_cons, ih]
    congr 1
    exact Bool.eq_iff_iff.mpr ⟨fun h => by simpa using (eq_of_beq h).symm,
      fun h => by simpa using (eq_of_beq h).symm⟩

/-- The validator before a run and the evaluator during it judge a path alike. -/
theorem allows_eq_allowed (e : Sos.Effect) (path : List Step) :
    allows e (flagsOf path) = Sos.allowed e path := by
  cases e <;> simp only [allows, Sos.allowed, flagsOf, label, contains_eq_any]

/-- An edge between two steps, by their numbers, with the step it leaves and its outcome. -/
structure Edge where
  src : Nat
  dst : Nat
  left : Step
  deriving DecidableEq, Repr

/-- The routes from `start`: where one leads and what it took. -/
inductive Route (edges : List Edge) (start : Nat) : Nat → List Step → Prop
  | here : Route edges start start []
  | on {path : List Step} (e : Edge) (he : e ∈ edges) (h : Route edges start e.src path) :
      Route edges start e.dst (path ++ [e.left])

/-- The flags found so far: a step and what one route to it collected. -/
abbrev Found := List (Nat × Flags)

/-- One step hands its flags on along every edge that leaves it. -/
def relax (edges : List Edge) (found : Found) (v : Nat) : Found :=
  found ++ (found.filter (·.1 == v)).flatMap fun p =>
    (edges.filter (·.src == v)).map fun e => (e.dst, p.2.or (label e.left))

/-- `path_labels`: the steps in order, from a start that has passed nothing. -/
def collect (edges : List Edge) (start : Nat) (order : List Nat) : Found :=
  order.foldl (relax edges) [(start, flagsOf [])]

theorem mem_relax {edges : List Edge} {found : Found} {v : Nat} {p : Nat × Flags} :
    p ∈ relax edges found v ↔ p ∈ found ∨
      ∃ f, (v, f) ∈ found ∧ ∃ e ∈ edges, e.src = v ∧ p = (e.dst, f.or (label e.left)) := by
  simp only [relax, List.mem_append, List.mem_flatMap, List.mem_map, List.mem_filter, beq_iff_eq]
  constructor
  · rintro (h | ⟨⟨u, f⟩, ⟨hf, rfl⟩, e, ⟨he, hs⟩, rfl⟩)
    · exact .inl h
    · exact .inr ⟨f, hf, e, he, hs, rfl⟩
  · rintro (h | ⟨f, hf, e, he, hs, rfl⟩)
    · exact .inl h
    · exact .inr ⟨(v, f), ⟨hf, rfl⟩, e, ⟨he, hs⟩, rfl⟩

/-- What is found stays found. -/
theorem mem_foldl_of_mem (edges : List Edge) (order : List Nat) :
    ∀ (found : Found) (p : Nat × Flags), p ∈ found → p ∈ order.foldl (relax edges) found := by
  induction order with
  | nil => exact fun _ _ h => h
  | cons v rest ih => exact fun found p h => ih _ p (mem_relax.mpr (.inl h))

/-- Nothing new is found for a step that none of the steps to come leads to. -/
theorem mem_of_mem_foldl {edges : List Edge} {w : Nat} {f : Flags} (order : List Nat) :
    ∀ (found : Found), (∀ e ∈ edges, e.dst = w → e.src ∉ order) →
      (w, f) ∈ order.foldl (relax edges) found → (w, f) ∈ found := by
  induction order with
  | nil => exact fun _ _ h => h
  | cons v rest ih =>
    intro found hno h
    have later := ih _ (fun e he hd hm => hno e he hd (List.mem_cons_of_mem _ hm)) h
    rcases mem_relax.mp later with h | ⟨g, _, e, he, hs, hp⟩
    · exact h
    · have hd : e.dst = w := (congrArg Prod.fst hp).symm
      exact absurd (hs ▸ List.mem_cons_self) (hno e he hd)

/-- A topological order of the steps: no step is led to by itself or by a later one, and every edge
leaves a step of the order. `validate` refuses a plan without one (`cycle`). -/
structure Topological (edges : List Edge) (order : List Nat) : Prop where
  covers : ∀ e ∈ edges, e.src ∈ order
  forward : ∀ pre v post, order = pre ++ v :: post → ∀ e ∈ edges, e.dst = v → e.src ∉ v :: post

/-- Every route's flags are found. -/
theorem route_found {edges : List Edge} {start : Nat} {order : List Nat}
    (ht : Topological edges order) {v : Nat} {path : List Step} (h : Route edges start v path) :
    (v, flagsOf path) ∈ collect edges start order := by
  induction h with
  | here => exact mem_foldl_of_mem _ _ _ _ (List.mem_singleton.mpr rfl)
  | @on path e he _ ih =>
    obtain ⟨pre, post, hsplit⟩ := List.append_of_mem (ht.covers e he)
    unfold collect at ih ⊢
    rw [hsplit, List.foldl_append] at ih ⊢
    have before := mem_of_mem_foldl _ _ (ht.forward pre e.src post hsplit) ih
    rw [List.foldl_cons]
    apply mem_foldl_of_mem
    rw [flagsOf_snoc]
    exact mem_relax.mpr (.inr ⟨_, before, e, he, rfl, rfl⟩)

/-- Whatever is found belongs to a route, in any order. -/
theorem found_route {edges : List Edge} {start : Nat} (order : List Nat) :
    ∀ (found : Found), (∀ p ∈ found, ∃ path, Route edges start p.1 path ∧ p.2 = flagsOf path) →
      ∀ p ∈ order.foldl (relax edges) found,
        ∃ path, Route edges start p.1 path ∧ p.2 = flagsOf path := by
  induction order with
  | nil => exact fun _ h => h
  | cons v rest ih =>
    intro found h
    apply ih
    intro p hp
    rcases mem_relax.mp hp with hp | ⟨f, hf, e, he, hs, rfl⟩
    · exact h p hp
    · obtain ⟨path, hr, hpath⟩ := h _ hf
      subst hs
      simp only at hr hpath
      exact ⟨path ++ [e.left], .on e he hr, by rw [flagsOf_snoc, hpath]⟩

/-- The validator's verdict on one action: every combination of flags found for it is allowed. -/
def accepts (edges : List Edge) (start : Nat) (order : List Nat) (action : Nat) (e : Sos.Effect) :
    Bool :=
  (collect edges start order).all fun p => p.1 != action || allows e p.2

/-- The verdict is exact: accepted when, and only when, the evaluator would allow the effect after
every route there is. -/
theorem accepts_iff {edges : List Edge} {start : Nat} {order : List Nat}
    (ht : Topological edges order) (action : Nat) (e : Sos.Effect) :
    accepts edges start order action e = true ↔
      ∀ path, Route edges start action path → Sos.allowed e path = true := by
  simp only [accepts, List.all_eq_true, Bool.or_eq_true, bne_iff_ne, ne_eq]
  constructor
  · intro h path hr
    rcases h _ (route_found ht hr) with h | h
    · exact absurd rfl h
    · rwa [← allows_eq_allowed]
  · intro h p hp
    obtain ⟨path, hr, hf⟩ := found_route order _
      (by intro q hq; rw [List.mem_singleton.mp hq]; exact ⟨[], .here, rfl⟩) p hp
    by_cases hd : p.1 = action
    · right
      rw [hf, allows_eq_allowed]
      exact h path (hd ▸ hr)
    · exact .inl hd

end GrandFinale.Static

namespace GrandFinale

/-- INV-018. A plan the validator accepts has no unsafe route: whichever route a cycle takes to an
action that is no notice, it leaves a quorum on `met`, nothing on `unknown`, no window on `sos`, and a
window on `elapsed`. Only to a simulated release or message may it leave the window on `duress`
instead. -/
theorem inv018_accepted_plan_has_no_unsafe_route {edges : List Static.Edge} {start action : Nat}
    {order : List Nat} (ht : Static.Topological edges order)
    {e : Sos.Effect} (he : e = .handover ∨ e = .other)
    (h : Static.accepts edges start order action e = true) (path : List Sos.Step)
    (hr : Static.Route edges start action path) :
    ((Kind.window, Sos.Left.elapsed) ∈ path ∨
      e = .handover ∧ (Kind.window, Sos.Left.duress) ∈ path) ∧
      (Kind.quorum, Sos.Left.met) ∈ path ∧
      (Kind.window, Sos.Left.sos) ∉ path ∧ ∀ s ∈ path, s.2 ≠ .unknown := by
  have ha := (Static.accepts_iff ht action e).mp h path hr
  have none : ¬ path.any (·.2 == .unknown) = true → ∀ s ∈ path, s.2 ≠ .unknown := fun hn s hs hu =>
    hn (List.any_eq_true.mpr ⟨s, hs, beq_iff_eq.mpr hu⟩)
  rcases he with rfl | rfl <;>
    simp only [Sos.allowed, Bool.and_eq_true, Bool.or_eq_true, Bool.not_eq_true',
      ← Bool.not_eq_true, List.contains_iff_mem] at ha
  · exact ⟨ha.1.1.2.elim (fun hd => .inr ⟨rfl, hd⟩) .inl, ha.1.2, ha.1.1.1, none ha.2⟩
  · exact ⟨.inl ha.1.1.2, ha.1.2, ha.1.1.1.1, none ha.2⟩

/-- INV-018 is not vacuous: schedule, window, attestation, quorum, action is accepted; the same plan
with an edge from the unmet quorum to the action, or from the unknown window, is refused. With an edge
from the window's duress reply to the friends it is accepted for a release and for no other effect. -/
example :
    let plan : List Static.Edge := [⟨0, 1, (.schedule, .another)⟩, ⟨1, 2, (.window, .elapsed)⟩,
      ⟨2, 3, (.attestation, .another)⟩, ⟨3, 4, (.quorum, .met)⟩]
    let judged := fun e more => Static.accepts (plan ++ more) 0 [0, 1, 2, 3, 4] 4 e
    judged .other [] = true ∧ judged .other [⟨3, 4, (.quorum, .another)⟩] = false ∧
      judged .other [⟨1, 3, (.window, .unknown)⟩] = false ∧
      judged .handover [⟨1, 2, (.window, .duress)⟩] = true ∧
      judged .other [⟨1, 2, (.window, .duress)⟩] = false := by decide

/-- The flags each effect may follow, as `path_refusal` reads the bits: the Rust test
`every_combination_of_outcomes_is_judged_as_the_proof_says` holds the same lists. -/
example :
    let of := fun e => (List.range 32).filter fun n =>
      Static.allows e ⟨n.testBit 0, n.testBit 1, n.testBit 2, n.testBit 3, n.testBit 4⟩
    of .other = [3] ∧ of .handover = [3, 18, 19] ∧ of .duressNotice = [16, 17, 18, 19] ∧ of .lostContactNotice = [1, 3] ∧ of .sosNotice = [8, 9, 10, 11] := by decide

end GrandFinale
