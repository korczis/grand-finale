import GrandFinale.Eval

/-!
# A concrete plan and log, evaluated by the kernel

A small instance of the journalist plan's shape (`fixtures/plans/journalist.plan.json`): schedule,
challenge, window, attestation, quorum, action, with a log in which the window elapses on a
verified healthy channel, two friends attest no contact, the coordinator acknowledges and the hold
passes. It is the positive witness that the hypotheses of the invariants are satisfiable and that
an effect is reachable at all (the theorems are not vacuous). Ids are numbers; signatures are
`1` under a verification function that accepts exactly that value.
-/

namespace GrandFinale.Fixture

open GrandFinale

/-- Two friends with distinct keys, one coordinator, the principal. -/
def verifiers : List Verifier :=
  [⟨10, .principal, 100⟩, ⟨11, .friend, 111⟩, ⟨12, .friend, 112⟩, ⟨13, .coordinator, 113⟩]

/-- The action node's coordination: coordinator 13 alone, threshold 1, ack window 50 s, 1 round. -/
def coord : Coordination := ⟨[13], 1, 50, 1⟩

/-- Schedule 1, challenge 2, window 3, attestation 4, quorum 5, action 6, complete 7, pause 8. -/
def nodes : List Node :=
  [⟨1, .schedule 100000 0⟩, ⟨2, .challenge [20] 40⟩, ⟨3, .window 2 100 1 1⟩,
   ⟨4, .attestation [11, 12] 100 false 100 100 1⟩, ⟨5, .quorum 4 2 false⟩,
   ⟨6, .action (.release 31 [30]) coord 10⟩, ⟨7, .complete .confirmed⟩, ⟨8, .pause⟩]

/-- The edges of one cycle; `unknown` outcomes have no edge (implicit safe pause). -/
def edges : List Edge :=
  [⟨1, 2, .due⟩, ⟨2, 3, .issued⟩, ⟨3, 7, .confirmed⟩, ⟨3, 4, .elapsed⟩, ⟨4, 7, .contact⟩,
   ⟨4, 5, .collected⟩, ⟨5, 6, .met⟩, ⟨5, 8, .unmet⟩]

/-- The plan (signed: the authorization names digest 99). -/
def plan : Plan :=
  ⟨1, 1, 10, verifiers, [⟨20, .signature, none⟩], [30], [⟨31, true⟩], nodes, edges, some ⟨10, 99, 1⟩⟩

/-- Verification that accepts exactly signature `1`, for every kind of proof. -/
def crypto : Crypto := ⟨fun _ _ sig => sig == 1, fun _ => 0, fun _ _ _ sig => sig == 1⟩

/-- Policies that always fail (none is called by this plan). -/
def pol : Policies := ⟨fun _ _ _ => none, fun _ _ _ => none, fun _ _ _ => none⟩

/-- Hashes: every nonce is `5`; an effect id's hash is `1000 * cycle + node`. -/
def hash : Hashes := ⟨fun _ _ _ _ => 5, fun _ k n _ => 1000 * k + n⟩

/-- The silent-release log: channel 20 reported healthy over the window [0, 100) when it ended, two no-contact
attestations, one acknowledgment of round 0 at evidence position 3. -/
def log : List Entry :=
  [⟨0, 100, .channelHealth 20 (some 0) (some 100) .healthy true⟩,
   ⟨1, 150, .attestation 11 0 5 .noContact 0 200 1⟩,
   ⟨2, 160, .attestation 12 0 5 .noContact 0 200 1⟩,
   ⟨3, 210, .ack 13 0 6 0 3 250 .proceed 1⟩]

/-- The evaluation context at `now = 300`. -/
def cfgAt (l : List Entry) (now : Instant) : Cfg :=
  ⟨plan, 99, crypto, pol, hash, l, l.map (·.recv), now⟩

/-- The silent-release context. -/
def cfg : Cfg := cfgAt log 300

/-- A cancel by the principal for cycle 0, received at `t`. -/
def cancelAt (t : Instant) : Entry := ⟨4, t, .cancel 0 1⟩

/-- The same log as received by the host (every receive time parses). -/
def raw : List RawEntry := log.map (fun e => ⟨e.seq, some e.recv, e.ev⟩)

/-- The log with the channel report's completeness not established. -/
def logIncomplete : List Entry :=
  [⟨0, 0, .channelHealth 20 (some 0) (some 1000) .healthy false⟩] ++ log.drop 1

/-- The log with the channel report given on the first day for the whole window: a promise. -/
def logPromise : List Entry :=
  [⟨0, 0, .channelHealth 20 (some 0) (some 1000) .healthy true⟩] ++ log.drop 1

/-- The log with only one no-contact attestation (the quorum of 2 is not met). -/
def logOneFriend : List Entry := log.take 2 ++ log.drop 3

/-- The log with no attestation at all: verified silence, nobody attests. -/
def logSilent : List Entry :=
  [⟨0, 100, .channelHealth 20 (some 0) (some 100) .healthy true⟩,
   ⟨3, 210, .ack 13 0 6 0 3 250 .proceed 1⟩]

end GrandFinale.Fixture
