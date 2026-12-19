import GrandFinale.Cycle

/-!
# The acceptance checks

What `checkResponse` (`Ev::check_response`), `cancelValid` (`Ev::cancel_valid`), `attestOk` and
`ackOk` (the attestation and acknowledgment checks of `Ev::run_cycle` and `Ev::action`) accept,
and what the scans ignore.
-/

namespace GrandFinale

/-- What an accepted response satisfies. -/
theorem checkResponse_true {cfg : Cfg} {k : Nat} {ch : ChallengeInfo} {expires : Instant}
    {channel : Ident} {c nonce : Nat} {purpose verifier : Ident} {exp : Instant} {proof : Nat}
    (h : checkResponse cfg k ch expires (.response channel c nonce purpose verifier exp proof) = true) :
    channel ∈ ch.channels ∧ verifier = cfg.plan.answering channel ∧ c = k ∧ nonce = ch.nonce ∧
    purpose = ch.purpose ∧ exp = expires ∧ ∃ chan, cfg.plan.channel? channel = some chan ∧
      ((chan.proof = .code ∧
          proof = cfg.crypto.code (.confirm cfg.plan.id cfg.digest k purpose nonce channel verifier exp)) ∨
       (chan.proof ≠ .code ∧ ∃ v, cfg.plan.verifier? verifier = some v ∧
          cfg.crypto.proves chan.proof v.pk
            (.confirm cfg.plan.id cfg.digest k purpose nonce channel verifier exp) proof = true)) := by
  by_cases h1 : channel ∈ ch.channels
  case neg => simp [checkResponse, responseCheck, h1] at h
  by_cases h2 : verifier = cfg.plan.answering channel
  case neg => simp [checkResponse, responseCheck, h1, h2] at h
  by_cases h3 : c = k
  case neg => simp [checkResponse, responseCheck, h1, h2, h3] at h
  by_cases h4 : nonce = ch.nonce
  case neg => simp [checkResponse, responseCheck, h1, h2, h3, h4] at h
  by_cases h5 : purpose = ch.purpose
  case neg => simp [checkResponse, responseCheck, h1, h2, h3, h4, h5] at h
  by_cases h6 : exp = expires
  case neg => simp [checkResponse, responseCheck, h1, h2, h3, h4, h5, h6] at h
  refine ⟨h1, h2, h3, h4, h5, h6, ?_⟩
  subst h2 h3 h4 h5 h6
  cases hch : cfg.plan.channel? channel with
  | none => simp [checkResponse, responseCheck, h1, hch] at h
  | some chan =>
    refine ⟨chan, rfl, ?_⟩
    cases hp : chan.proof
    case code =>
      refine Or.inl ⟨rfl, ?_⟩
      by_cases hne : proof = cfg.crypto.code
          (.confirm cfg.plan.id cfg.digest c ch.purpose ch.nonce channel (cfg.plan.answering channel) exp)
      · exact hne
      · simp [checkResponse, responseCheck, h1, hch, hp, hne] at h
    -- Every other kind needs the answering key and its proof (`proofs::verify`).
    all_goals
      refine Or.inr ⟨by decide, ?_⟩
      cases hv : cfg.plan.verifier? (cfg.plan.answering channel) with
      | none => simp [checkResponse, responseCheck, h1, hch, hp, hv] at h
      | some v =>
        refine ⟨v, rfl, ?_⟩
        cases hver : cfg.crypto.proves chan.proof v.pk
            (.confirm cfg.plan.id cfg.digest c ch.purpose ch.nonce channel (cfg.plan.answering channel) exp)
            proof with
        | true => rw [hp] at hver; exact hver
        | false => rw [hp] at hver; simp [checkResponse, responseCheck, h1, hch, hp, hv, hver] at h

/-- The engine's order (`Ev::check_response`): a response on a challenged channel by the key that
answers there for another cycle is refused as `wrong_cycle`, before any nonce or proof is looked
at. -/
theorem responseCheck_wrongCycle {cfg : Cfg} {k : Nat} {ch : ChallengeInfo} {expires : Instant}
    {channel : Ident} {c nonce : Nat} {purpose : Ident} {exp : Instant} {proof : Nat}
    (h1 : channel ∈ ch.channels) (h3 : c ≠ k) :
    responseCheck cfg k ch expires
      (.response channel c nonce purpose (cfg.plan.answering channel) exp proof) =
        .error .wrongCycle := by
  simp [responseCheck, h1, h3]

/-- The engine's order: for the right cycle, a nonce other than the challenge's is refused as
`wrong_nonce`, before purpose, expiry or proof. -/
theorem responseCheck_wrongNonce {cfg : Cfg} {k : Nat} {ch : ChallengeInfo} {expires : Instant}
    {channel : Ident} {nonce : Nat} {purpose : Ident} {exp : Instant} {proof : Nat}
    (h1 : channel ∈ ch.channels) (h4 : nonce ≠ ch.nonce) :
    responseCheck cfg k ch expires
      (.response channel k nonce purpose (cfg.plan.answering channel) exp proof) =
        .error .wrongNonce := by
  simp [responseCheck, h1, h4]

/-- What an accepted cancel satisfies. -/
theorem cancelValid_true {cfg : Cfg} {k c : Nat} {sig : Sig}
    (h : cancelValid cfg k (.cancel c sig) = some true) :
    c = k ∧ ∃ v, cfg.plan.verifier? cfg.plan.principal = some v ∧
      cfg.crypto.verify v.pk (.cancel cfg.digest k) sig = true := by
  simp only [cancelValid] at h
  by_cases hc : c = k
  · cases hv : cfg.plan.verifier? cfg.plan.principal with
    | none => simp [hc, hv] at h
    | some v =>
      simp only [hc, beq_self_eq_true, ↓reduceIte, hv, Option.some.injEq] at h
      exact ⟨hc, v, rfl, h⟩
  · simp [hc] at h

/-- A late answer stands a cycle down only when the principal's own key made it. A response key (a
passkey, a wallet, an SSH key, ADR 0020) answers inside the window and signs no cancellation: its
valid late answer is refused (`response_key_cannot_stand_down`), never a stand-down. -/
theorem standDown_response_needs_principal {cfg : Cfg} {k : Nat} {chs : List (Ident × ChallengeInfo)}
    {channel : Ident} {c nonce : Nat} {purpose verifier : Ident} {exp : Instant} {proof : Nat}
    (h : standDown cfg k chs (.response channel c nonce purpose verifier exp proof) = some true) :
    verifier = cfg.plan.principal := by
  simp only [standDown] at h
  split at h
  · simpa using h
  · simp at h

/-- The valid late answer of a response key is refused, not ignored, so the trace says it stopped
nothing. -/
theorem standDown_response_key_refused {cfg : Cfg} {k : Nat} {chs : List (Ident × ChallengeInfo)}
    {channel : Ident} {c nonce : Nat} {purpose verifier : Ident} {exp : Instant} {proof : Nat}
    (hv : chs.any (fun p => checkResponse cfg k p.2 p.2.expires
      (.response channel c nonce purpose verifier exp proof)) = true)
    (hk : verifier ≠ cfg.plan.principal) :
    standDown cfg k chs (.response channel c nonce purpose verifier exp proof) = some false := by
  simp [standDown, hv, hk]

/-- The search for a stand-down ignores friends' attestations entirely. -/
theorem findCancel_ignores_attestations (cfg : Cfg) (k : Nat) (chs : List (Ident × ChallengeInfo)) :
    ∀ (l : List Entry),
      findCancel cfg k chs (l.filter (fun e => !e.ev.isAttestation)) = findCancel cfg k chs l := by
  intro l
  induction l with
  | nil => rfl
  | cons e rest ih =>
    by_cases hA : e.ev.isAttestation = true
    · have hf : (e :: rest).filter (fun e => !e.ev.isAttestation) =
          rest.filter (fun e => !e.ev.isAttestation) := by simp [hA]
      rw [hf, ih]
      obtain ⟨seq, recv, ev⟩ := e
      cases ev <;> simp [Evidence.isAttestation] at hA
      simp [findCancel, standDown]
    · have hf : (e :: rest).filter (fun e => !e.ev.isAttestation) =
          e :: rest.filter (fun e => !e.ev.isAttestation) := by simp [hA]
      rw [hf]
      simp only [findCancel, ih]

/-- A scan for node agreement ignores friends' attestations entirely. -/
theorem scanRound_ignores_attestations (cfg : Cfg) (k : Nat) (node : Ident) (coord : Coordination)
    (r pos : Nat) (dl : Instant) (chs : List (Ident × ChallengeInfo)) :
    ∀ (l : List Entry) (p : List Ident),
      scanRound cfg k node coord r pos dl chs (l.filter (fun e => !e.ev.isAttestation)) p =
      scanRound cfg k node coord r pos dl chs l p := by
  intro l
  induction l with
  | nil => intro p; rfl
  | cons e rest ih =>
    intro p
    by_cases hA : e.ev.isAttestation = true
    · have hf : (e :: rest).filter (fun e => !e.ev.isAttestation) =
          rest.filter (fun e => !e.ev.isAttestation) := by simp [hA]
      rw [hf, ih]
      obtain ⟨seq, recv, ev⟩ := e
      cases ev <;> simp [Evidence.isAttestation] at hA
      simp [scanRound, standDown]
    · have hf : (e :: rest).filter (fun e => !e.ev.isAttestation) =
          e :: rest.filter (fun e => !e.ev.isAttestation) := by simp [hA]
      rw [hf]
      simp only [scanRound, scanDisputed, findCancel_ignores_attestations, ih]

/-- A scan of friends' attestations ignores coordinators' acknowledgments entirely. -/
theorem scanAttest_ignores_acks (cfg : Cfg) (k : Nat) (friends : List Ident) (nonce : Nat)
    (ee : Instant) (ct : Nat) (chs : List (Ident × ChallengeInfo)) :
    ∀ (l : List Entry) (seen : List (Ident × Observation)) (res : AttestResult),
      scanAttest cfg k friends nonce ee ct chs (l.filter (fun e => !e.ev.isAck)) seen res =
      scanAttest cfg k friends nonce ee ct chs l seen res := by
  intro l
  induction l with
  | nil => intro seen res; rfl
  | cons e rest ih =>
    intro seen res
    by_cases hA : e.ev.isAck = true
    · have hf : (e :: rest).filter (fun e => !e.ev.isAck) =
          rest.filter (fun e => !e.ev.isAck) := by simp [hA]
      rw [hf, ih]
      obtain ⟨seq, recv, ev⟩ := e
      cases ev <;> simp [Evidence.isAck] at hA
      simp [scanAttest, standDown]
    · have hf : (e :: rest).filter (fun e => !e.ev.isAck) =
          e :: rest.filter (fun e => !e.ev.isAck) := by simp [hA]
      rw [hf]
      simp only [scanAttest, ih]

end GrandFinale
