import GrandFinale.Sos

/-!
# The routes of a plan, judged before it runs

Models the static safety invariants S1, S1a and S1b: `crates/gf-model/src/passes.rs` (the flags every
route collects, `Routes::outcomes`), AlgoGlyph's kernel `path_labels`, and the loop of
`crates/gf-model/src/validate.rs` that asks `path_refusal` about each of them.

The validator does not walk the routes one by one. It takes the steps in a topological order and
hands the flags of each step on to the steps it leads to. Flags are joined without an order, so a
quorum met before a duress reply would look like one met after it. The validator therefore walks
twice: the first walk finds the quorums that every route reaches through a duress reply, and only
their `met` counts behind one in the second (`labelled`).

Proved here: whatever the plan, a walk finds the flags of every route and of no other, so a plan it
accepts has no route to an effect that `Sos.allowed` refuses. For every effect but a release or a
message the converse holds too: a plan it refuses has such a route. For those two it may also refuse
a quorum that a duress reply shares with silence, after which no effect is allowed anyway
(`mixed_duress_path`). The kernel also counts the routes; the count decides nothing and is left out.
-/

namespace GrandFinale.Static

open Sos (Step Left)

/-- The bits `ELAPSED`, `MET`, `UNKNOWN`, `SOS`, `DURESS` and `MET_AFTER_DURESS`. -/
structure Flags where
  elapsed : Bool
  met : Bool
  unknown : Bool
  sos : Bool
  duress : Bool
  after : Bool
  deriving DecidableEq, Repr

/-- `a | b`. -/
def Flags.or (a b : Flags) : Flags :=
  ⟨a.elapsed || b.elapsed, a.met || b.met, a.unknown || b.unknown, a.sos || b.sos,
    a.duress || b.duress, a.after || b.after⟩

/-- `label`: the flag of one edge, by the kind of the step it leaves and its outcome. -/
def label (s : Step) : Flags :=
  ⟨s == (.window, .elapsed), s == (.quorum, .met), s.2 == .unknown, s == (.window, .sos),
    s == (.window, .duress), false⟩

/-- `path_refusal(effect, flags).is_none()`. -/
def allows (e : Sos.Effect) (f : Flags) : Bool :=
  match e with
  | .sosNotice => f.sos && !f.duress && !f.unknown
  | .lostContactNotice => f.elapsed && !f.sos && !f.duress && !f.unknown
  | .duressNotice => f.duress && !f.sos && !f.unknown
  | .handover => !f.sos && !f.unknown && (if f.duress then f.after else f.elapsed && f.met)
  | .other => !f.sos && !f.duress && f.elapsed && f.met && !f.unknown

theorem contains_eq_any (path : List Step) (s : Step) : path.contains s = path.any (· == s) := by
  induction path with
  | nil => rfl
  | cons a rest ih =>
    rw [List.contains_cons, List.any_cons, ih]
    congr 1
    exact Bool.eq_iff_iff.mpr ⟨fun h => by simpa using (eq_of_beq h).symm,
      fun h => by simpa using (eq_of_beq h).symm⟩

/-- The flags of the path a cycle took, as `Ev::action` reads them. -/
def flagsOf (path : List Step) : Flags :=
  ⟨path.any (label · |>.elapsed), path.any (label · |>.met), path.any (label · |>.unknown),
    path.any (label · |>.sos), path.any (label · |>.duress), Sos.metAfter path⟩

/-- On the path a cycle took, the question about the flags is the one about the path. -/
theorem allows_eq_allowed (e : Sos.Effect) (path : List Step) :
    allows e (flagsOf path) = Sos.allowed e path := by
  cases e <;> simp only [allows, Sos.allowed, flagsOf, label, contains_eq_any]
  congr

/-- An edge between two steps, by their numbers, with the step it leaves and its outcome. -/
structure Edge where
  src : Nat
  dst : Nat
  left : Step
  deriving DecidableEq, Repr

/-- The routes from `start`: where one leads and the edges it took. -/
inductive Route (edges : List Edge) (start : Nat) : Nat → List Edge → Prop
  | here : Route edges start start []
  | on {route : List Edge} (e : Edge) (he : e ∈ edges) (h : Route edges start e.src route) :
      Route edges start e.dst (route ++ [e])

/-- What a route passed, in order. -/
def pathOf (route : List Edge) : List Step := route.map (·.left)

/-- A route up to one of its edges is a route to where that edge leaves. -/
theorem Route.upTo {edges : List Edge} {start v : Nat} {route : List Edge}
    (h : Route edges start v route) :
    ∀ pre e post, route = pre ++ e :: post → Route edges start e.src pre := by
  induction h with
  | here => intro pre e post hp; simp at hp
  | @on route last he h ih =>
    intro pre e post hp
    rcases List.eq_nil_or_concat post with rfl | ⟨post', x, rfl⟩
    · obtain ⟨rfl, hx⟩ := List.append_inj' hp rfl
      obtain rfl : last = e := by simpa using hx
      exact h
    · have hp' : route ++ [last] = (pre ++ e :: post') ++ [x] := by simpa using hp
      obtain ⟨rfl, -⟩ := List.append_inj' hp' rfl
      exact ih pre e post' rfl

/-- What a route collects when each edge says what `says` says of it. -/
def collected (says : Edge → Flags) (route : List Edge) : Flags :=
  ⟨route.any (says · |>.elapsed), route.any (says · |>.met), route.any (says · |>.unknown),
    route.any (says · |>.sos), route.any (says · |>.duress), route.any (says · |>.after)⟩

theorem collected_snoc (says : Edge → Flags) (route : List Edge) (e : Edge) :
    collected says (route ++ [e]) = (collected says route).or (says e) := by
  simp [collected, Flags.or]

/-- The flags found so far: a step and what one route to it collected. -/
abbrev Found := List (Nat × Flags)

/-- One step hands its flags on along every edge that leaves it. -/
def relax (says : Edge → Flags) (edges : List Edge) (found : Found) (v : Nat) : Found :=
  found ++ (found.filter (·.1 == v)).flatMap fun p =>
    (edges.filter (·.src == v)).map fun e => (e.dst, p.2.or (says e))

/-- `path_labels`: the steps in order, from a start that has passed nothing. -/
def collect (says : Edge → Flags) (edges : List Edge) (start : Nat) (order : List Nat) : Found :=
  order.foldl (relax says edges) [(start, collected says [])]

theorem mem_relax {says : Edge → Flags} {edges : List Edge} {found : Found} {v : Nat}
    {p : Nat × Flags} :
    p ∈ relax says edges found v ↔ p ∈ found ∨
      ∃ f, (v, f) ∈ found ∧ ∃ e ∈ edges, e.src = v ∧ p = (e.dst, f.or (says e)) := by
  simp only [relax, List.mem_append, List.mem_flatMap, List.mem_map, List.mem_filter, beq_iff_eq]
  constructor
  · rintro (h | ⟨⟨u, f⟩, ⟨hf, rfl⟩, e, ⟨he, hs⟩, rfl⟩)
    · exact .inl h
    · exact .inr ⟨f, hf, e, he, hs, rfl⟩
  · rintro (h | ⟨f, hf, e, he, hs, rfl⟩)
    · exact .inl h
    · exact .inr ⟨(v, f), ⟨hf, rfl⟩, e, ⟨he, hs⟩, rfl⟩

/-- What is found stays found. -/
theorem mem_foldl_of_mem (says : Edge → Flags) (edges : List Edge) (order : List Nat) :
    ∀ (found : Found) (p : Nat × Flags), p ∈ found → p ∈ order.foldl (relax says edges) found := by
  induction order with
  | nil => exact fun _ _ h => h
  | cons v rest ih => exact fun found p h => ih _ p (mem_relax.mpr (.inl h))

/-- Nothing new is found for a step that none of the steps to come leads to. -/
theorem mem_of_mem_foldl {says : Edge → Flags} {edges : List Edge} {w : Nat} {f : Flags}
    (order : List Nat) :
    ∀ (found : Found), (∀ e ∈ edges, e.dst = w → e.src ∉ order) →
      (w, f) ∈ order.foldl (relax says edges) found → (w, f) ∈ found := by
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
theorem route_found {says : Edge → Flags} {edges : List Edge} {start : Nat} {order : List Nat}
    (ht : Topological edges order) {v : Nat} {route : List Edge} (h : Route edges start v route) :
    (v, collected says route) ∈ collect says edges start order := by
  induction h with
  | here => exact mem_foldl_of_mem _ _ _ _ _ (List.mem_singleton.mpr rfl)
  | @on route e he _ ih =>
    obtain ⟨pre, post, hsplit⟩ := List.append_of_mem (ht.covers e he)
    unfold collect at ih ⊢
    rw [hsplit, List.foldl_append] at ih ⊢
    have before := mem_of_mem_foldl _ _ (ht.forward pre e.src post hsplit) ih
    rw [List.foldl_cons]
    apply mem_foldl_of_mem
    rw [collected_snoc]
    exact mem_relax.mpr (.inr ⟨_, before, e, he, rfl, rfl⟩)

/-- Whatever is found belongs to a route, in any order. -/
theorem found_route {says : Edge → Flags} {edges : List Edge} {start : Nat} (order : List Nat) :
    ∀ (found : Found),
      (∀ p ∈ found, ∃ route, Route edges start p.1 route ∧ p.2 = collected says route) →
      ∀ p ∈ order.foldl (relax says edges) found,
        ∃ route, Route edges start p.1 route ∧ p.2 = collected says route := by
  induction order with
  | nil => exact fun _ h => h
  | cons v rest ih =>
    intro found h
    apply ih
    intro p hp
    rcases mem_relax.mp hp with hp | ⟨f, hf, e, he, hs, rfl⟩
    · exact h p hp
    · obtain ⟨route, hr, hroute⟩ := h _ hf
      subst hs
      simp only at hr hroute
      exact ⟨route ++ [e], .on e he hr, by rw [collected_snoc, hroute]⟩

/-- The first walk: what each edge says by itself. -/
def plain (e : Edge) : Flags := label e.left

/-- Whether every route to a step passed a duress reply, by what the first walk found. -/
def behind (found : Found) (v : Nat) : Bool := found.all fun p => p.1 != v || p.2.duress

/-- `labelled`: the second walk, where a quorum behind a duress reply says so. -/
def ordered (found : Found) (e : Edge) : Flags :=
  { label e.left with after := e.left == (.quorum, .met) && behind found e.src }

/-- The validator's verdict on one action: every combination of flags found for it is allowed. -/
def accepts (edges : List Edge) (start : Nat) (order : List Nat) (action : Nat) (e : Sos.Effect) :
    Bool :=
  (collect (ordered (collect plain edges start order)) edges start order).all fun p =>
    p.1 != action || allows e p.2

/-- But for the order of a quorum and a duress reply, a route collects the flags of its path. -/
theorem collected_eq (found : Found) (route : List Edge) :
    { collected (ordered found) route with after := false } =
      { flagsOf (pathOf route) with after := false } := by
  simp [collected, flagsOf, pathOf, ordered, List.any_map, Function.comp_def]

/-- A quorum the second walk takes for one behind a duress reply is behind one on every route. -/
theorem collected_after {edges : List Edge} {start : Nat} {order : List Nat}
    (ht : Topological edges order) {v : Nat} {route : List Edge} (hr : Route edges start v route)
    (h : (collected (ordered (collect plain edges start order)) route).after = true) :
    Sos.metAfter (pathOf route) = true := by
  simp only [collected, List.any_eq_true, ordered, Bool.and_eq_true] at h
  obtain ⟨e, he, hm, hb⟩ := h
  obtain ⟨pre, post, rfl⟩ := List.append_of_mem he
  have hfound := route_found (says := plain) ht (hr.upTo pre e post rfl)
  have hd := List.all_eq_true.mp hb _ hfound
  simp only [bne_self_eq_false, Bool.false_or, collected, List.any_eq_true, plain, label] at hd
  obtain ⟨d, hd, hw⟩ := hd
  rw [pathOf, List.map_append]
  refine Sos.metAfter_of_mem _ _ ?_ ?_
  · exact List.mem_map.mpr ⟨d, hd, beq_iff_eq.mp hw⟩
  · exact List.mem_map.mpr ⟨e, List.mem_cons_self, beq_iff_eq.mp hm⟩

/-- An accepted plan has no route to an effect that the evaluator would refuse after it. -/
theorem accepts_sound {edges : List Edge} {start : Nat} {order : List Nat}
    (ht : Topological edges order) {action : Nat} {e : Sos.Effect}
    (h : accepts edges start order action e = true) {route : List Edge}
    (hr : Route edges start action route) : Sos.allowed e (pathOf route) = true := by
  simp only [accepts, List.all_eq_true, Bool.or_eq_true, bne_iff_ne, ne_eq] at h
  have ha := (h _ (route_found ht hr)).resolve_left (fun hn => hn rfl)
  have same := collected_eq (collect plain edges start order) route
  have after := collected_after ht hr
  rw [← allows_eq_allowed]
  simp only [Flags.mk.injEq, and_true] at same
  obtain ⟨h1, h2, h3, h4, h5⟩ := same
  cases e <;> simp only [allows, h1, h2, h3, h4, h5] at ha ⊢
  · exact ha
  · exact ha
  · exact ha
  · simp only [Bool.and_eq_true] at ha ⊢
    refine ⟨ha.1, ?_⟩
    split
    · rename_i hd
      exact after (by simpa [hd] using ha.2)
    · rename_i hd
      simpa [hd] using ha.2
  · exact ha

/-- For every effect but a release or a message a refusal has its route. -/
theorem refused_has_a_route {edges : List Edge} {start : Nat} {order : List Nat} {action : Nat}
    {e : Sos.Effect} (he : e ≠ .handover) (h : accepts edges start order action e = false) :
    ∃ route, Route edges start action route ∧ Sos.allowed e (pathOf route) = false := by
  simp only [accepts, List.all_eq_false, Bool.or_eq_true, bne_iff_ne, ne_eq, not_or,
    Decidable.not_not, Bool.not_eq_true] at h
  obtain ⟨p, hp, hd, ha⟩ := h
  obtain ⟨route, hr, hf⟩ := found_route order _
    (by intro q hq; rw [List.mem_singleton.mp hq]; exact ⟨[], .here, rfl⟩) p hp
  refine ⟨route, hd ▸ hr, ?_⟩
  have same := collected_eq (collect plain edges start order) route
  rw [hf] at ha
  rw [← allows_eq_allowed]
  simp only [Flags.mk.injEq, and_true] at same
  obtain ⟨h1, h2, h3, h4, h5⟩ := same
  cases e <;> first | exact absurd rfl he | simpa only [allows, h1, h2, h3, h4, h5] using ha

end GrandFinale.Static

namespace GrandFinale

/-- INV-018. A plan the validator accepts has no unsafe route: whichever route a cycle takes to an
action that is no notice, it leaves nothing on `unknown` and no window on `sos`, and it leaves a
window on `elapsed` and a quorum on `met`. Only to a simulated release or message may it leave a
window on `duress` instead, and then it leaves a quorum on `met` after that, whatever it passed
before. -/
theorem inv018_accepted_plan_has_no_unsafe_route {edges : List Static.Edge} {start action : Nat}
    {order : List Nat} (ht : Static.Topological edges order)
    {e : Sos.Effect} (he : e = .handover ∨ e = .other)
    (h : Static.accepts edges start order action e = true) (route : List Static.Edge)
    (hr : Static.Route edges start action route) :
    let path := Static.pathOf route
    ((Kind.window, Sos.Left.elapsed) ∈ path ∧ (Kind.quorum, Sos.Left.met) ∈ path ∨
      e = .handover ∧ ∃ before after, path = before ++ (.window, .duress) :: after ∧
        (Kind.quorum, Sos.Left.met) ∈ after) ∧
      (Kind.window, Sos.Left.sos) ∉ path ∧ ∀ s ∈ path, s.2 ≠ .unknown := by
  intro path
  have ha := Static.accepts_sound ht h hr
  have none : ¬ path.any (·.2 == .unknown) = true → ∀ s ∈ path, s.2 ≠ .unknown := fun hn s hs hu =>
    hn (List.any_eq_true.mpr ⟨s, hs, beq_iff_eq.mpr hu⟩)
  rcases he with rfl | rfl
  · simp only [Sos.allowed, Bool.and_eq_true, Bool.not_eq_true', ← Bool.not_eq_true,
      List.contains_iff_mem] at ha
    obtain ⟨⟨hs, hu⟩, hw⟩ := ha
    refine ⟨?_, hs, none hu⟩
    split at hw
    · obtain ⟨before, after, hp, -, hm⟩ := (Sos.metAfter_iff _).mp hw
      exact .inr ⟨rfl, before, after, hp, hm⟩
    · simp only [Bool.and_eq_true, List.contains_iff_mem] at hw
      exact .inl hw
  · simp only [Sos.allowed, Bool.and_eq_true, Bool.not_eq_true', ← Bool.not_eq_true,
      List.contains_iff_mem] at ha
    exact ⟨.inl ⟨ha.1.1.2, ha.1.2⟩, ha.1.1.1.1, none ha.2⟩

/-- INV-018 is not vacuous: schedule, window, attestation, quorum, action is accepted; the same plan
with an edge from the unmet quorum to the action, or from the unknown window, is refused. -/
example :
    let plan : List Static.Edge := [⟨0, 1, (.schedule, .another)⟩, ⟨1, 2, (.window, .elapsed)⟩,
      ⟨2, 3, (.attestation, .another)⟩, ⟨3, 4, (.quorum, .met)⟩]
    let judged := fun e more => Static.accepts (plan ++ more) 0 [0, 1, 2, 3, 4] 4 e
    judged .other [] = true ∧ judged .handover [] = true ∧
      judged .other [⟨3, 4, (.quorum, .another)⟩] = false ∧
      judged .other [⟨1, 3, (.window, .unknown)⟩] = false := by decide

/-- The order counts. A duress reply (step 5) after a met quorum (step 3) does not reach the release
(step 6) by itself: it takes a quorum of its own (step 7), and a publication is out of reach either
way. -/
example :
    let plan : List Static.Edge := [⟨0, 1, (.schedule, .another)⟩, ⟨1, 2, (.window, .elapsed)⟩,
      ⟨2, 3, (.attestation, .another)⟩, ⟨3, 4, (.quorum, .met)⟩, ⟨4, 5, (.challenge, .another)⟩]
    let judged := fun e more => Static.accepts (plan ++ more) 0 [0, 1, 2, 3, 4, 5, 7, 6] 6 e
    judged .handover [⟨5, 6, (.window, .duress)⟩] = false ∧
      judged .handover [⟨5, 7, (.window, .duress)⟩, ⟨7, 6, (.quorum, .met)⟩] = true ∧
      judged .other [⟨5, 7, (.window, .duress)⟩, ⟨7, 6, (.quorum, .met)⟩] = false := by decide

/-- The flags each effect may follow, as `path_refusal` reads the bits: the Rust test
`every_combination_of_outcomes_is_judged_as_the_proof_says` holds the same lists. -/
example :
    let of := fun e => (List.range 64).filter fun n =>
      Static.allows e ⟨n.testBit 0, n.testBit 1, n.testBit 2, n.testBit 3, n.testBit 4, n.testBit 5⟩
    of .other = [3, 35] ∧ of .handover = [3, 35, 48, 49, 50, 51] ∧
      of .duressNotice = [16, 17, 18, 19, 48, 49, 50, 51] ∧
      of .lostContactNotice = [1, 3, 33, 35] ∧
      of .sosNotice = [8, 9, 10, 11, 40, 41, 42, 43] := by decide

end GrandFinale
