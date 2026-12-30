/-!
# The rules connectors share

A connector's `rules.rhai` adds up checks of `modules/connectors/shared/rules.rhai`. This file models
each of those checks and proves exactly when it finds nothing. `Connectors.lean`, which
`cargo xtask gen` writes from every connector's own rules, puts them together.

A text is its list of characters. What counts as white space is a parameter (`ws`), so the theorems
hold for every notion of it; Rhai uses Unicode's. A finding is its code: the setting it is about is
not modelled. The model is written by hand beside the Rhai source; every case of a connector's
`config.toml` is run by both, by the crate's tests on the real rules and by `decide` here.
`crates/gf-connect/tests/shared_rules.rs` holds the real checks to the theorems below on random input.
-/

namespace GrandFinale.Rules

abbrev Text := List Char

/-- What a shared check may refuse, under the names of `shared/config.toml`. -/
inductive Code where
  | channel_twice
  | shared_address
  | same_reference
  | prefix_blank
  | prefix_long
  | attester_twice
  | source_name
  | resource_name
  | one_successor
  deriving DecidableEq, Repr

/-- Whether a value stands in the list twice. -/
def repeats : List Text → Bool
  | [] => false
  | x :: xs => xs.contains x || repeats xs

/-- No value repeats exactly when all of them differ. -/
theorem repeats_eq_false (l : List Text) : repeats l = false ↔ l.Nodup := by
  induction l with
  | nil => simp [repeats]
  | cons x xs ih => simp [repeats, ih]

/-- What every connector is asked: no channel twice, no two people at one address. -/
def common (channels addresses : List Text) : List Code :=
  (if repeats channels then [.channel_twice] else []) ++
    (if repeats addresses then [.shared_address] else [])

theorem common_accepts (channels addresses : List Text) :
    common channels addresses = [] ↔ channels.Nodup ∧ addresses.Nodup := by
  simp [common, ← repeats_eq_false]

/-- Two settings do not name one secret. -/
def distinct (a b : Text) : List Code :=
  if a ≠ [] ∧ a = b then [.same_reference] else []

theorem distinct_accepts (a b : Text) : distinct a b = [] ↔ (a = [] ∨ a ≠ b) := by
  by_cases h : a = [] <;> simp [distinct, h]

/-- A text without the white space at its two ends. -/
def trim (ws : Char → Bool) (t : Text) : Text :=
  ((t.dropWhile ws).reverse.dropWhile ws).reverse

/-- Words put before a message: not only spaces, and at most 40 characters. -/
def worded (ws : Char → Bool) (words : Text) : List Code :=
  if words ≠ [] ∧ trim ws words = [] then [.prefix_blank]
  else if 40 < words.length then [.prefix_long]
  else []

theorem worded_accepts (ws : Char → Bool) (words : Text) :
    worded ws words = [] ↔ (words = [] ∨ trim ws words ≠ []) ∧ words.length ≤ 40 := by
  by_cases h : words = []
  · simp [worded, h]
  · by_cases t : trim ws words = [] <;> simp [worded, h, t]

/-- The parts of a text between the separators. -/
def split (sep : Char) : Text → List Text
  | [] => [[]]
  | c :: cs =>
    if c = sep then [] :: split sep cs
    else match split sep cs with
      | [] => [[c]]
      | word :: words => (c :: word) :: words

/-- The people a comma-separated list names. -/
def people (ws : Char → Bool) (names : Text) : List Text :=
  (split ',' names).map (trim ws)

/-- Nobody is named twice, so one person counts once. -/
def attesters (ws : Char → Bool) (names : Text) : List Code :=
  if repeats (people ws names) then [.attester_twice] else []

theorem attesters_accepts (ws : Char → Bool) (names : Text) :
    attesters ws names = [] ↔ (people ws names).Nodup := by
  simp [attesters, ← repeats_eq_false]

/-- The characters a source's name is written with. -/
def plain (c : Char) : Bool :=
  "abcdefghijklmnopqrstuvwxyz0123456789.-".toList.contains c

/-- The name of a source of events. -/
def source (name : Text) : List Code :=
  if name.all plain then [] else [.source_name]

theorem source_accepts (name : Text) : source name = [] ↔ ∀ c ∈ name, plain c = true := by
  simp [source]

/-- What the id of a resource begins with. -/
def opens (c : Char) : Bool :=
  "abcdefghijklmnopqrstuvwxyz".toList.contains c

/-- What the id of a resource goes on with. -/
def follows (c : Char) : Bool :=
  "abcdefghijklmnopqrstuvwxyz0123456789._-".toList.contains c

/-- The id a plan names a resource by. An empty one names nothing. -/
def named (resource : Text) : List Code :=
  if resource ≠ [] ∧ resource.length ≤ 64 ∧ resource.head?.all opens = true ∧
      resource.tail.all follows = true
  then [] else [.resource_name]

theorem named_accepts (resource : Text) :
    named resource = [] ↔ resource ≠ [] ∧ resource.length ≤ 64 ∧ (∀ c ∈ resource.head?, opens c = true) ∧
      ∀ c ∈ resource.tail, follows c = true := by
  cases resource <;> simp [named]

/-- An ownership has one next owner: the binding gives an address for one person at most. -/
def one_successor (addresses : List Text) : List Code :=
  if 1 < addresses.length then [.one_successor] else []

theorem one_successor_accepts (addresses : List Text) :
    one_successor addresses = [] ↔ addresses.length ≤ 1 := by
  simp [one_successor]

end GrandFinale.Rules
