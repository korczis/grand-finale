/-!
# The contracts of Grand Finale, as a Lean model

This module models the data the engine reads: plans (`crates/gf-model/src/plan.rs`), evidence and
the statements evidence carries (`crates/gf-model/src/evidence.rs`), and signature verification
(`crates/gf-model/src/crypto.rs`).

Modelling choices, stated once:

* Identifiers (`String` ids in Rust) are natural numbers; equality is all the engine uses.
* Instants and spans are integer seconds, as in `crates/gf-model/src/time.rs` (`Instant = i64`).
  The engine compares instants it formats with `format_instant`, an injective rendering, so the
  model compares the instants themselves.
* A statement is GF-CJ1 canonical JSON in Rust (`crates/gf-model/src/canonical.rs`). Canonical
  encoding is injective, so the model keeps the statement as a structured value: two statements
  are equal exactly when every field is equal.
* Ed25519 and the response code are not implemented in the model. `Crypto` is any verification
  function; every theorem holds for all of them. Where a theorem needs the cryptographic
  assumption that a signature binds one statement, it takes `Crypto.Binding` as a hypothesis.
-/

namespace GrandFinale

/-- A virtual instant in seconds (`crates/gf-model/src/time.rs`, `Instant = i64`). -/
abbrev Instant := Int
/-- A span in seconds (`time.rs`, `parse_span`). -/
abbrev Span := Int
/-- One hour in seconds (`time.rs`, `HOUR`). -/
def HOUR : Int := 3600
/-- An identifier: a plan, verifier, channel, node, recipient or document id. -/
abbrev Ident := Nat
/-- A SHA-256 digest (GF-CJ1 of a plan, or a basis digest). -/
abbrev Digest := Nat
/-- An Ed25519 public key. -/
abbrev Key := Nat
/-- An Ed25519 signature or a response proof. -/
abbrev Sig := Nat

/-- `plan.rs`, `Role`. -/
inductive Role
  | principal | friend | coordinator
  deriving DecidableEq, Repr

/-- `evidence.rs`, `Observation`. -/
inductive Observation
  | contact | noContact
  deriving DecidableEq, Repr

/-- `evidence.rs`, `HealthStatus`. -/
inductive HealthStatus
  | healthy | degraded | down
  deriving DecidableEq, Repr

/-- `evidence.rs`, `Vote`. -/
inductive Vote
  | proceed | hold
  deriving DecidableEq, Repr

/-- `plan.rs`, `ResponseProof`. -/
inductive ResponseProof
  | code | signature
  deriving DecidableEq, Repr

/-- `plan.rs`, `CycleResult`: a cycle closes confirmed or missed. There is no value that asserts
a death: the vocabulary of the engine cannot say it. -/
inductive CycleResult
  | confirmed | missed
  deriving DecidableEq, Repr

/-- The statements a principal, a friend or a coordinator signs (`evidence.rs`:
`response_statement`, `attestation_statement`, `ack_statement`, `cancel_statement`,
`plan_statement`). Each names the plan digest and the cycle it answers. -/
inductive Statement
  | confirm (plan : Ident) (planDigest : Digest) (cycle : Nat) (purpose : Ident) (nonce : Nat)
      (channel : Ident) (verifier : Ident) (expiresAt : Instant)
  | attest (planDigest : Digest) (cycle : Nat) (nonce : Nat) (friend : Ident) (obs : Observation)
      (basis : Digest) (expiresAt : Instant)
  | ack (planDigest : Digest) (cycle : Nat) (action : Ident) (round : Nat) (pos : Nat)
      (deadline : Instant) (coordinator : Ident) (vote : Vote)
  | cancel (planDigest : Digest) (cycle : Nat)
  | plan (planId : Ident) (revision : Nat) (digest : Digest)
  deriving DecidableEq, Repr

/-- Signature verification and the response code (`crypto.rs`: `verify_statement`,
`response_code`), left abstract. -/
structure Crypto where
  /-- `verify_statement(public_key, statement, signature).is_ok()`. -/
  verify : Key → Statement → Sig → Bool
  /-- `response_code(statement)`: the code a code-carrying channel expects. -/
  code : Statement → Nat

/-- The cryptographic assumption of the model: under one key a signature verifies for at most one
statement (Ed25519 with strict verification over an injective canonical encoding). It is a
hypothesis of the theorems that need it, never an axiom. -/
def Crypto.Binding (c : Crypto) : Prop :=
  ∀ pk s₁ s₂ sig, c.verify pk s₁ sig = true → c.verify pk s₂ sig = true → s₁ = s₂

/-- `evidence.rs`, `Evidence`. Unparseable `from`/`to` instants of a health report are `none`. -/
inductive Evidence
  | response (channel : Ident) (cycle : Nat) (nonce : Nat) (purpose : Ident) (verifier : Ident)
      (expiresAt : Instant) (proof : Nat)
  | linkFetch (channel : Ident)
  | activity (source : Ident)
  | channelHealth (channel : Ident) (fromT : Option Instant) (toT : Option Instant)
      (status : HealthStatus) (complete : Bool)
  | attestation (friend : Ident) (cycle : Nat) (nonce : Nat) (obs : Observation) (basis : Digest)
      (expiresAt : Instant) (signature : Sig)
  | ack (coordinator : Ident) (cycle : Nat) (action : Ident) (round : Nat) (pos : Nat)
      (deadline : Instant) (vote : Vote) (signature : Sig)
  | cancel (cycle : Nat) (signature : Sig)
  | malformed (reason : Nat)
  deriving DecidableEq, Repr

/-- Is this evidence a friend's attestation? -/
def Evidence.isAttestation : Evidence → Bool
  | .attestation .. => true
  | _ => false

/-- Is this evidence a coordinator's acknowledgment? -/
def Evidence.isAck : Evidence → Bool
  | .ack .. => true
  | _ => false

/-- Is a repeat of this evidence kept in the log, and not dropped as a duplicate? A stand-down acts
once, and a channel health report says more when it is received later. What a person signs for one
cycle (`eval.rs`, `counted_by_a_step`) is counted by the step that reads it: an earlier copy may
have come where no step, or another one, read it. -/
def Evidence.mayRepeat : Evidence → Bool
  | .cancel .. => true
  | .channelHealth .. => true
  | .response .. => true
  | .attestation .. => true
  | .ack .. => true
  | _ => false

/-- `evidence.rs`, `LogEntry` as received: the receive time may fail to parse (`none`). -/
structure RawEntry where
  seq : Nat
  recv : Option Instant
  ev : Evidence
  deriving DecidableEq, Repr

/-- An ingested log entry (`eval.rs`, `Entry`): position, host receive time, evidence. -/
structure Entry where
  seq : Nat
  recv : Instant
  ev : Evidence
  deriving DecidableEq, Repr

/-- `plan.rs`, `Verifier`. -/
structure Verifier where
  id : Ident
  role : Role
  pk : Key
  deriving DecidableEq, Repr

/-- `plan.rs`, `Channel` (every carrier is simulated in this release). -/
structure Channel where
  id : Ident
  proof : ResponseProof
  deriving DecidableEq, Repr

/-- `plan.rs`, `Document`. -/
structure Document where
  id : Ident
  synthetic : Bool
  deriving DecidableEq, Repr

/-- `plan.rs`, `Effect`. -/
inductive Effect
  | release (document : Ident) (recipients : List Ident)
  | notify (recipients : List Ident)
  deriving DecidableEq, Repr

/-- `plan.rs`, `Coordination`. -/
structure Coordination where
  coordinators : List Ident
  threshold : Nat
  ackWindow : Span
  rounds : Nat
  deriving DecidableEq, Repr

/-- `plan.rs`, `NodeSpec`. A Rhai policy call is represented by a flag; what the policy answers
is the abstract `Policies` of the evaluator (`crates/gf-engine/src/policy.rs`). -/
inductive NodeSpec
  | schedule (every : Span) (first : Instant)
  | challenge (channels : List Ident) (purpose : Ident)
  | window (challenge : Ident) (duration : Span) (required : Nat) (minHealthy : Nat)
  | branch (routes : List Ident)
  | attestation (friends : List Ident) (duration : Span) (grace : Bool) (minGrace : Span)
      (maxGrace : Span) (contactThreshold : Nat)
  | quorum (attestation : Ident) (threshold : Nat) (raise : Bool)
  | action (effect : Effect) (coord : Coordination) (hold : Span)
  | pause
  | complete (result : CycleResult)
  deriving DecidableEq, Repr

/-- The node kinds (`plan.rs`, `NODE_KINDS`). -/
inductive Kind
  | schedule | challenge | window | branch | attestation | quorum | action | pause | complete
  deriving DecidableEq, Repr

/-- `NodeSpec::kind`. -/
def NodeSpec.kind : NodeSpec → Kind
  | .schedule .. => .schedule
  | .challenge .. => .challenge
  | .window .. => .window
  | .branch .. => .branch
  | .attestation .. => .attestation
  | .quorum .. => .quorum
  | .action .. => .action
  | .pause => .pause
  | .complete .. => .complete

/-- Node outcomes (`plan.rs`, `NODE_KINDS[*].outcomes` plus a branch's declared routes). -/
inductive Outcome
  | due | issued | confirmed | elapsed | unknown | contact | collected | met | unmet
  | route (r : Ident)
  deriving DecidableEq, Repr

/-- `plan.rs`, `Node` (the editor's `ui` is not modelled: it is outside the digest). -/
structure Node where
  id : Ident
  spec : NodeSpec
  deriving DecidableEq, Repr

/-- `plan.rs`, `Edge`. -/
structure Edge where
  src : Ident
  dst : Ident
  on : Outcome
  deriving DecidableEq, Repr

/-- `plan.rs`, `Authorization`. -/
structure Authorization where
  verifier : Ident
  digest : Digest
  signature : Sig
  deriving DecidableEq, Repr

/-- `plan.rs`, `Plan` (the fields the engine decides on). -/
structure Plan where
  id : Ident
  revision : Nat
  principal : Ident
  verifiers : List Verifier
  channels : List Channel
  recipients : List Ident
  documents : List Document
  nodes : List Node
  edges : List Edge
  authorization : Option Authorization
  deriving DecidableEq, Repr

/-- `Plan::node`. -/
def Plan.node? (p : Plan) (id : Ident) : Option Node := p.nodes.find? (fun n => n.id == id)
/-- `Plan::verifier`. -/
def Plan.verifier? (p : Plan) (id : Ident) : Option Verifier :=
  p.verifiers.find? (fun v => v.id == id)
/-- `Plan::channel`. -/
def Plan.channel? (p : Plan) (id : Ident) : Option Channel := p.channels.find? (fun c => c.id == id)
/-- `Plan::edge`: the edge taken from `n` on outcome `o`. -/
def Plan.edge? (p : Plan) (n : Ident) (o : Outcome) : Option Edge :=
  p.edges.find? (fun e => e.src == n && e.on == o)
/-- `Plan::schedule`. -/
def Plan.schedule? (p : Plan) : Option Node := p.nodes.find? (fun n => n.spec.kind == .schedule)

/-- A key-value lookup with the newest binding first (the model of the evaluator's `BTreeMap`s,
where an insert replaces). -/
def lk {β : Type} (a : Ident) : List (Ident × β) → Option β
  | [] => none
  | (k, v) :: rest => if k == a then some v else lk a rest

theorem lk_mem {β : Type} {a : Ident} {l : List (Ident × β)} {b : β} (h : lk a l = some b) :
    (a, b) ∈ l := by
  induction l with
  | nil => simp [lk] at h
  | cons p rest ih =>
    obtain ⟨k, v⟩ := p
    simp only [lk] at h
    split at h
    · rename_i hk
      simp at hk h
      subst hk; subst h
      exact List.mem_cons_self
    · exact List.mem_cons_of_mem _ (ih h)

/-- Remove duplicates (`BTreeSet` of keys in `eval.rs`). -/
def dedupNat : List Nat → List Nat
  | [] => []
  | a :: l => if (dedupNat l).contains a then dedupNat l else a :: dedupNat l

theorem mem_dedupNat (l : List Nat) : ∀ x, x ∈ dedupNat l ↔ x ∈ l := by
  induction l with
  | nil => simp [dedupNat]
  | cons a l ih =>
    intro x
    simp only [dedupNat]
    split
    · rename_i h
      rw [List.contains_iff_mem, ih] at h
      rw [ih, List.mem_cons]
      constructor
      · intro hx; exact Or.inr hx
      · intro hx
        rcases hx with rfl | hx
        · exact h
        · exact hx
    · simp [ih]

end GrandFinale
