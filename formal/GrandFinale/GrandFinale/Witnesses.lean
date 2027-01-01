import GrandFinale.Invariants
import GrandFinale.Fixture
import GrandFinale.Effects

/-!
# Witnesses: no invariant is vacuous

For each theorem in `GrandFinale.Invariants`, an `example` on the concrete plan and logs of
`GrandFinale.Fixture` shows that its hypotheses can hold together, or that the outcome it
constrains is reachable. Every computation is checked by the kernel (`decide`), never by
`native_decide`.
-/

namespace GrandFinale.Witnesses

open GrandFinale GrandFinale.Fixture

/-- The silent-release run ends with the simulated release at the end of the hold. -/
theorem fixture_effected : (runCycle cfg 0 0 9 (St.init 1 0 [])).1 = .effected 220 := by decide

theorem fixture_run : ∃ s', runCycle cfg 0 0 9 (St.init 1 0 []) = (.effected 220, s') :=
  ⟨(runCycle cfg 0 0 9 (St.init 1 0 [])).2, by rw [← fixture_effected]⟩

/-! ### INV-001: the hypothesis (a cycle that effects) holds on the fixture. -/

example : ∃ s', runCycle cfg 0 0 9 (St.init 1 0 []) = (.effected 220, s') := fixture_run

example : ∃ s' : St, ∃ n eff coord hold agreed r, cfg.plan.node? s'.node = some n ∧
    n.spec = .action eff coord hold ∧ r < coord.rounds ∧ (220 : Instant) = agreed + hold := by
  obtain ⟨s', h⟩ := fixture_run
  obtain ⟨-, -, -, n, eff, coord, hold, agreed, r, hn, hsp, hr, -, hhe, -⟩ :=
    inv001_no_effect_without_authorization h
  exact ⟨s', n, eff, coord, hold, agreed, r, hn, hsp, hr, hhe⟩

/-! ### INV-002: thresholds are positive, and a log with verified silence but no attestation
satisfies the silence hypothesis; that run pauses. -/

theorem fixture_quorumPositive : QuorumPositive plan := by
  intro n hn att thr raise hsp
  simp only [plan, nodes, List.mem_cons, List.mem_nil_iff, or_false] at hn
  rcases hn with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> simp at hsp
  obtain ⟨-, rfl, -⟩ := hsp
  decide

example : QuorumPositive (cfgAt logSilent 300).plan ∧ ∀ f, ¬ ValidNoContact (cfgAt logSilent 300) 0 f := by
  refine ⟨fixture_quorumPositive, ?_⟩
  intro f hf
  obtain ⟨e, he, n, b, x, s, v, hev, -⟩ := hf
  simp only [cfgAt, logSilent, List.mem_cons, List.mem_nil_iff, or_false] at he
  rcases he with rfl | rfl <;> simp at hev

example : (runCycle (cfgAt logSilent 300) 0 0 9 (St.init 1 0 [])).1 = .paused 8 := by decide

/-! ### INV-003: windows are positive, a log whose only report has unknown completeness has no
verified report, the channel is not healthy, and the window's `unknown` pauses (no edge). -/

theorem fixture_windowsPositive : WindowsPositive plan := by
  intro n hn c d req mh hsp
  simp only [plan, nodes, List.mem_cons, List.mem_nil_iff, or_false] at hn
  rcases hn with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> simp at hsp
  obtain ⟨-, rfl, -, rfl⟩ := hsp
  decide

example : WindowsPositive (cfgAt logIncomplete 300).plan ∧ ¬ VerifiedReport (cfgAt logIncomplete 300) := by
  refine ⟨fixture_windowsPositive, ?_⟩
  intro hv
  obtain ⟨e, he, c, f, x, hev⟩ := hv
  simp only [cfgAt, logIncomplete, log, List.drop, List.cons_append, List.nil_append,
    List.mem_cons, List.mem_nil_iff, or_false] at he
  rcases he with rfl | rfl | rfl | rfl <;> simp at hev

example : healthy 20 0 100 logIncomplete = false := by decide

example : (runCycle (cfgAt logIncomplete 300) 0 0 9 (St.init 1 0 [])).1 = .paused 3 := by decide

/-! A report that promised the whole window when it opened vouches for none of it: the window waits
for a true one, and pauses when none has come. A stand-down in that time ends the cycle. -/

example : healthy 20 0 100 logPromise = false := by decide

example : (runCycle (cfgAt logPromise 300) 0 0 9 (St.init 1 0 [])).1 = .pending 3 3700 := by decide

example : (runCycle (cfgAt logPromise 3700) 0 0 9 (St.init 1 0 [])).1 = .paused 3 := by decide

example : (runCycle (cfgAt (logPromise ++ [cancelAt 250]) 3700) 0 0 9 (St.init 1 0 [])).1 =
    .cancelled 250 := by decide

/-! An outage in the window that is reported only later: while the friends are asked, while the
coordinators agree, in the hold and at its very end it pauses the cycle at the step it stands at;
after the effect it changes nothing, and an outage after the window says nothing about it. A stand-down
that came first still cancels. -/

/-- Channel 20 was down during the window [0, 100), reported at `t`. -/
def outageAt (t : Instant) : Entry := ⟨9, t, .channelHealth 20 (some 40) (some 50) .down false⟩

example : (runCycle (cfgAt (log.take 2 ++ [outageAt 155] ++ log.drop 2) 300) 0 0 9 (St.init 1 0 [])).1 =
    .paused 4 := by decide
example : (runCycle (cfgAt (log.take 3 ++ [outageAt 205] ++ log.drop 3) 300) 0 0 9 (St.init 1 0 [])).1 =
    .paused 6 := by decide
example : (runCycle (cfgAt (log ++ [outageAt 215]) 300) 0 0 9 (St.init 1 0 [])).1 = .paused 6 := by decide
example : (runCycle (cfgAt (log ++ [outageAt 220]) 300) 0 0 9 (St.init 1 0 [])).1 = .paused 6 := by decide
example : (runCycle (cfgAt (log ++ [outageAt 221]) 300) 0 0 9 (St.init 1 0 [])).1 = .effected 220 := by
  decide
example : (runCycle (cfgAt (log ++ [⟨9, 215, .channelHealth 20 (some 100) (some 120) .down false⟩]) 300)
    0 0 9 (St.init 1 0 [])).1 = .effected 220 := by decide
example : (runCycle (cfgAt (log ++ [cancelAt 212, outageAt 215]) 300) 0 0 9 (St.init 1 0 [])).1 =
    .cancelled 212 := by decide
example : (runCycle (cfgAt (log ++ [outageAt 212, cancelAt 215]) 300) 0 0 9 (St.init 1 0 [])).1 =
    .paused 6 := by decide

/-! The silence of a missed cycle before this one, over [-200, -100): while nothing contradicts it the
cycle goes on; a report that arrived between the cycles pauses it when its own window ends unanswered,
and one received in the hold pauses it there. -/

/-- The window of the missed cycle before. -/
def missedBefore : List Vouched := [⟨3, -200, -100, [20], 1⟩]

/-- Channel 20 was down in the window of the missed cycle, reported at `t`. -/
def oldOutageAt (t : Instant) : Entry := ⟨9, t, .channelHealth 20 (some (-160)) (some (-150)) .down false⟩

example : (runCycle cfg 1 1 9 (St.init 1 0 [] missedBefore)).1 =
    (runCycle cfg 1 1 9 (St.init 1 0 [])).1 := by decide
example : (runCycle (cfgAt (log ++ [oldOutageAt 215]) 300) 0 1 9 (St.init 1 0 [])).1 = .effected 220 := by
  decide
example : (runCycle cfg 0 1 9 (St.init 1 0 [] missedBefore)).1 = .effected 220 := by decide
example : (runCycle (cfgAt ([oldOutageAt (-50)] ++ log) 300) 0 1 9 (St.init 1 0 [] missedBefore)).1 =
    .paused 3 := by decide
example : (runCycle (cfgAt (log ++ [oldOutageAt 215]) 300) 0 1 9 (St.init 1 0 [] missedBefore)).1 =
    .paused 6 := by decide

/-! ### INV-004: a verification function satisfying `Crypto.Binding` under which a cancel for
another digest and an acknowledgment for another digest verify; an injective nonce hash. -/

/-- Accepts signature 1 only over a cancel for digest 7, and signature 2 only over one ack for
digest 7. -/
def bcrypto : Crypto :=
  ⟨fun _ st sig => (sig == 1 && st == .cancel 7 0) || (sig == 2 && st == .ack 7 0 6 0 3 250 13 .proceed),
   fun _ => 0, fun _ _ _ _ => false⟩

theorem bcrypto_binding : bcrypto.Binding := by
  intro pk s1 s2 sig h1 h2
  simp only [bcrypto, Bool.or_eq_true, Bool.and_eq_true, beq_iff_eq] at h1 h2
  rcases h1 with ⟨rfl, rfl⟩ | ⟨rfl, rfl⟩ <;> rcases h2 with ⟨h, rfl⟩ | ⟨h, rfl⟩ <;> simp_all

example : bcrypto.Binding ∧ bcrypto.verify 100 (.cancel 7 0) 1 = true ∧ (7 ≠ (99 : Nat) ∨ 0 ≠ 0) ∧
    bcrypto.verify 113 (.ack 7 0 6 0 3 250 13 .proceed) 2 = true :=
  ⟨bcrypto_binding, by decide, Or.inl (by decide), by decide⟩

/-- An injective pairing of naturals. -/
def npair (a b : Nat) : Nat := 2 ^ a * (2 * b + 1)

theorem npair_zero (b : Nat) : npair 0 b = 2 * b + 1 := by simp [npair]

theorem npair_succ (a b : Nat) : npair (a + 1) b = 2 * npair a b := by
  unfold npair
  rw [Nat.pow_succ, Nat.mul_comm (2 ^ a) 2, Nat.mul_assoc]

theorem npair_inj : ∀ a b c d, npair a b = npair c d → a = c ∧ b = d := by
  intro a
  induction a with
  | zero =>
    intro b c d h
    cases c with
    | zero => rw [npair_zero, npair_zero] at h; omega
    | succ c => rw [npair_zero, npair_succ] at h; omega
  | succ a ih =>
    intro b c d h
    cases c with
    | zero => rw [npair_zero, npair_succ] at h; omega
    | succ c =>
      rw [npair_succ, npair_succ] at h
      obtain ⟨h1, h2⟩ := ih b c d (by omega)
      exact ⟨by omega, h2⟩

/-- An optional id as a natural. -/
def optNat : Option Nat → Nat
  | none => 0
  | some x => x + 1

theorem optNat_inj : ∀ p q, optNat p = optNat q → p = q := by
  intro p q h
  cases p <;> cases q <;> simp_all [optNat]

/-- An injective nonce derivation. -/
def ihash : Hashes := ⟨fun d k n p => npair d (npair k (npair n (optNat p))), fun _ _ _ _ => 0⟩

theorem ihash_injective : NonceInjective ihash := by
  intro d k n p d' k' n' p' h
  obtain ⟨h1, h2⟩ := npair_inj _ _ _ _ h
  obtain ⟨h3, h4⟩ := npair_inj _ _ _ _ h2
  obtain ⟨h5, h6⟩ := npair_inj _ _ _ _ h4
  exact ⟨h1, h3, h5, optNat_inj _ _ h6⟩

example : NonceInjective ihash ∧ ((7 : Digest) ≠ 99 ∨ (1 : Nat) ≠ 0) := ⟨ihash_injective, Or.inl (by decide)⟩

/-- The engine's order on the fixture: a replay for cycle 1 is refused as `wrong_cycle`. -/
example : responseCheck cfg 0 ⟨5, 40, [20], 100, []⟩ 100 (.response 20 1 5 40 10 100 1) =
    .error .wrongCycle := by rfl

/-! ### INV-005: accepted proofs exist, so the identity conclusions are not vacuous. -/

example : checkResponse cfg 0 ⟨5, 40, [20], 100, []⟩ 100 (.response 20 0 5 40 10 100 1) = true := by
  decide
example : attestOk cfg 0 [11, 12] 5 200 (.attestation 11 0 5 .noContact 0 200 1) = true := by decide
example : ackOk cfg coord (.ack 13 0 6 0 3 250 .proceed 1) = true := by decide

/-- The fixture with a passkey channel 21 that names the principal's own response key 14
(ADR 0020). -/
def keyedPlan : Plan :=
  { plan with
    verifiers := plan.verifiers ++ [⟨14, .principal, 114⟩]
    channels := plan.channels ++ [⟨21, .webauthn, some 14⟩] }

/-- The silent-release context over `keyedPlan`. -/
def keyedCfg : Cfg := { cfg with plan := keyedPlan }

/-- The named key answers on its own channel... -/
example : checkResponse keyedCfg 0 ⟨5, 40, [21], 100, []⟩ 100 (.response 21 0 5 40 14 100 1) = true := by
  decide
/-- ...the principal's Ed25519 key does not answer there... -/
example : responseCheck keyedCfg 0 ⟨5, 40, [21], 100, []⟩ 100 (.response 21 0 5 40 10 100 1) =
    .error .notPrincipal := by rfl
/-- ...and the named key does not answer on the principal's own channel. -/
example : responseCheck keyedCfg 0 ⟨5, 40, [20], 100, []⟩ 100 (.response 20 0 5 40 14 100 1) =
    .error .notPrincipal := by rfl

/-! ### INV-006: proofs that do not verify exist and are refused; a revoked key is refused. -/

example : crypto.verify 100 (.cancel 99 0) 2 = false ∧ cancelValid cfg 0 (.cancel 0 2) = some false := by
  decide
example : (crypto.revoking [113]).verify 113 (.ack 99 0 6 0 3 250 13 .proceed) 1 = false := by decide
/-- A passkey proof that does not verify is refused, and a revoked passkey proves nothing. -/
example : checkResponse keyedCfg 0 ⟨5, 40, [21], 100, []⟩ 100 (.response 21 0 5 40 14 100 2) = false := by
  decide
example : (crypto.revoking [114]).proves .webauthn 114 (.cancel 99 0) 1 = false := by decide

/-! ### INV-007: a log mixing attestations and acknowledgments. -/

example : scanRound cfg 0 6 coord 0 3 250 [] (log.filter (fun e => !e.ev.isAttestation)) [] =
    .agreed 210 := by decide

/-! ### INV-008: the fixture evaluates to an effect with three intents; without authorization it
produces none. -/

example : evaluate crypto pol hash (fun _ => 99) (fun _ => true) plan raw 300 =
    (.effected, (evaluate crypto pol hash (fun _ => 99) (fun _ => true) plan raw 300).2) ∧
    (evaluate crypto pol hash (fun _ => 99) (fun _ => true) plan raw 300).2.length = 3 := by
  decide

example : authValid crypto { plan with authorization := none } 99 = false ∧
    evaluate crypto pol hash (fun _ => 99) (fun _ => true) { plan with authorization := none } raw 300 =
      (.paused, []) := by decide

/-! ### INV-009: the fixture declares every effect recipient. -/

theorem fixture_recipientsDeclared : RecipientsDeclared plan := by
  intro n hn eff coord hold hsp r hr
  simp only [plan, nodes, List.mem_cons, List.mem_nil_iff, or_false] at hn
  rcases hn with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> simp at hsp
  obtain ⟨rfl, -, -⟩ := hsp
  simp [effectParts] at hr
  simp [hr, plan]

/-! ### INV-010: a grant set of private grants. -/

example : permits [⟨6, .private_⟩] 6 .private_ = true ∧ permits [⟨6, .private_⟩] 6 .public_ = false := by
  decide

/-! ### INV-011: agreement at 210, hold 10. A cancel received exactly at 220 (the tie) wins; one
received at 221 is too late and the release stands. -/

example : (runCycle (cfgAt (log ++ [cancelAt 220]) 300) 0 0 9 (St.init 1 0 [])).1 = .cancelled 220 := by
  decide
example : (runCycle (cfgAt (log ++ [cancelAt 221]) 300) 0 0 9 (St.init 1 0 [])).1 = .effected 220 := by
  decide
/-- Evaluated at the last second of the hold the effect is not given yet, and the deadline named is the
second after it; a cancel received in that last second is still in time. -/
example : (runCycle (cfgAt log 220) 0 0 9 (St.init 1 0 [])).1 = .pending 6 221 := by decide
example : (runCycle (cfgAt log 221) 0 0 9 (St.init 1 0 [])).1 = .effected 220 := by decide
example : (runCycle (cfgAt (log ++ [cancelAt 221]) 221) 0 0 9 (St.init 1 0 [])).1 = .effected 220 := by
  decide
/-- `quorum.unmet` never authorizes: one friend of two required. -/
example : (runCycle (cfgAt logOneFriend 300) 0 0 9 (St.init 1 0 [])).1 = .paused 8 := by decide

/-! ### INV-012: positive windows and an effecting run. -/

example : WindowsPositive cfg.plan ∧ ∃ s', runCycle cfg 0 0 9 (St.init 1 0 []) = (.effected 220, s') :=
  ⟨fixture_windowsPositive, fixture_run⟩

/-! ### INV-013: two intents with one effect id execute once. -/

/-- The fixture's release intent. -/
def releaseIntent : Intent := ⟨effectId 6, .release, 0, 6, 220, [30], some 31⟩

example : (applyIntents ⟨[], []⟩ [releaseIntent, releaseIntent]).2 = 1 := by decide
example : (⟨[], []⟩ : Ledger).WF := by simp [Ledger.WF]

/-! ### INV-014: ingest refuses a receive time earlier than the previous entry. -/

example : (ingest 300 [⟨0, some 10, .activity 1⟩, ⟨1, some 5, .activity 2⟩]).log.length = 1 := by
  decide

/-! A stand-down received twice is kept twice, so an early copy does not hide the one that arrives in
time; so is what a person signs for one cycle. Any other repeat is dropped. -/

example : (ingest 300 [⟨0, some 10, .cancel 1 7⟩, ⟨1, some 90, .cancel 1 7⟩]).log.length = 2 := by
  decide
example : (ingest 300 [⟨0, some 10, .activity 1⟩, ⟨1, some 90, .activity 1⟩]).log.length = 1 := by
  decide

/-- The principal's valid answer to the challenge of cycle 0. -/
def answer : Evidence := .response 20 0 5 40 10 100 1

/-- The same answer before the cycle opened at 0 and again in its window confirms the cycle. -/
example : (runCycle (cfgAt (ingest 300 [⟨0, some (-50), answer⟩, ⟨1, some 50, answer⟩]).log 300)
    0 0 9 (St.init 1 0 [])).1 = .completed .confirmed 50 := by decide

/-- The plan with two confirmations required, so that one answer does not close the window. -/
def needsTwo (l : List Entry) : Cfg :=
  { cfgAt l 300 with plan := { plan with nodes := nodes.map (fun n =>
      if n.id == 3 then ⟨3, .window 2 100 2 1⟩ else n) } }

/-- The answer at `t`, again while the friends are asked, and then the release as in `log`. -/
def answeredAt (t : Instant) : List Entry :=
  [⟨0, t, answer⟩, ⟨1, 100, .channelHealth 20 (some 0) (some 100) .healthy true⟩, ⟨2, 120, answer⟩,
   ⟨3, 150, .attestation 11 0 5 .noContact 0 200 1⟩, ⟨4, 160, .attestation 12 0 5 .noContact 0 200 1⟩,
   ⟨5, 210, .ack 13 0 6 0 5 250 .proceed 1⟩]

/-- A copy of the answer the window accepted stands nothing down: anyone who holds it could send it.
Where the window had read none, because the first came before the cycle, the same entry is the
principal's first word in the cycle, and it stands the cycle down. -/
example : (runCycle (needsTwo (answeredAt 50)) 0 0 9 (St.init 1 0 [])).1 = .effected 220 := by decide
example : (runCycle (needsTwo (answeredAt (-50))) 0 0 9 (St.init 1 0 [])).1 = .cancelled 120 := by
  decide

/-! ### INV-015: the fixture's document is declared and synthetic; the gate drops a secret on a
public connector and passes it once declassified. -/

theorem fixture_documents : DocumentsDeclaredSynthetic plan := by
  intro n hn d rs coord hold hsp
  simp only [plan, nodes, List.mem_cons, List.mem_nil_iff, or_false] at hn
  rcases hn with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> simp at hsp
  obtain ⟨⟨rfl, -⟩, -, -⟩ := hsp
  exact ⟨⟨31, true⟩, by simp [plan], rfl, rfl⟩

example : dispatch (fun _ => .secret) [] ⟨1, true⟩ [releaseIntent] = [] ∧
    dispatch (fun _ => .secret) [31] ⟨1, true⟩ [releaseIntent] = [releaseIntent] := by decide

/-! ### INV-019: the same plan and log with each effect of I0302 at the action. The cycle ends with it,
and the intent names its kind and its recipients. -/

/-- The fixture with another effect at its action. -/
def cfgWith (e : Effect) : Cfg :=
  { cfg with plan := { plan with nodes := plan.nodes.map fun n =>
      if n.id = 6 then { n with spec := .action e coord 10 } else n } }

example : ∀ x ∈ [(Effect.grantAccess 31 [30] .read 1, IntentKind.grantAccess, [30]),
      (.transferOwnership 31 [30] 1, .transferOwnership, [30]),
      (.changeState 31 .makePublic 1, .stateChange, [])],
    let r := runCycle (cfgWith x.1) 0 0 9 (St.init 1 0 [])
    r.1 = .effected 220 ∧ x.1.inPlan.delegation = true ∧
      (r.2.intents.getLast?.map fun i => (i.kind, i.recipients)) = some x.2 := by
  decide

end GrandFinale.Witnesses
