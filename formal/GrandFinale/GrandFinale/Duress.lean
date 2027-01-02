import GrandFinale.Static

/-!
# A duress reply, and who may stop what it starts

Models what plan semantics 2 (ADR 0019) adds to `crates/gf-engine/src/eval.rs` and to
`path_refusal` in `crates/gf-model/src/validate.rs`: where a duress reply may lead, what the
principal's own device is told of it, when revocation data vouches for a word, and when a stand-down
on the duress track stops its action.

Each part is a model of its own, reduced to what decides the question; the definitions follow the
Rust loops, and the theorems say what those loops amount to. Signatures are taken as verified: what
a log entry says here is what its signature proved there. Left out: the rounds of the coordinators
and the hold (INV-001 has them for the path on silence, and the track runs the same code), the
revision chain, and how long a revocation or a cancel stays fresh. Rust tests hold those
(`crates/gf-engine/tests/defense.rs`).
-/

namespace GrandFinale.Duress

/-- What the log brings to a window that takes a duress reply: an answer with its bindings, proved
as a confirmation or as a duress reply; the principal's stand-down; or anything else. -/
inductive Read
  | answer (bindings : Nat) (duress : Bool)
  | standDown
  | other
  deriving DecidableEq, Repr

/-- What the cycle the principal sees says of one entry: it counted, it repeats an earlier one, it
closed the window, or nothing. -/
inductive Told
  | counted | repeated | closed | cancelled | nothing
  deriving DecidableEq, Repr

/-- The visible scan of the window, in log order, with the answers it has heard. `key` is what makes
two answers one: the engine takes `Entry::twin`, the bindings without the proof. -/
def scan {α : Type} [BEq α] (key : Nat → Bool → α) (required : Nat) : List α → List Read → List Told
  | _, [] => []
  | _, .standDown :: _ => [.cancelled]
  | heard, .other :: rest => .nothing :: scan key required heard rest
  | heard, .answer b d :: rest =>
    if heard.contains (key b d) then .repeated :: scan key required heard rest
    else if heard.length + 1 ≥ required then [.closed]
    else .counted :: scan key required (key b d :: heard) rest

/-- The same entry as an ordinary answer. -/
def Read.ordinary : Read → Read
  | .answer b _ => .answer b false
  | e => e

/-- The engine's key: the bindings alone. -/
def twin : Nat → Bool → Nat := fun b _ => b

theorem scan_ordinary (required : Nat) (log : List Read) :
    ∀ heard, scan twin required heard log = scan twin required heard (log.map Read.ordinary) := by
  induction log with
  | nil => intro heard; rfl
  | cons e rest ih =>
    intro heard
    cases e with
    | answer b d => simp only [List.map_cons, Read.ordinary, scan, twin, ih]; rfl
    | standDown => rfl
    | other => simp only [List.map_cons, Read.ordinary, scan, ih]

/-- What one coordinator said of the revocation data, and whether its key was still good. -/
structure Report where
  start : Nat
  stop : Nat
  received : Nat
  complete : Bool
  live : Bool
  deriving Repr

/-- A report that speaks of the moment `a` and was read by `upTo`. -/
def Report.speaks (r : Report) (a upTo : Nat) : Bool :=
  r.live && decide (r.start ≤ a) && decide (a < r.stop) && decide (r.received ≤ upTo)

/-- `Ev::covered`: the loop over the log, with what vouched so far. Data that says it was incomplete
ends it. -/
def coveredFrom (a upTo : Nat) : Bool → List Report → Bool
  | vouched, [] => vouched
  | vouched, r :: rest =>
    if r.speaks a upTo then
      if r.complete then coveredFrom a upTo (vouched || decide (a ≤ r.received)) rest else false
    else coveredFrom a upTo vouched rest

theorem coveredFrom_iff (a upTo : Nat) (log : List Report) :
    ∀ vouched, coveredFrom a upTo vouched log = true ↔
      (∀ r ∈ log, r.speaks a upTo = true → r.complete = true) ∧
      (vouched = true ∨ ∃ r ∈ log, r.speaks a upTo = true ∧ a ≤ r.received) := by
  induction log with
  | nil => intro vouched; simp [coveredFrom]
  | cons r rest ih =>
    intro vouched
    unfold coveredFrom
    cases hs : r.speaks a upTo with
    | false => simp [ih, hs]
    | true =>
      cases hc : r.complete with
      | false => simp [hs, hc]
      | true => simp [ih, hs, hc, or_assoc]

/-- What an action on a duress reply's track reads: the principal's key asked for a stop, a listed
friend said they spoke with the principal, or anything else. -/
inductive Word
  | stop
  | spoke (friend : Nat)
  | other
  deriving DecidableEq, Repr

/-- `Ev::corroborated`: one entry after another, until a stop was asked for and enough distinct
friends are heard. -/
def stopped (threshold : Nat) : Bool → List Nat → List Word → Bool
  | asked, heard, [] => asked && decide (threshold ≤ heard.length)
  | asked, heard, w :: rest =>
    if asked && decide (threshold ≤ heard.length) then true
    else match w with
      | .stop => stopped threshold true heard rest
      | .spoke f => stopped threshold asked (if heard.contains f then heard else f :: heard) rest
      | .other => stopped threshold asked heard rest

/-- The friends heard by the end of a log, each once. -/
def friends : List Nat → List Word → List Nat
  | heard, [] => heard
  | heard, .spoke f :: rest => friends (if heard.contains f then heard else f :: heard) rest
  | heard, _ :: rest => friends heard rest

theorem heard_le_friends (log : List Word) : ∀ heard, heard.length ≤ (friends heard log).length := by
  induction log with
  | nil => intro heard; exact Nat.le_refl _
  | cons w rest ih =>
    intro heard
    cases w with
    | spoke f =>
      simp only [friends]
      refine Nat.le_trans ?_ (ih _)
      split
      · exact Nat.le_refl _
      · exact Nat.le_succ _
    | stop => exact ih heard
    | other => exact ih heard

theorem stopped_iff (threshold : Nat) (log : List Word) :
    ∀ asked heard, stopped threshold asked heard log = true ↔
      (asked = true ∨ Word.stop ∈ log) ∧ threshold ≤ (friends heard log).length := by
  induction log with
  | nil => intro asked heard; simp [stopped, friends]
  | cons w rest ih =>
    intro asked heard
    unfold stopped
    split
    · rename_i h
      simp only [Bool.and_eq_true, decide_eq_true_eq] at h
      simp [h.1, Nat.le_trans h.2 (heard_le_friends (w :: rest) heard)]
    · cases w with
      | stop => simp [ih, friends]
      | spoke f => simp [ih, friends]
      | other => simp [ih, friends]

/-- No friend is heard twice, and each one heard spoke. -/
theorem friends_distinct (log : List Word) :
    ∀ heard, heard.Nodup → (friends heard log).Nodup ∧
      ∀ f ∈ friends heard log, f ∈ heard ∨ Word.spoke f ∈ log := by
  induction log with
  | nil => exact fun heard hn => ⟨hn, fun f hf => .inl hf⟩
  | cons w rest ih =>
    intro heard hn
    cases w with
    | spoke g =>
      have grown : (if heard.contains g then heard else g :: heard).Nodup := by
        split
        · exact hn
        · rename_i hg
          exact List.nodup_cons.mpr ⟨fun hm => hg (List.contains_iff_mem.mpr hm), hn⟩
      obtain ⟨hd, hm⟩ := ih _ grown
      refine ⟨hd, fun f hf => ?_⟩
      rcases hm f hf with h | h
      · split at h
        · exact .inl h
        · rcases List.mem_cons.mp h with rfl | h
          · exact .inr List.mem_cons_self
          · exact .inl h
      · exact .inr (List.mem_cons_of_mem _ h)
    | stop =>
      obtain ⟨hd, hm⟩ := ih heard hn
      exact ⟨hd, fun f hf => (hm f hf).imp id (List.mem_cons_of_mem _)⟩
    | other =>
      obtain ⟨hd, hm⟩ := ih heard hn
      exact ⟨hd, fun f hf => (hm f hf).imp id (List.mem_cons_of_mem _)⟩

end GrandFinale.Duress

namespace GrandFinale

/-- **INV-020 A duress reply leads to a notice about it, or to a release or a message behind the
friends' quorum.** For a plan the validator accepts: a route that left a window on `duress` and ends
in an effect took no `unknown` and no `sos` edge, and the effect is the duress notice, or a release or
a message whose route passed a met quorum. Access, ownership, a publication and every other notice are
out of its reach. The evaluator asks the same of the path a track took (`Static.allows_eq_allowed`). -/
theorem inv020_duress_leads_only_to_listed_effects {edges : List Static.Edge}
    {start action : Nat} {order : List Nat} {e : Sos.Effect} (ht : Static.Topological edges order)
    (h : Static.accepts edges start order action e = true) (path : List Sos.Step)
    (hr : Static.Route edges start action path) (hd : (Kind.window, Sos.Left.duress) ∈ path) :
    (e = .duressNotice ∨ e = .handover ∧ (Kind.quorum, Sos.Left.met) ∈ path) ∧
      (Kind.window, Sos.Left.sos) ∉ path ∧ ∀ s ∈ path, s.2 ≠ .unknown := by
  have ha := (Static.accepts_iff ht action e).mp h path hr
  have none : ¬ path.any (·.2 == .unknown) = true → ∀ s ∈ path, s.2 ≠ .unknown := fun hn s hs hu =>
    hn (List.any_eq_true.mpr ⟨s, hs, beq_iff_eq.mpr hu⟩)
  have hc := List.contains_iff_mem.mpr hd
  cases e <;>
    simp only [Sos.allowed, hc, Bool.not_true, Bool.and_false, Bool.false_and, Bool.true_and,
      Bool.true_or, Bool.and_true, Bool.false_eq_true, Bool.and_eq_true, Bool.not_eq_true',
      ← Bool.not_eq_true, List.contains_iff_mem] at ha
  · exact ⟨.inl rfl, ha.1, none ha.2⟩
  · exact ⟨.inr ⟨rfl, ha.1.2⟩, ha.1.1, none ha.2⟩

/-- **INV-021 The principal's own device is told the same of a duress reply as of an ordinary one.**
The visible scan of a window says of every entry exactly what it says when each duress reply in the
log is an ordinary answer with the same bindings, however many of either came and in whatever order. -/
theorem inv021_the_visible_scan_hides_duress (required : Nat) (log : List Duress.Read) :
    Duress.scan Duress.twin required [] log =
      Duress.scan Duress.twin required [] (log.map Duress.Read.ordinary) :=
  Duress.scan_ordinary required log []

/-- INV-021 rests on what makes two answers one. Told apart by their proofs, a duress reply followed
by an ordinary one would count twice where two ordinary ones count once, and whoever holds the device
could find out by asking for a second answer. -/
example :
    let log : List Duress.Read := [.answer 7 true, .answer 7 false]
    let byProof : Nat → Bool → Nat × Bool := fun b d => (b, d)
    Duress.scan byProof 3 [] log = [.counted, .counted] ∧
      Duress.scan byProof 3 [] (log.map Duress.Read.ordinary) = [.counted, .repeated] ∧
      Duress.scan Duress.twin 3 [] log = [.counted, .repeated] := by decide

/-- **INV-022 A word counts only under revocation data that vouches for it, and doubt wins.** Under
`revocation: required`, the loop over the log covers a word received at `a` exactly when some live
complete report that speaks of `a` came at or after it, and no live report read so far calls the data
of that moment incomplete. Which of two disagreeing reports came first changes nothing. -/
theorem inv022_uncovered_word_never_counts (a upTo : Nat) (log : List Duress.Report) :
    Duress.coveredFrom a upTo false log = true ↔
      (∃ r ∈ log, r.speaks a upTo = true ∧ r.complete = true ∧ a ≤ r.received) ∧
        ∀ r ∈ log, r.speaks a upTo = true → r.complete = true := by
  rw [Duress.coveredFrom_iff]
  simp only [Bool.false_eq_true, false_or]
  constructor
  · rintro ⟨all, r, hr, hs, hle⟩
    exact ⟨⟨r, hr, hs, all r hr hs, hle⟩, all⟩
  · rintro ⟨⟨r, hr, hs, _, hle⟩, all⟩
    exact ⟨all, r, hr, hs, hle⟩

/-- INV-022 is not vacuous: one complete report covers, the same from a revoked key does not, and a
report of incomplete data undoes it from either side. -/
example :
    let yes : Duress.Report := ⟨0, 10, 10, true, true⟩
    let no : Duress.Report := ⟨4, 6, 9, false, true⟩
    let of := Duress.coveredFrom 5 20 false
    of [yes] = true ∧ of [{ yes with live := false }] = false ∧ of [yes, no] = false ∧
      of [no, yes] = false := by decide

/-- **INV-023 On a duress track the principal's key alone stops nothing, and a stop needs its
friends.** The action is stopped exactly when the principal's key asked for it and as many distinct
listed friends as the rule names said they spoke with the principal, in any order; the friends are
distinct and each of them spoke. -/
theorem inv023_a_stop_under_duress_needs_its_friends (threshold : Nat) (log : List Duress.Word) :
    (Duress.stopped threshold false [] log = true ↔
      Duress.Word.stop ∈ log ∧ threshold ≤ (Duress.friends [] log).length) ∧
    (Duress.friends [] log).Nodup ∧
      ∀ f ∈ Duress.friends [] log, Duress.Word.spoke f ∈ log := by
  obtain ⟨hd, hm⟩ := Duress.friends_distinct log [] List.nodup_nil
  refine ⟨by simp [Duress.stopped_iff], hd, fun f hf => ?_⟩
  exact (hm f hf).resolve_left (List.not_mem_nil)

/-- INV-023 is not vacuous: a stop and two friends stop it in either order; one friend twice, or two
friends with nobody asking, do not. -/
example :
    let of := Duress.stopped 2 false []
    of [.stop, .spoke 1, .spoke 2] = true ∧ of [.spoke 1, .other, .spoke 2, .stop] = true ∧
      of [.stop, .stop, .spoke 1, .spoke 1] = false ∧ of [.spoke 1, .spoke 2] = false := by decide

end GrandFinale
