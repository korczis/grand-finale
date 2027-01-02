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
and the hold (INV-001 has them for the path on silence, and the track runs the same code), which of two
duress replies opens the track, the revision chain, and how long a revocation or a cancel stays fresh. Rust tests hold those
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

/-- What an action on a duress reply's track reads: the principal's key asked for a stop, and after
the reply a revocation it signs is such a wish; a listed friend said they spoke with the principal, and
the word counts or no revocation data covers it yet; a listed friend gave up their own key; or anything
else, a friend's key the principal took away before the reply among it. -/
inductive Word
  | stop
  | spoke (friend : Nat)
  | unsure (friend : Nat)
  | gaveUp (friend : Nat)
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
      | _ => stopped threshold asked heard rest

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
    | _ => exact ih heard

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
      | _ => simp [ih, friends]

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
    | _ =>
      obtain ⟨hd, hm⟩ := ih heard hn
      exact ⟨hd, fun f hf => (hm f hf).imp id (List.mem_cons_of_mem _)⟩

/-- How an action on the track ends: stopped, paused because the friends can no longer decide a wish
to stop, or with its effect. -/
inductive Ending
  | stopped | undecided | given
  deriving DecidableEq, Repr

/-- Every friend who said they spoke with the principal, whether the word counts or not. -/
def came (log : List Word) : List Nat :=
  friends [] (log.map fun w => match w with | .unsure f => .spoke f | w => w)

/-- The end of the hold (`Ev::action`, `cancel.corroboration_undecided`). Somebody asked for a stop and
it did not come about: undecided when too few listed friends still hold their own key, or when enough
of them spoke and their words are not covered. -/
def ending (threshold : Nat) (listed : List Nat) (log : List Word) : Ending :=
  let left := listed.filter fun f => !log.contains (.gaveUp f)
  if stopped threshold false [] log then .stopped
  else if log.contains .stop &&
      (decide (left.length < threshold) || decide (threshold ≤ (came log).length)) then .undecided
  else .given

/-- Words of the principal's key alone name no friend. -/
theorem friends_of_none (log : List Word) (h : ∀ w ∈ log, w = .stop ∨ w = .other) :
    friends [] log = [] := by
  induction log with
  | nil => rfl
  | cons w rest ih =>
    have hr := ih fun w hw => h w (List.mem_cons_of_mem _ hw)
    rcases h w List.mem_cons_self with rfl | rfl <;> exact hr

/-- What one coordinator said of the revocation data, and whether the issuer's key is still good at the
moment of judging. -/
structure Report where
  issuer : Nat
  start : Nat
  stop : Nat
  received : Nat
  complete : Bool
  live : Bool
  deriving Repr

/-- A report that speaks of the moment `a`, read by `upTo`. It speaks of no moment after it came. -/
def Report.speaks (r : Report) (a upTo : Nat) : Bool :=
  r.live && decide (r.start ≤ a) && decide (a < r.stop) && decide (a ≤ r.received) &&
    decide (r.received ≤ upTo)

/-- A report that vouches, as the word of its issuer: each coordinator is heard once. -/
def Report.word (a upTo : Nat) (r : Report) : Word :=
  if r.speaks a upTo && r.complete then .spoke r.issuer else .other

/-- `Ev::covered`: the loop over the log, with who vouched so far. Data that says it was incomplete
ends it. -/
def coveredFrom (a upTo need : Nat) : List Nat → List Report → Bool
  | heard, [] => decide (need ≤ heard.length)
  | heard, r :: rest =>
    if r.speaks a upTo then
      if r.complete then
        coveredFrom a upTo need (if heard.contains r.issuer then heard else r.issuer :: heard) rest
      else false
    else coveredFrom a upTo need heard rest

theorem coveredFrom_iff (a upTo need : Nat) (log : List Report) :
    ∀ heard, coveredFrom a upTo need heard log = true ↔
      (∀ r ∈ log, r.speaks a upTo = true → r.complete = true) ∧
        need ≤ (friends heard (log.map (Report.word a upTo))).length := by
  induction log with
  | nil => intro heard; simp [coveredFrom, friends]
  | cons r rest ih =>
    intro heard
    unfold coveredFrom
    cases hs : r.speaks a upTo with
    | false => simp [ih, hs, Report.word, friends]
    | true =>
      cases hc : r.complete with
      | false => simp [hs, hc]
      | true => simp [ih, hs, hc, Report.word, friends]

end GrandFinale.Duress

namespace GrandFinale

/-- **INV-020 A duress reply leads to a notice about it, or to a release or a message behind the
friends' quorum that follows it.** For a plan the validator accepts: a route that left a window on
`duress` and ends in an effect took no `unknown` and no `sos` edge, and the effect is the duress notice,
or a release or a message whose route passed a met quorum after the reply. A quorum met before it does
not count. Access, ownership, a publication and every other notice are out of its reach. The evaluator
asks the same of the path a track took (`Static.allows_eq_allowed`). -/
theorem inv020_duress_leads_only_to_listed_effects {edges : List Static.Edge}
    {start action : Nat} {order : List Nat} {e : Sos.Effect} (ht : Static.Topological edges order)
    (h : Static.accepts edges start order action e = true) (route : List Static.Edge)
    (hr : Static.Route edges start action route)
    (hd : (Kind.window, Sos.Left.duress) ∈ Static.pathOf route) :
    let path := Static.pathOf route
    (e = .duressNotice ∨ e = .handover ∧
      ∃ before after, path = before ++ (.window, .duress) :: after ∧
        (Kind.window, Sos.Left.duress) ∉ before ∧ (Kind.quorum, Sos.Left.met) ∈ after) ∧
      (Kind.window, Sos.Left.sos) ∉ path ∧ ∀ s ∈ path, s.2 ≠ .unknown := by
  intro path
  have ha := Static.accepts_sound ht h hr
  have none : ¬ path.any (·.2 == .unknown) = true → ∀ s ∈ path, s.2 ≠ .unknown := fun hn s hs hu =>
    hn (List.any_eq_true.mpr ⟨s, hs, beq_iff_eq.mpr hu⟩)
  have hc := List.contains_iff_mem.mpr hd
  cases e <;>
    simp only [Sos.allowed, hc, ite_true, Bool.not_true, Bool.and_false, Bool.false_and,
      Bool.true_and, Bool.false_eq_true, Bool.and_eq_true, Bool.not_eq_true', ← Bool.not_eq_true,
      List.contains_iff_mem] at ha
  · exact ⟨.inl rfl, ha.1, none ha.2⟩
  · exact ⟨.inr ⟨rfl, (Sos.metAfter_iff _).mp ha.2⟩, ha.1.1, none ha.1.2⟩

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

/-- **INV-022 A word counts only under revocation data that enough coordinators vouch for, and doubt
wins.** Under `revocation: required`, the loop over the log covers a word received at `a` exactly when
no report that speaks of `a` calls the data of that moment incomplete, and as many coordinators as an
effect needs acknowledgments vouch for it: they are distinct, and each signed a complete report that
spans `a`, came at or after it, and whose issuer still holds the key. Which of two disagreeing reports
came first changes nothing. -/
theorem inv022_uncovered_word_never_counts (a upTo need : Nat) (log : List Duress.Report) :
    let vouching := Duress.friends [] (log.map (Duress.Report.word a upTo))
    (Duress.coveredFrom a upTo need [] log = true ↔
      (∀ r ∈ log, r.speaks a upTo = true → r.complete = true) ∧ need ≤ vouching.length) ∧
    vouching.Nodup ∧
      ∀ c ∈ vouching, ∃ r ∈ log, r.issuer = c ∧ r.speaks a upTo = true ∧ r.complete = true := by
  intro vouching
  obtain ⟨hd, hm⟩ := Duress.friends_distinct (log.map (Duress.Report.word a upTo)) [] List.nodup_nil
  refine ⟨Duress.coveredFrom_iff a upTo need log [], hd, fun c hc => ?_⟩
  obtain ⟨r, hr, hw⟩ := List.mem_map.mp ((hm c hc).resolve_left List.not_mem_nil)
  unfold Duress.Report.word at hw
  split at hw
  · rename_i hs
    simp only [Bool.and_eq_true] at hs
    exact ⟨r, hr, by simpa using hw, hs⟩
  · simp at hw

/-- INV-022 is not vacuous. Two complete reports cover where two are needed; one does not, however often
it is repeated, and neither do two when a key is gone. A report of incomplete data undoes them from
either side, until its issuer's key is gone, and says nothing of a moment after it came. -/
example :
    let yes : Duress.Report := ⟨1, 0, 10, 10, true, true⟩
    let too : Duress.Report := { yes with issuer := 2 }
    let no : Duress.Report := ⟨3, 0, 3650, 9, false, true⟩
    let of := Duress.coveredFrom 5 20 2 []
    of [yes, too] = true ∧ of [yes, yes] = false ∧ of [yes, { too with live := false }] = false ∧
      of [yes, too, no] = false ∧ of [no, yes, too] = false ∧
      of [{ no with live := false }, yes, too] = true ∧
      of [{ no with received := 4 }, yes, too] = true := by decide

/-- **INV-023 On a duress track the principal's key alone stops nothing, and a stop needs its
friends.** The action is stopped exactly when the principal's key asked for it and as many distinct
listed friends as the rule names said they spoke with the principal, in any order; the friends are
distinct and each of them spoke. And when nothing came but the principal's own words, whatever that key
signed, the action is neither stopped nor paused over them: it ends with its effect. -/
theorem inv023_a_stop_under_duress_needs_its_friends (threshold : Nat) (log : List Duress.Word) :
    (Duress.stopped threshold false [] log = true ↔
      Duress.Word.stop ∈ log ∧ threshold ≤ (Duress.friends [] log).length) ∧
    (Duress.friends [] log).Nodup ∧
      (∀ f ∈ Duress.friends [] log, Duress.Word.spoke f ∈ log) ∧
    ∀ listed : List Nat, 0 < threshold → threshold ≤ listed.length →
      (∀ w ∈ log, w = .stop ∨ w = .other) → Duress.ending threshold listed log = .given := by
  obtain ⟨hd, hm⟩ := Duress.friends_distinct log [] List.nodup_nil
  refine ⟨by simp [Duress.stopped_iff], hd, fun f hf => ?_, fun listed h0 hl hw => ?_⟩
  · exact (hm f hf).resolve_left (List.not_mem_nil)
  · have hnone := Duress.friends_of_none log hw
    have hstop : Duress.stopped threshold false [] log = false := by
      rw [← Bool.not_eq_true, Duress.stopped_iff, hnone]
      simp only [List.length_nil, Nat.le_zero]
      exact fun h => Nat.ne_of_gt h0 h.2
    have hcame : Duress.came log = [] := by
      unfold Duress.came
      apply Duress.friends_of_none
      intro w hm
      obtain ⟨x, hx, rfl⟩ := List.mem_map.mp hm
      rcases hw x hx with rfl | rfl
      · exact .inl rfl
      · exact .inr rfl
    have hleft : listed.filter (fun f => !log.contains (.gaveUp f)) = listed := by
      rw [List.filter_eq_self]
      intro f _
      rw [Bool.not_eq_true', ← Bool.not_eq_true, List.contains_iff_mem]
      intro hg
      rcases hw _ hg with h | h <;> cases h
    have h1 : ¬ listed.length < threshold := Nat.not_lt.mpr hl
    have h2 : ¬ threshold ≤ 0 := Nat.not_le.mpr h0
    unfold Duress.ending
    simp only [hstop, hcame, hleft, h1, h2, List.length_nil, decide_false, Bool.or_false,
      Bool.and_false, Bool.false_eq_true, ite_false]

/-- INV-023 is not vacuous: a stop and two friends stop it in either order; one friend twice, or two
friends with nobody asking, do not. A friend who gave up their own key, or two whose words nothing
covers, leave a wish to stop undecided. -/
example :
    let of := Duress.ending 2 [1, 2]
    of [.stop, .spoke 1, .spoke 2] = .stopped ∧ of [.spoke 1, .other, .spoke 2, .stop] = .stopped ∧
      of [.stop, .stop, .spoke 1, .spoke 1] = .given ∧ of [.spoke 1, .spoke 2] = .given ∧
      of [.stop, .gaveUp 2] = .undecided ∧ of [.gaveUp 2] = .given ∧
      of [.stop, .unsure 1, .unsure 2] = .undecided := by decide

end GrandFinale
