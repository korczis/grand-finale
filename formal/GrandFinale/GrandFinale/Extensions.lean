import GrandFinale.Eval

/-!
# Modelled extensions

The engine has no notion of a delivery audience (private or public), document classification or
declassification. The invariants that need them (INV-010, INV-015) are stated over the minimal types
below. **These are modelled extensions, not engine behaviour**: they say what a future engine must
satisfy, and nothing here claims the engine does it today.

Key revocation (INV-006's second half) is the engine's since semantics 2 (`eval.rs`, `Ev::live`),
which reads it from the log. Here the revoked keys are given; `Duress.lean` has the rest.
-/

namespace GrandFinale

/-- A verification function that refuses every key in `revoked`, for Ed25519
signatures and the person's own proofs (ADR 0020) alike. -/
def Crypto.revoking (c : Crypto) (revoked : List Key) : Crypto :=
  ⟨fun pk st sig => !revoked.contains pk && c.verify pk st sig, c.code,
   fun kind pk st sig => !revoked.contains pk && c.answer kind pk st sig⟩

theorem Crypto.revoking_refuses (c : Crypto) (revoked : List Key) {pk : Key} (h : pk ∈ revoked)
    (st : Statement) (sig : Sig) : (c.revoking revoked).verify pk st sig = false := by
  have hc : revoked.contains pk = true := List.contains_iff_mem.mpr h
  simp only [Crypto.revoking, hc, Bool.not_true, Bool.false_and]

/-- A revoked key proves nothing, whatever the kind of proof. -/
theorem Crypto.revoking_refuses_proof (c : Crypto) (revoked : List Key) {pk : Key}
    (h : pk ∈ revoked) (kind : ResponseProof) (st : Statement) (sig : Sig) :
    (c.revoking revoked).proves kind pk st sig = false := by
  have hc : revoked.contains pk = true := List.contains_iff_mem.mpr h
  cases kind <;> simp only [Crypto.proves, Crypto.revoking, hc, Bool.not_true, Bool.false_and]

/-- Extension: who a delivery reaches. -/
inductive Audience
  | private_ | public_
  deriving DecidableEq, Repr

/-- Extension: an authorization to deliver an action node's effect to an audience. -/
structure Grant where
  effect : Ident
  audience : Audience
  deriving DecidableEq, Repr

/-- Extension: is a delivery of `node`'s effect to audience `a` granted? -/
def permits (gs : List Grant) (node : Ident) (a : Audience) : Bool :=
  gs.any (fun g => g.effect == node && g.audience == a)

/-- An effect that names its recipients (`plan.rs`, `Effect`) is private; a resource made public is for
everyone. -/
def Intent.audience (i : Intent) : Audience :=
  if i.kind = .stateChange then .public_ else .private_

theorem permits_public_private_only {gs : List Grant} {node : Ident}
    (h : ∀ g ∈ gs, g.audience = .private_) : permits gs node .public_ = false := by
  unfold permits
  rw [List.any_eq_false]
  intro g hg hc
  simp only [Bool.and_eq_true, beq_iff_eq] at hc
  rw [h g hg] at hc
  exact Audience.noConfusion hc.2

theorem permits_append_private {gs ps : List Grant} {node : Ident}
    (h : ∀ g ∈ ps, g.audience = .private_) :
    permits (gs ++ ps) node .public_ = permits gs node .public_ := by
  unfold permits
  rw [List.any_append]
  have := permits_public_private_only (node := node) h
  unfold permits at this
  rw [this, Bool.or_false]

/-- Extension: a document's classification. -/
inductive Classification
  | public_ | secret
  deriving DecidableEq, Repr

/-- Extension: a delivery connector, public (a website, a feed) or not. -/
structure Connector where
  id : Ident
  isPublic : Bool
  deriving DecidableEq, Repr

/-- Extension: a document may go through a connector when the connector is not public, the
document is public, or the document was declassified. -/
def mayRelease (cls : Ident → Classification) (declassified : List Ident) (c : Connector)
    (doc : Ident) : Bool :=
  !c.isPublic || cls doc == .public_ || declassified.contains doc

/-- Extension: the gate in front of a connector; intents naming no document pass. -/
def dispatch (cls : Ident → Classification) (declassified : List Ident) (c : Connector)
    (ints : List Intent) : List Intent :=
  ints.filter (fun i => match i.document with
    | none => true
    | some d => mayRelease cls declassified c d)

theorem dispatch_safe {cls : Ident → Classification} {decl : List Ident} {c : Connector}
    {ints : List Intent} {i : Intent} {d : Ident} (hi : i ∈ dispatch cls decl c ints)
    (hpub : c.isPublic = true) (hdoc : i.document = some d) (hsec : cls d = .secret) :
    d ∈ decl := by
  simp only [dispatch, List.mem_filter, hdoc, mayRelease, hpub, hsec] at hi
  simpa using hi.2

end GrandFinale
