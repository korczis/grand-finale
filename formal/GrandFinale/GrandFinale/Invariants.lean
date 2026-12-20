import GrandFinale.Run
import GrandFinale.Adapters
import GrandFinale.Extensions
import GrandFinale.Checks

/-!
# INV-001 .. INV-015

One theorem per invariant of `formal/invariants.toml`. Each doc comment names the Rust source it
models (file and fn) and says whether any part is a modelled extension rather than engine
behaviour. `GrandFinale.Witnesses` shows every hypothesis is satisfiable on a concrete plan and
log, and `GrandFinale.Audit` prints the axioms each theorem depends on.
-/

namespace GrandFinale

/-- **INV-001 No effect without authorization (runtime invariant R1).**
Models `crates/gf-engine/src/eval.rs`, fn `Ev::action` (R1 on the path taken, the coordination
rounds, `Ev::stop_among` over the hold), reached through fn `Ev::run_cycle`.

If a cycle ends with an effect, then the path it took passed a window by `elapsed` and a quorum
by `met` and took no `unknown` outcome; the node is an action; some round `r` among the plan's
rounds collected `threshold` distinct coordinators, each with an acknowledgment received inside
that round, signed with the coordinator's own key over the statement that binds the pinned plan
digest, the cycle, the action, the round, the evidence position and the deadline, voting
`proceed`; the effect happens exactly at the end of the hold after agreement, strictly before `now`, so
no entry still to come can be in time to stop it;
and no stand-down was received from the agreement to the end of the hold. -/
theorem inv001_no_effect_without_authorization {cfg : Cfg} {k m fuel : Nat} {sched : Ident}
    {opn he : Instant} {ints : List Intent} {vs : List Vouched} {s' : St}
    (h : runCycle cfg k m fuel (St.init sched opn ints vs) = (.effected he, s')) :
    (∃ w ∈ s'.path, w.kind = .window ∧ w.outcome = .elapsed) ∧
    (∃ q ∈ s'.path, q.kind = .quorum ∧ q.outcome = .met) ∧
    (∀ st ∈ s'.path, st.outcome ≠ .unknown) ∧
    ∃ n eff coord hold agreed r, cfg.plan.node? s'.node = some n ∧
      n.spec = .action eff coord hold ∧ r < coord.rounds ∧
      (∃ S : List Ident, S.Nodup ∧ coord.threshold ≤ S.length ∧ ∀ c ∈ S, ∃ e ∈ cfg.log,
        s'.t + coord.ackWindow * r ≤ e.recv ∧
        e.recv < s'.t + coord.ackWindow * r + coord.ackWindow ∧
        GoodAck cfg k s'.node coord r (positionAt cfg.rawTimes (s'.t + coord.ackWindow * r))
          (s'.t + coord.ackWindow * r + coord.ackWindow) c e) ∧
      he = agreed + hold ∧ he < cfg.now ∧
      ∀ e ∈ cfg.log, agreed ≤ e.recv → e.recv ≤ he →
        standDown cfg k s'.challenges e ≠ some true := by
  obtain ⟨-, hr1, n, eff, coord, hold, agreed, r, hn, hsp, hrr, hfc, -, hhe, hnow⟩ :=
    runCycle_effected (inv_init cfg k sched opn ints vs) h
  obtain ⟨hw, hq, hu⟩ := r1_spec hr1
  obtain ⟨-, hlt, hscan⟩ := runRounds_agreed _ _ _ _ hrr
  obtain ⟨S, hnd, hth, hS⟩ := scanRound_agreed _ _ [] _ (fun e he => he) List.nodup_nil
    (by simp) hscan
  refine ⟨hw, hq, hu, n, eff, coord, hold, agreed, r, hn, hsp, by omega, ⟨S, hnd, hth, ?_⟩,
    hhe, hnow, ?_⟩
  · intro c hc
    obtain ⟨e, he, hg⟩ := hS c hc
    obtain ⟨hl, h1, h2⟩ := entriesIn_mem.mp he
    exact ⟨e, hl, h1, h2, hg⟩
  · intro e he h1 h2
    apply findCancel_none _ hfc e
    rw [entriesInIncl_mem]
    exact ⟨he, h1, by rw [← hhe]; exact h2⟩

/-- **INV-002 A missed check-in never yields a death assertion.**
Models `crates/gf-engine/src/eval.rs`, fn `Ev::run_cycle` (window, attestation and quorum nodes)
and fn `Ev::action` (R1).

The engine's vocabulary has no death assertion: a cycle ends `pending`, `completed` (confirmed
or missed), `cancelled`, `paused` or `effected` (`End`, `CycleResult`, `Status`), so a missed
check-in is a workflow state by construction. The theorem proves the operational content: when
no friend sent a valid no-contact attestation for the cycle, the cycle never ends with an effect,
however long the principal stays silent. Hypothesis: every quorum threshold is at least 1
(`crates/gf-model/src/validate.rs`, fn `validate`, `bad_threshold`). -/
theorem inv002_missed_checkin_never_asserts_death {cfg : Cfg} {k m fuel : Nat} {sched : Ident}
    {opn he : Instant} {ints : List Intent} {vs : List Vouched} {s' : St} (hq : QuorumPositive cfg.plan)
    (hsilent : ∀ f, ¬ ValidNoContact cfg k f) :
    runCycle cfg k m fuel (St.init sched opn ints vs) ≠ (.effected he, s') := by
  intro h
  obtain ⟨hinv, hr1, -⟩ := runCycle_effected (inv_init cfg k sched opn ints vs) h
  obtain ⟨-, ⟨q, hqm, hk, ho⟩, -⟩ := r1_spec hr1
  obtain ⟨f, hf⟩ := quorumMet_valid hq ((hinv.1.path q hqm).1 hk ho)
  exact hsilent f hf

/-- **INV-003 Unknown completeness never satisfies a verified-completeness predicate; unknown
pauses.** Models `crates/gf-engine/src/eval.rs`, fn `Observed` and the window branch of fn
`Ev::run_cycle`, with fn `Ev::action` (R1 refuses any path with `unknown`).

(1) One overlapping health report among the entries the decision reads that is not healthy, or whose
completeness is not established, makes the channel unverified for the window. (2) A channel is
verified only by a healthy and complete report received when the window was over, never by silence
and never by a report that promised the rest of it. (3) When no health
report in the log is healthy and complete, no cycle ends with an effect. (4) An effect stands on
silence that nothing contradicts: for every window the cycle passed by `elapsed`, as many channels as
that window needs are left of which every entry received by the moment of the effect says only that
they were healthy and seen completely. The same holds for every window of the missed cycles right
before it, whose silence the cycle inherits with the count of misses. So a report of an outage that comes
after the window decided, and leaves too few, rules the effect out (ADR 0017). Hypothesis of (3):
windows last a positive span and need at least one healthy channel (`validate.rs`, fn
`validate`: `span(duration, HOUR, ..)`, `bad_health_threshold`). -/
theorem inv003_unknown_completeness_pauses (cfg : Cfg) :
    (∀ (c : Ident) (a b : Instant) (seen : List Entry) (e : Entry) (f x : Instant) (st : HealthStatus)
      (complete : Bool), e ∈ seen →
      e.ev = .channelHealth c (some f) (some x) st complete → a < x → f < b →
      (st ≠ .healthy ∨ complete = false) → healthy c a b seen = false) ∧
    (∀ (c : Ident) (a b : Instant) (seen : List Entry), healthy c a b seen = true → a < b →
      ∃ e ∈ seen, ∃ f x, e.ev = .channelHealth c (some f) (some x) .healthy true ∧ b ≤ e.recv) ∧
    (WindowsPositive cfg.plan → ¬ VerifiedReport cfg →
      ∀ (k m fuel : Nat) (sched : Ident) (opn he : Instant) (ints : List Intent) (vs : List Vouched) (s' : St),
        runCycle cfg k m fuel (St.init sched opn ints vs) ≠ (.effected he, s')) ∧
    (∀ (k m fuel : Nat) (sched : Ident) (opn he : Instant) (ints : List Intent) (vs : List Vouched) (s' : St),
      runCycle cfg k m fuel (St.init sched opn ints vs) = (.effected he, s') →
      (∀ w ∈ s'.path, w.kind = .window → w.outcome = .elapsed →
        ∃ n c d req mh, cfg.plan.node? w.node = some n ∧ n.spec = .window c d req mh ∧
          ∃ a chs, Uncontradicted cfg he a (a + d) mh chs) ∧
      (∀ v ∈ vs, Uncontradicted cfg he v.a v.b v.need v.channels)) := by
  refine ⟨?_, ?_, ?_, fun _ _ _ _ _ _ _ _ _ h => runCycle_effected_silence h⟩
  · intro c a b seen e f x st complete he hev hx hf hbad
    exact healthy_false_of_unverified c a b seen e he hev hx hf hbad
  · intro c a b seen h hab
    exact healthy_report h hab
  · intro hw hnv k m fuel sched opn he ints vs s' h
    obtain ⟨hinv, hr1, -⟩ := runCycle_effected (inv_init cfg k sched opn ints vs) h
    obtain ⟨⟨w, hwm, hk, ho⟩, -, -⟩ := r1_spec hr1
    exact hnv (windowMet_verified hw ((hinv.1.path w hwm).2 hk ho))

/-- The nonce derivation is injective (`eval.rs`, fn `derive_nonce`: SHA-256 over the digest,
cycle, node and purpose). A cryptographic assumption, taken as a hypothesis where needed. -/
def NonceInjective (h : Hashes) : Prop :=
  ∀ d k n p d' k' n' p', h.nonce d k n p = h.nonce d' k' n' p' → d = d' ∧ k = k' ∧ n = n' ∧ p = p'

/-- **INV-004 Replay isolation (nonce, cycle, plan digest).**
Models `crates/gf-engine/src/eval.rs`: fn `Ev::cancel_valid`, fn `Ev::check_response` (its order
of refusals), fn `derive_nonce`, and the `sig` closure of fn `Ev::action`.

(1) A cancel whose signature was made for another plan digest or another cycle is never accepted
as a stand-down. (2) An acknowledgment whose signature was made for another plan digest is never
accepted. (3) A response on a challenged channel by the key that answers there (the principal's,
or the response key the channel names) for another cycle is refused as `wrong_cycle`, and one for
this cycle with another nonce as `wrong_nonce`, before any proof is read. (4) A response carrying a nonce derived for another plan digest or cycle never answers a
challenge issued in this cycle. (1), (2) assume `Crypto.Binding`; (4) assumes `NonceInjective`. -/
theorem inv004_replay_isolation (cfg : Cfg) (k : Nat) :
    (cfg.crypto.Binding → ∀ c sig v d' c', cfg.plan.verifier? cfg.plan.principal = some v →
      cfg.crypto.verify v.pk (.cancel d' c') sig = true → (d' ≠ cfg.digest ∨ c' ≠ k) →
      cancelValid cfg k (.cancel c sig) ≠ some true) ∧
    (cfg.crypto.Binding → ∀ coord c cyc act rd pos dl vote sig v d', cfg.plan.verifier? c = some v →
      cfg.crypto.verify v.pk (.ack d' cyc act rd pos dl c vote) sig = true → d' ≠ cfg.digest →
      ackOk cfg coord (.ack c cyc act rd pos dl vote sig) = false) ∧
    (∀ ch expires channel c nonce purpose exp proof, channel ∈ ch.channels → c ≠ k →
      responseCheck cfg k ch expires
        (.response channel c nonce purpose (cfg.plan.answering channel) exp proof) =
          .error .wrongCycle) ∧
    (∀ ch expires channel nonce purpose exp proof, channel ∈ ch.channels → nonce ≠ ch.nonce →
      responseCheck cfg k ch expires
        (.response channel k nonce purpose (cfg.plan.answering channel) exp proof) =
          .error .wrongNonce) ∧
    (NonceInjective cfg.hash → ∀ (s : St) node ch, CycleInv cfg k s → (node, ch) ∈ s.challenges →
      ∀ d' k' n' p' expires channel c purpose verifier exp proof, (d' ≠ cfg.digest ∨ k' ≠ k) →
      checkResponse cfg k ch expires
        (.response channel c (cfg.hash.nonce d' k' n' p') purpose verifier exp proof) = false) := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · intro hb c sig v d' c' hv hver hne hacc
    obtain ⟨rfl, v', hv', hver'⟩ := cancelValid_true hacc
    rw [hv] at hv'
    cases hv'
    have := hb _ _ _ _ hver hver'
    simp only [Statement.cancel.injEq] at this
    rcases hne with hne | hne
    · exact hne this.1
    · exact hne this.2
  · intro hb coord c cyc act rd pos dl vote sig v d' hv hver hne
    cases hok : ackOk cfg coord (.ack c cyc act rd pos dl vote sig) with
    | false => rfl
    | true =>
      obtain ⟨-, v', hv', hver'⟩ := ackOk_true hok
      rw [hv] at hv'
      cases hv'
      have := hb _ _ _ _ hver hver'
      simp only [Statement.ack.injEq] at this
      exact absurd this.1 hne
  · intro ch expires channel c nonce purpose exp proof h1 h3
    exact responseCheck_wrongCycle h1 h3
  · intro ch expires channel nonce purpose exp proof h1 h4
    exact responseCheck_wrongNonce h1 h4
  · intro hinj s node ch hinv hmem d' k' n' p' expires channel c purpose verifier exp proof hne
    cases hok : checkResponse cfg k ch expires
        (.response channel c (cfg.hash.nonce d' k' n' p') purpose verifier exp proof) with
    | false => rfl
    | true =>
      obtain ⟨-, -, -, hn, -⟩ := checkResponse_true hok
      rw [hinv.challenges node ch hmem] at hn
      obtain ⟨h1, h2, -⟩ := hinj _ _ _ _ _ _ _ _ hn
      rcases hne with hne | hne
      · exact absurd h1 hne
      · exact absurd h2 hne

/-- **INV-005 Identity binding.**
Models `crates/gf-engine/src/eval.rs`: fn `Ev::check_response` (`not_principal`, the proof
checked with the answering key, `crates/gf-model/src/proofs/mod.rs` fn `verify`), the `check`
closure of the attestation node in fn `Ev::run_cycle` (`not_registered_friend`, the friend's own
key) and the `sig` closure of fn `Ev::action` (`not_registered_coordinator`, the coordinator's own
key).

An accepted response names the key that answers on its channel: the principal's, unless the
channel names one of the principal's response keys (ADR 0020), so on a channel that names none it
names the principal. On every channel but a code channel it carries a proof that verifies under
that key. An accepted attestation is by a registered friend of the node and verifies under that
friend's key; an accepted acknowledgment is by a registered coordinator of the action and verifies
under that coordinator's key. That a named response key is the principal's own (its role) is the
validator's rule `response_key_role` (`crates/gf-model/src/validate.rs`), not modelled here. -/
theorem inv005_identity_binding (cfg : Cfg) (k : Nat) :
    (∀ ch expires channel c nonce purpose verifier exp proof,
      checkResponse cfg k ch expires (.response channel c nonce purpose verifier exp proof) = true →
      verifier = cfg.plan.answering channel ∧
      (∀ chan, cfg.plan.channel? channel = some chan → chan.verifier = none →
        verifier = cfg.plan.principal) ∧
      ∀ chan, cfg.plan.channel? channel = some chan → chan.proof ≠ .code →
        ∃ v, cfg.plan.verifier? verifier = some v ∧ cfg.crypto.proves chan.proof v.pk
          (.confirm cfg.plan.id cfg.digest k purpose nonce channel verifier exp) proof = true) ∧
    (∀ friends nonce ee f c n obs basis exp sig,
      attestOk cfg k friends nonce ee (.attestation f c n obs basis exp sig) = true →
      f ∈ friends ∧ ∃ v, cfg.plan.verifier? f = some v ∧
        cfg.crypto.verify v.pk (.attest cfg.digest k n f obs basis exp) sig = true) ∧
    (∀ coord c cyc act rd pos dl vote sig,
      ackOk cfg coord (.ack c cyc act rd pos dl vote sig) = true →
      c ∈ coord.coordinators ∧ ∃ v, cfg.plan.verifier? c = some v ∧
        cfg.crypto.verify v.pk (.ack cfg.digest cyc act rd pos dl c vote) sig = true) := by
  refine ⟨?_, ?_, ?_⟩
  · intro ch expires channel c nonce purpose verifier exp proof h
    obtain ⟨-, hv, -, -, -, -, chan, hchan, hp⟩ := checkResponse_true h
    refine ⟨hv, fun chan' hc' hnone => hv.trans (Plan.answering_principal hc' hnone), ?_⟩
    intro chan' hchan' hkey
    rw [hchan] at hchan'
    cases hchan'
    rcases hp with ⟨hc, -⟩ | ⟨-, hver⟩
    · exact absurd hc hkey
    · exact hver
  · intro friends nonce ee f c n obs basis exp sig h
    obtain ⟨hf, -, -, -, v, hv, hver⟩ := attestOk_true h
    exact ⟨hf, v, hv, hver⟩
  · intro coord c cyc act rd pos dl vote sig h
    exact ackOk_true h

/-- **INV-006 An invalid or revoked proof is never accepted.**
Models `crates/gf-engine/src/eval.rs`: fn `Ev::cancel_valid`, fn `Ev::check_response`, the
attestation `check` closure of fn `Ev::run_cycle` and the `sig` closure of fn `Ev::action`, all
over `crates/gf-model/src/crypto.rs`, fn `verify_statement`.

(1)-(4): a cancel, attestation or acknowledgment whose signature does not verify over the exact
statement the engine reconstructs is refused; so is a response whose proof (an Ed25519 signature,
or one of the person's own proofs of ADR 0020) does not verify over it, and a code-channel
response whose code differs from the statement's code. (5) **Modelled extension, not engine
behaviour**: the engine has no key revocation; with verification wrapped by `Crypto.revoking`,
every revoked key fails verification, for signatures and the person's own proofs alike, so by
(1)-(4) no proof under a revoked key is accepted. -/
theorem inv006_invalid_or_revoked_proof_rejected (cfg : Cfg) (k : Nat) :
    (∀ c sig v, cfg.plan.verifier? cfg.plan.principal = some v →
      cfg.crypto.verify v.pk (.cancel cfg.digest k) sig = false →
      cancelValid cfg k (.cancel c sig) ≠ some true) ∧
    (∀ friends nonce ee f c n obs basis exp sig v, cfg.plan.verifier? f = some v →
      cfg.crypto.verify v.pk (.attest cfg.digest k n f obs basis exp) sig = false →
      attestOk cfg k friends nonce ee (.attestation f c n obs basis exp sig) = false) ∧
    (∀ coord c cyc act rd pos dl vote sig v, cfg.plan.verifier? c = some v →
      cfg.crypto.verify v.pk (.ack cfg.digest cyc act rd pos dl c vote) sig = false →
      ackOk cfg coord (.ack c cyc act rd pos dl vote sig) = false) ∧
    (∀ ch expires channel c nonce purpose verifier exp proof chan,
      cfg.plan.channel? channel = some chan →
      (chan.proof ≠ .code → ∀ v, cfg.plan.verifier? verifier = some v →
        cfg.crypto.proves chan.proof v.pk
          (.confirm cfg.plan.id cfg.digest k purpose nonce channel verifier exp) proof = false) →
      (chan.proof = .code →
        proof ≠ cfg.crypto.code (.confirm cfg.plan.id cfg.digest k purpose nonce channel verifier exp)) →
      checkResponse cfg k ch expires (.response channel c nonce purpose verifier exp proof) = false) ∧
    (∀ (revoked : List Key) kind pk st sig, pk ∈ revoked →
      (cfg.crypto.revoking revoked).verify pk st sig = false ∧
        (cfg.crypto.revoking revoked).proves kind pk st sig = false) := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · intro c sig v hv hf hacc
    obtain ⟨rfl, v', hv', hver⟩ := cancelValid_true hacc
    rw [hv] at hv'; cases hv'
    rw [hf] at hver; cases hver
  · intro friends nonce ee f c n obs basis exp sig v hv hf
    cases hok : attestOk cfg k friends nonce ee (.attestation f c n obs basis exp sig) with
    | false => rfl
    | true =>
      obtain ⟨-, -, -, -, v', hv', hver⟩ := attestOk_true hok
      rw [hv] at hv'; cases hv'
      rw [hf] at hver; cases hver
  · intro coord c cyc act rd pos dl vote sig v hv hf
    cases hok : ackOk cfg coord (.ack c cyc act rd pos dl vote sig) with
    | false => rfl
    | true =>
      obtain ⟨-, v', hv', hver⟩ := ackOk_true hok
      rw [hv] at hv'; cases hv'
      rw [hf] at hver; cases hver
  · intro ch expires channel c nonce purpose verifier exp proof chan hchan hkey hcode
    cases hok : checkResponse cfg k ch expires
        (.response channel c nonce purpose verifier exp proof) with
    | false => rfl
    | true =>
      obtain ⟨-, -, -, -, -, -, chan', hchan', hp⟩ := checkResponse_true hok
      rw [hchan] at hchan'; cases hchan'
      rcases hp with ⟨hc, hpr⟩ | ⟨hk, v, hv, hver⟩
      · exact absurd hpr (hcode hc)
      · rw [hkey hk v hv] at hver; cases hver
  · intro revoked kind pk st sig h
    exact ⟨Crypto.revoking_refuses cfg.crypto revoked h st sig,
      Crypto.revoking_refuses_proof cfg.crypto revoked h kind st sig⟩

/-- **INV-007 Friend attestation is not node agreement.**
Models `crates/gf-engine/src/eval.rs`: the acknowledgment loop of fn `Ev::action` and the
attestation loop of fn `Ev::run_cycle`.

The coordination scan gives the same answer with every friend attestation removed from its
evidence, and the attestation scan gives the same answer with every coordinator acknowledgment
removed: no number of attestations can make coordinators agree, and no number of
acknowledgments can meet a friends' quorum. -/
theorem inv007_attestation_is_not_agreement (cfg : Cfg) (k : Nat) :
    (∀ node coord r pos dl chs (l : List Entry) (p : List Ident),
      scanRound cfg k node coord r pos dl chs (l.filter (fun e => !e.ev.isAttestation)) p =
      scanRound cfg k node coord r pos dl chs l p) ∧
    (∀ friends nonce ee ct chs (l : List Entry) seen res,
      scanAttest cfg k friends nonce ee ct chs (l.filter (fun e => !e.ev.isAck)) seen res =
      scanAttest cfg k friends nonce ee ct chs l seen res) :=
  ⟨fun node coord r pos dl chs l p => scanRound_ignores_attestations cfg k node coord r pos dl chs l p,
   fun friends nonce ee ct chs l seen res =>
     scanAttest_ignores_acks cfg k friends nonce ee ct chs l seen res⟩

/-- **INV-008 An active cycle keeps its pinned plan version.**
Models `crates/gf-engine/src/eval.rs`, fn `evaluate` / fn `evaluate_with` (the digest is computed
once from the plan being evaluated; an unauthorized revision pauses before any cycle) and fn
`effect_id`; the authorization check is `crates/gf-model/src/validate.rs`, fn `validate`.

A revision whose authorization does not verify for its own digest produces no intent at all, and
every intent an evaluation produces carries an effect id derived from the digest of the plan it
started with: a cycle cannot act under another version. -/
theorem inv008_cycle_keeps_pinned_plan {crypto : Crypto} {pol : Policies} {hash : Hashes}
    {digestOf : Plan → Digest} {valid : Plan → Bool} {p : Plan} {raw : List RawEntry}
    {now : Instant} {st : Status} {ints : List Intent}
    (h : evaluate crypto pol hash digestOf valid p raw now = (st, ints)) :
    (authValid crypto p (digestOf p) = false → ints = []) ∧
    ∀ i ∈ ints, i.effectId = effectId (hash.effect (digestOf p) i.cycle i.node i.kind) := by
  refine ⟨?_, ?_⟩
  · intro ha
    have := evaluate_unauthorized (pol := pol) (hash := hash) (valid := valid) (raw := raw)
      (now := now) ha
    rw [h] at this
    exact this
  · intro i hi
    exact (evaluate_intents h i hi).1

/-- `validate.rs`, fn `validate` (`unknown_recipient`): every recipient an effect names is a
recipient the plan declares. -/
def RecipientsDeclared (p : Plan) : Prop :=
  ∀ n ∈ p.nodes, ∀ eff coord hold, n.spec = .action eff coord hold →
    ∀ r ∈ (effectParts eff).2.1, r ∈ p.recipients

/-- **INV-009 Recipient authorization.**
Models `crates/gf-engine/src/eval.rs`, fn `Ev::action` (the intent names the effect's recipients)
and fn `Ev::run_cycle` (a challenge goes to the principal, an escalation notice to the node's
registered friends), with `crates/gf-model/src/validate.rs`, fn `validate` (`unknown_recipient`).

Every release or notify intent goes only to recipients the authorized plan declares; every
challenge goes only to the principal; every escalation notice only to the attestation node's
registered friends. -/
theorem inv009_recipient_authorization {crypto : Crypto} {pol : Policies} {hash : Hashes}
    {digestOf : Plan → Digest} {valid : Plan → Bool} {p : Plan} {raw : List RawEntry}
    {now : Instant} {st : Status} {ints : List Intent} (hp : RecipientsDeclared p)
    (h : evaluate crypto pol hash digestOf valid p raw now = (st, ints)) :
    ∀ i ∈ ints,
      ((i.kind = .release ∨ i.kind = .notify) → ∀ r ∈ i.recipients, r ∈ p.recipients) ∧
      (i.kind = .challenge → i.recipients = [p.principal]) ∧
      (i.kind = .escalationNotice → ∃ n fs d g lo hi ct, p.node? i.node = some n ∧
        n.spec = .attestation fs d g lo hi ct ∧ i.recipients = fs) := by
  intro i hi
  obtain ⟨-, hch, hesc, hact⟩ := evaluate_intents h i hi
  refine ⟨?_, fun hk => (hch hk).1, fun hk => (hesc hk).2⟩
  intro hk r hr
  obtain ⟨n, eff, coord, hold, hn, hsp, hparts⟩ := hact hk
  apply hp n (node?_mem hn) eff coord hold hsp r
  rw [hparts]
  exact hr

/-- **INV-010 Private-delivery authorization never implies public.**
**Modelled extension, not engine behaviour**: the engine has no delivery audience; every effect
it produces names its recipients (`crates/gf-model/src/plan.rs`, `Effect`), modelled as a private
audience. The extension types are `Audience`, `Grant` and `permits`.

A set of grants that are all private permits no public delivery; adding private grants never
changes whether a public delivery is permitted; and every intent the engine model produces is a
private (named-recipient) delivery. -/
theorem inv010_private_never_implies_public :
    (∀ (gs : List Grant) (node : Ident), (∀ g ∈ gs, g.audience = .private_) →
      permits gs node .public_ = false) ∧
    (∀ (gs ps : List Grant) (node : Ident), (∀ g ∈ ps, g.audience = .private_) →
      permits (gs ++ ps) node .public_ = permits gs node .public_) ∧
    (∀ i : Intent, i.audience = .private_) :=
  ⟨fun _ _ h => permits_public_private_only h, fun _ _ _ h => permits_append_private h,
   fun _ => rfl⟩

/-- The action ends without its effect: cancelled, or paused because a window's silence no longer
stands; and cancelled whenever the silence stands by the whole log. -/
def StandsDown (cfg : Cfg) (k : Nat) (s : St) (eff : Effect) (coord : Coordination) (hold : Span) :
    Prop :=
  ((∃ c, actionEval cfg k s eff coord hold = .stop (.cancelled c) s) ∨
    actionEval cfg k s eff coord hold = .stop (.paused s.node) s) ∧
  (allStand s.vouched cfg.log = true →
    ∃ c, actionEval cfg k s eff coord hold = .stop (.cancelled c) s)

/-- **INV-011 Cancel before the end of the hold wins; the linearization point is the end of the
hold.** Models `crates/gf-engine/src/eval.rs`, fn `Ev::action` and fn `Ev::stop_among` (an
inclusive end: a tie goes to the stand-down), with fn `Ev::stand_down` (a signed cancel, or a
valid late response to this cycle's challenge).

Once coordinators agree at `agreed` and R1 holds, any stand-down received in `[agreed, agreed +
hold]` makes the action end `cancelled`, or `paused` when an outage had left the silence unverified
before it, and never `effected`. While the silence stands by the whole log it ends `cancelled`. In
particular one received exactly at the end of the hold (the tie) wins, given a non-negative hold
(`validate.rs`: at least an hour). -/
theorem inv011_cancel_before_hold_end_wins (cfg : Cfg) (k : Nat) (s : St) (eff : Effect)
    (coord : Coordination) (hold : Span) (agreed : Instant) (r : Nat)
    (hr1 : r1 s.path = true)
    (hrr : runRounds cfg k s.node coord s.t s.challenges coord.rounds 0 = .agreed agreed r) :
    (∀ e ∈ cfg.log, agreed ≤ e.recv → e.recv ≤ agreed + hold →
      standDown cfg k s.challenges e = some true →
      StandsDown cfg k s eff coord hold) ∧
    (0 ≤ hold → ∀ e ∈ cfg.log, e.recv = agreed + hold →
      standDown cfg k s.challenges e = some true →
      StandsDown cfg k s eff coord hold) := by
  have key : ∀ e ∈ cfg.log, agreed ≤ e.recv → e.recv ≤ agreed + hold →
      standDown cfg k s.challenges e = some true →
      StandsDown cfg k s eff coord hold := by
    intro e he h1 h2 hs
    obtain ⟨c, hc⟩ := findCancel_some _ e (entriesInIncl_mem.mpr ⟨he, h1, h2⟩) hs
    have hin : ∀ x ∈ cfg.log.filter (fun e => decide (e.recv < agreed)) ++
        entriesInIncl cfg.log agreed (agreed + hold), x ∈ cfg.log := by
      intro x hx
      rcases List.mem_append.mp hx with hx | hx
      · exact (List.mem_filter.mp hx).1
      · exact (entriesInIncl_mem.mp hx).1
    cases hst : stopAmong cfg k s (cfg.log.filter (fun e => decide (e.recv < agreed)))
        (entriesInIncl cfg.log agreed (agreed + hold)) with
    | none => rw [(stopAmong_none _ _ hst).1] at hc; simp at hc
    | some end_ =>
      constructor
      · by_cases hb : allStand s.vouched (cfg.log.filter (fun e => decide (e.recv < agreed))) = true
        · rcases stopAmong_end _ _ _ hst with ⟨c', rfl⟩ | rfl
          · exact Or.inl ⟨c', by simp [actionEval, hr1, hrr, hb, hst]⟩
          · exact Or.inr (by simp [actionEval, hr1, hrr, hb, hst])
        · exact Or.inr (by simp [actionEval, hr1, hrr, hb])
      · intro hall
        have hb := allStand_sub (l := cfg.log.filter (fun e => decide (e.recv < agreed)))
          (fun x hx => (List.mem_filter.mp hx).1) hall
        obtain ⟨c', rfl⟩ := stopAmong_cancels _ _ _ hst hin hall
        exact ⟨c', by simp [actionEval, hr1, hrr, hb, hst]⟩
  refine ⟨key, ?_⟩
  intro hh e he heq hs
  refine key e he ?_ (by rw [heq]; exact Int.le_refl _) hs
  rw [heq]
  exact Int.le_add_of_nonneg_right hh

/-- **INV-012 Insufficient evidence never authorizes an irreversible effect.**
Models `crates/gf-engine/src/eval.rs`, fn `Ev::run_cycle` (window, attestation, quorum) and fn
`Ev::action` (R1), with fn `Observed`.

An effect needs all of: a health report in the log that is healthy and complete; a window on the
path whose silence counted because at least `minHealthy` channels were verified for a whole window
of its duration; and a quorum on the path met by at least its threshold of distinct friend keys,
each behind a valid no-contact attestation for the cycle (the coordinator half is INV-001). Lacking
any of them, the cycle never ends `effected`. Hypothesis: positive windows
(`validate.rs`, fn `validate`). -/
theorem inv012_insufficient_evidence_never_authorizes {cfg : Cfg} {k m fuel : Nat}
    {sched : Ident} {opn he : Instant} {ints : List Intent} {vs : List Vouched} {s' : St}
    (hw : WindowsPositive cfg.plan)
    (h : runCycle cfg k m fuel (St.init sched opn ints vs) = (.effected he, s')) :
    VerifiedReport cfg ∧ (∃ w ∈ s'.path, WindowMet cfg w.node) ∧
    (∃ q ∈ s'.path, QuorumMet cfg k q.node) := by
  obtain ⟨hinv, hr1, -⟩ := runCycle_effected (inv_init cfg k sched opn ints vs) h
  obtain ⟨⟨w, hwm, hwk, hwo⟩, ⟨q, hqm, hqk, hqo⟩, -⟩ := r1_spec hr1
  have hW := (hinv.1.path w hwm).2 hwk hwo
  exact ⟨windowMet_verified hw hW, ⟨w, hwm, hW⟩, ⟨q, hqm, (hinv.1.path q hqm).1 hqk hqo⟩⟩

/-- **INV-013 Idempotent effect intent.**
Models `crates/gf-engine/src/eval.rs`, fn `effect_id`, and `crates/gf-engine/src/adapters.rs`,
fn `OutboxSink::execute` and fn `apply_intents`.

Every effect id is `fx-` followed by exactly 16 lowercase hex digits; executing intents keeps the
ledger well-formed (no effect id twice in the outbox, every executed effect recorded); and applying
the same intents again executes nothing. -/
theorem inv013_idempotent_effect_intent :
    (∀ h : Nat, ∃ hex, effectId h = ['f', 'x', '-'] ++ hex ∧ hex.length = 16 ∧
      ∀ c ∈ hex, c ∈ hexAlphabet) ∧
    (∀ (is : List Intent) (lg : Ledger), lg.WF → (applyIntents lg is).1.WF) ∧
    (∀ (is : List Intent) (lg : Ledger),
      applyIntents (applyIntents lg is).1 is = ((applyIntents lg is).1, 0)) :=
  ⟨effectId_format, applyIntents_wf, applyIntents_idempotent⟩

/-- **INV-014 Well-formed state is preserved.**
Models `crates/gf-engine/src/eval.rs`, fn `evaluate_with`, the ingest loop (positions, monotonic
receive times, duplicates, future entries).

Each ingest step preserves well-formedness of the evidence state: every accepted entry was
received at or before `now`; accepted entries are in non-decreasing receive time with strictly
increasing positions and pairwise distinct evidence, aside from what `Evidence.mayRepeat` keeps; so
the log every decision reads is well-formed. A stand-down, a health report, an answer, an attestation
and an acknowledgment received in order are always kept, even when the same one came earlier: before
its cycle opened, or before the time it speaks about was over. Kept twice, they count once: see the
`_copy` theorems of `Checks.lean`. -/
theorem inv014_wellformed_state_preserved :
    (∀ (now : Instant) (st : IngestSt) (e : RawEntry), st.WF now → (ingestStep now st e).WF now) ∧
    (∀ (now : Instant) (raw : List RawEntry), (ingest now raw).WF now) ∧
    (∀ (now : Instant) (st : IngestSt) (e : RawEntry) (t : Instant), st.stopped = false →
      e.recv = some t → t ≤ now → e.seq = st.idx → before st.last t = false →
      e.ev.mayRepeat = true → (⟨e.seq, t, e.ev⟩ : Entry) ∈ (ingestStep now st e).log) :=
  ⟨ingestStep_wf, ingest_wf, ingestStep_keeps_repeat⟩

/-- `validate.rs`, fn `validate` (`unknown_document`, `real_document`): a released document is
declared by the plan and synthetic. -/
def DocumentsDeclaredSynthetic (p : Plan) : Prop :=
  ∀ n ∈ p.nodes, ∀ d rs coord hold, n.spec = .action (.release d rs) coord hold →
    ∃ doc ∈ p.documents, doc.id = d ∧ doc.synthetic = true

/-- **INV-015 A secret is never released through a public connector without declassification.**
Engine half, models `crates/gf-engine/src/eval.rs`, fn `Ev::action`, with
`crates/gf-model/src/validate.rs`, fn `validate` (`unknown_document`, `real_document`): every
document an intent names is a declared synthetic document, so this release has no real secret to
leak. Second half, **a modelled extension, not engine behaviour** (the engine has no
classification, connector audience or declassification): behind the `dispatch` gate, a document
classified secret reaches a public connector only if it was declassified. -/
theorem inv015_secret_needs_declassification {crypto : Crypto} {pol : Policies} {hash : Hashes}
    {digestOf : Plan → Digest} {valid : Plan → Bool} {p : Plan} {raw : List RawEntry}
    {now : Instant} {st : Status} {ints : List Intent} (hp : DocumentsDeclaredSynthetic p)
    (h : evaluate crypto pol hash digestOf valid p raw now = (st, ints)) :
    (∀ i ∈ ints, ∀ d, i.document = some d → ∃ doc ∈ p.documents, doc.id = d ∧ doc.synthetic = true) ∧
    (∀ (cls : Ident → Classification) (decl : List Ident) (c : Connector) (is : List Intent)
      (i : Intent) (d : Ident), i ∈ dispatch cls decl c is → c.isPublic = true →
      i.document = some d → cls d = .secret → d ∈ decl) := by
  refine ⟨?_, fun _ _ _ _ _ _ hi hpub hdoc hsec => dispatch_safe hi hpub hdoc hsec⟩
  intro i hi d hd
  obtain ⟨-, hch, hesc, hact⟩ := evaluate_intents h i hi
  cases hk : i.kind with
  | challenge => rw [(hch hk).2] at hd; cases hd
  | escalationNotice => rw [(hesc hk).1] at hd; cases hd
  | release =>
    obtain ⟨n, eff, coord, hold, hn, hsp, hparts⟩ := hact (Or.inl hk)
    cases eff with
    | release d' rs =>
      simp only [effectParts, Prod.mk.injEq] at hparts
      obtain ⟨-, -, hdoc⟩ := hparts
      rw [hd] at hdoc
      cases hdoc
      exact hp n (node?_mem hn) d rs coord hold hsp
    | notify rs =>
      simp only [effectParts, Prod.mk.injEq] at hparts
      rw [hk] at hparts
      cases hparts.1
  | notify =>
    obtain ⟨n, eff, coord, hold, hn, hsp, hparts⟩ := hact (Or.inr hk)
    cases eff with
    | release d' rs =>
      simp only [effectParts, Prod.mk.injEq] at hparts
      rw [hk] at hparts
      cases hparts.1
    | notify rs =>
      simp only [effectParts, Prod.mk.injEq] at hparts
      rw [hd] at hparts
      cases hparts.2.2

end GrandFinale
