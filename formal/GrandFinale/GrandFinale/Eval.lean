import GrandFinale.Ingest

/-!
# The evaluator as a state machine

Models `crates/gf-engine/src/eval.rs`: `evaluate(plan, log, now)`. One cycle is a walk over the
plan graph (fn `Ev::run_cycle`); each node kind decides an outcome from the evidence received in
its own interval and the walk follows the edge for that outcome (fn `Ev::next`), or pauses when
there is none. The walk is the step function `stepNode`; `runCycle` iterates it with the same
bound the engine uses (`plan.nodes.len() + 1`).

What the model leaves out, because no decision depends on it: the text of trace events, the
`requests` list, the trace digest, and the branch policy's context values. Rhai policies are the
abstract `Policies`: whatever a policy answers, the host-side bound checks are modelled exactly.
-/

namespace GrandFinale

/-- The effect kinds an intent names (`eval.rs`, `Intent.kind`). -/
inductive IntentKind
  | challenge | escalationNotice | release | notify | grantAccess | transferOwnership | stateChange
  deriving DecidableEq, Repr

/-- What a policy answers (`crates/gf-engine/src/policy.rs`); `none` is any policy failure
(missing function, operation limit, type error), which the host turns into `unknown`. -/
structure Policies where
  /-- A branch's route, by node, cycle and missed cycles (`call_str`). -/
  route : Ident → Nat → Nat → Option Ident
  /-- An attestation's grace period in hours (`call_int`). -/
  grace : Ident → Nat → Nat → Option Int
  /-- A quorum's raised threshold (`call_int`). -/
  raise : Ident → Nat → Nat → Option Int

/-- The hashes the evaluator derives identifiers from (`eval.rs`: `derive_nonce`, `effect_id`).
A nonce purpose `none` is the attestation's `"escalation"`. -/
structure Hashes where
  nonce : Digest → Nat → Ident → Option Ident → Nat
  effect : Digest → Nat → Ident → IntentKind → Nat

/-- One lowercase hex digit. -/
def hexChar (d : Nat) : Char := if d < 10 then Char.ofNat (48 + d) else Char.ofNat (87 + d)

/-- The `k` low hex digits of `n`, most significant first. -/
def hexDigits : Nat → Nat → List Char
  | 0, _ => []
  | k + 1, n => hexDigits k (n / 16) ++ [hexChar (n % 16)]

/-- `eval.rs`, fn `effect_id`: `fx-` and the first 16 hex digits of a SHA-256. The hash is the
abstract `Hashes.effect`; the model keeps 16 hex digits of it. -/
def effectId (h : Nat) : List Char := ['f', 'x', '-'] ++ hexDigits 16 h

/-- `eval.rs`, `Intent`: what the runtime would do. Inert. -/
structure Intent where
  effectId : List Char
  kind : IntentKind
  cycle : Nat
  node : Ident
  time : Instant
  recipients : List Ident
  document : Option Ident
  deriving DecidableEq, Repr

/-- The constant context of one evaluation: the plan, its pinned digest, verification, policies,
hashes, the ingested log, the known receive times up to `now` (`Ev::raw_times`: an entry refused as
out of order has none, I0494), and `now`. -/
structure Cfg where
  plan : Plan
  digest : Digest
  crypto : Crypto
  pol : Policies
  hash : Hashes
  log : List Entry
  rawTimes : List Instant
  now : Instant

/-- `eval.rs`, `ChallengeInfo`, with the answers to this challenge that a window accepted
(`Ev::accepted`, which the engine keeps for the whole run). -/
structure ChallengeInfo where
  nonce : Nat
  purpose : Ident
  channels : List Ident
  expires : Instant
  heard : List Entry
  deriving DecidableEq, Repr

/-- `Ev::repeats`, for an answer read after its window: it was accepted, in an earlier copy or
in this very entry. -/
def ChallengeInfo.hasHeard (ch : ChallengeInfo) (e : Entry) : Bool :=
  ch.heard.any (fun x => x.ev == e.ev && decide (x.seq ≤ e.seq))

/-- `eval.rs`, `AttestResult`. -/
structure AttestResult where
  noContact : List Ident
  conflicted : List Ident
  deriving DecidableEq, Repr

/-- One step of the path a cycle took (`eval.rs`: `path`, `(node, kind, outcome)`). -/
structure Step where
  node : Ident
  kind : Kind
  outcome : Outcome
  deriving DecidableEq, Repr

/-- `eval.rs`, `Vouched`: what a window's `elapsed` stands on. The channels that were verified healthy
over `[a, b)`, and how many of them the plan needs. -/
structure Vouched where
  node : Ident
  a : Instant
  b : Instant
  channels : List Ident
  need : Nat
  deriving DecidableEq, Repr

/-- The state of the cycle being evaluated: current node and time, the path taken (newest first),
the challenges issued in this cycle, the collected attestations, every intent so far, and the windows
passed as verified silence. -/
structure St where
  node : Ident
  t : Instant
  path : List Step
  challenges : List (Ident × ChallengeInfo)
  attests : List (Ident × AttestResult)
  intents : List Intent
  vouched : List Vouched
  deriving DecidableEq, Repr

/-- `Ev::accept`: the window accepted the answers `l` to challenge `c`. -/
def St.hears (s : St) (c : Ident) (l : List Entry) : St :=
  { s with challenges := s.challenges.map (fun p =>
      if p.1 == c then (p.1, { p.2 with heard := l ++ p.2.heard }) else p) }

/-- `eval.rs`, `End`: how a cycle ends. -/
inductive End
  | pending (node : Ident) (deadline : Instant)
  | completed (result : CycleResult) (time : Instant)
  | cancelled (time : Instant)
  | paused (node : Ident)
  | effected (time : Instant)
  deriving DecidableEq, Repr

/-- The step function's result: continue at a new state, or end the cycle. -/
inductive Res
  | next (s : St)
  | stop (e : End) (s : St)
  deriving DecidableEq, Repr

/-- Insert into a set of ids (`BTreeSet::insert`). -/
def insertId (c : Ident) (l : List Ident) : List Ident := if l.contains c then l else c :: l

/-- `Ev::entries_in`: entries received in `[a, b)`. -/
def entriesIn (log : List Entry) (a b : Instant) : List Entry :=
  log.filter (fun e => decide (a ≤ e.recv) && decide (e.recv < b))

/-- `Ev::stop_among`'s range: entries received in `[a, b]` (a tie goes to the stand-down). -/
def entriesInIncl (log : List Entry) (a b : Instant) : List Entry :=
  log.filter (fun e => decide (a ≤ e.recv) && decide (e.recv ≤ b))

/-- `Ev::position_at`: log positions received before the second `t`, refused entries included, so
an entry of that second never changes what a round opened in it announced (I0493). `raw` holds the
known receive times only, so an entry refused as out of order never counts (I0494). -/
def positionAt (raw : List Instant) (t : Instant) : Nat :=
  (raw.filter (fun x => decide (x < t))).length

/-- `Ev::cancel_valid`: `none` for evidence that is not a cancel, `some ok` otherwise. -/
def cancelValid (cfg : Cfg) (k : Nat) : Evidence → Option Bool
  | .cancel c sig =>
    if c == k then
      match cfg.plan.verifier? cfg.plan.principal with
      | none => some false
      | some v => some (cfg.crypto.verify v.pk (.cancel cfg.digest k) sig)
    else some false
  | _ => none

/-- The rejection codes of `Ev::check_response`, in the order the engine tests them. -/
inductive RejectCode
  | channelNotChallenged | notPrincipal | wrongCycle | wrongNonce | wrongPurpose | wrongExpiry
  | unknownChannel | badCode | unknownVerifier | badSignature | notAResponse
  deriving DecidableEq, Repr

/-- `Ev::check_response`, in the engine's order: `channel_not_challenged`, `not_principal` (the
verifier is not the key that answers on the channel), `wrong_cycle`, `wrong_nonce`,
`wrong_purpose`, `wrong_expiry`, then the proof (`unknown_channel`, `bad_code` on a code channel;
`unknown_verifier` or a proof error on any other channel, all modelled as `bad_signature`).
The statement checked binds the plan id, the pinned digest, the cycle, purpose, nonce, channel,
verifier and expiry. The caller passes the expiry (the window end, or the challenge's own expiry
for a late stand-down). -/
def responseCheck (cfg : Cfg) (k : Nat) (ch : ChallengeInfo) (expires : Instant) :
    Evidence → Except RejectCode Unit
  | .response channel c nonce purpose verifier exp proof =>
    if !ch.channels.contains channel then .error .channelNotChallenged
    else if verifier != cfg.plan.answering channel then .error .notPrincipal
    else if c != k then .error .wrongCycle
    else if nonce != ch.nonce then .error .wrongNonce
    else if purpose != ch.purpose then .error .wrongPurpose
    else if exp != expires then .error .wrongExpiry
    else
      let st := Statement.confirm cfg.plan.id cfg.digest k purpose nonce channel verifier exp
      match cfg.plan.channel? channel with
      | none => .error .unknownChannel
      | some chan =>
        match chan.proof with
        | .code => if proof == cfg.crypto.code st then .ok () else .error .badCode
        | kind =>
          match cfg.plan.verifier? verifier with
          | none => .error .unknownVerifier
          | some v => if cfg.crypto.proves kind v.pk st proof then .ok () else .error .badSignature
  | _ => .error .notAResponse

/-- The response is accepted (`check_response(..).is_ok()`). -/
def checkResponse (cfg : Cfg) (k : Nat) (ch : ChallengeInfo) (expires : Instant) (ev : Evidence) :
    Bool :=
  match responseCheck cfg k ch expires ev with
  | .ok _ => true
  | .error _ => false

/-- `Ev::stand_down`: a valid signed cancel, or a valid (late) response to one of this cycle's
challenges. `some true` is a stand-down. A copy of an answer that a window accepted is none
(`Ev::repeats`): whoever holds the old answer could send it again. A valid late response made
with a response key (any key but the principal's) is refused, `some false`
(`response_key_cannot_stand_down`): such a key answers inside the window and signs no
cancellation (ADR 0020). -/
def standDown (cfg : Cfg) (k : Nat) (chs : List (Ident × ChallengeInfo)) (e : Entry) :
    Option Bool :=
  match e.ev with
  | .cancel .. => cancelValid cfg k e.ev
  | .response _ _ _ _ verifier _ _ =>
    if chs.any (fun p => !p.2.hasHeard e && checkResponse cfg k p.2 p.2.expires e.ev) then
      some (verifier == cfg.plan.principal)
    else none
  | _ => none

/-- `Ev::channel_up_at`: no `down` report covering `t` was received before `t`. One received in that
very second comes after the request, so it takes no request back. -/
def channelUpAt (cfg : Cfg) (c : Ident) (t : Instant) : Bool :=
  !cfg.log.any (fun e => decide (e.recv < t) &&
    match e.ev with
    | .channelHealth ch (some f) (some x) .down _ => ch == c && decide (f ≤ t) && decide (x > t)
    | _ => false)

/-- `Observed::add`: the healthy and complete intervals of channel `c`
overlapping `[a, b)`, or `none` when one overlapping report is not healthy or not complete
(`return Some(false)`). An interval is cut at the receive time of its report: a report vouches for
no moment after it was received. -/
def healthScan (c : Ident) (a b : Instant) : List Entry → Option (List (Instant × Instant))
  | [] => some []
  | e :: rest =>
    match e.ev with
    | .channelHealth ch (some f) (some x) st complete =>
      if ch != c then healthScan c a b rest
      else if x ≤ a || f ≥ b then healthScan c a b rest
      else if st != .healthy || !complete then none
      else (healthScan c a b rest).map ((f, min x e.recv) :: ·)
    | _ => healthScan c a b rest

/-- Insert into intervals sorted by start, then end (`good.sort()`). -/
def insertPair (p : Instant × Instant) : List (Instant × Instant) → List (Instant × Instant)
  | [] => [p]
  | q :: qs =>
    if p.1 < q.1 || (p.1 == q.1 && p.2 ≤ q.2) then p :: q :: qs else q :: insertPair p qs

/-- Sort intervals (insertion sort). -/
def sortPairs : List (Instant × Instant) → List (Instant × Instant)
  | [] => []
  | p :: ps => insertPair p (sortPairs ps)

/-- `Observed::add`, the cover: how far sorted intervals cover from `covered` without a gap. -/
def coverFrom (covered : Instant) : List (Instant × Instant) → Instant
  | [] => covered
  | (f, x) :: rest => if f > covered then covered else coverFrom (max covered x) rest

/-- `Observed`: what the entries `seen` say about channel `c` over `[a, b)`: verified healthy
and complete, verified not to be, or nothing yet. -/
def observed (c : Ident) (a b : Instant) (seen : List Entry) : Option Bool :=
  match healthScan c a b seen with
  | none => some false
  | some good => if coverFrom a (sortPairs good) ≥ b then some true else none

/-- Channel `c` is verifiably healthy and complete for all of `[a, b)` by the entries `seen`. -/
def healthy (c : Ident) (a b : Instant) (seen : List Entry) : Bool := observed c a b seen == some true

/-- `Ev::withdraw`: the entry says that channel `c` was not healthy, or not seen completely, at some
moment of `[a, b)`. -/
def denies (c : Ident) (a b : Instant) (e : Entry) : Bool :=
  match e.ev with
  | .channelHealth ch (some f) (some x) st complete =>
    ch == c && decide (a < x) && decide (f < b) && (st != .healthy || !complete)
  | _ => false

/-- A window's silence still stands by the entries `l`: enough of its verified channels are left that
no entry denies. The engine reads only the entries its decision had not read; the ones before deny no
channel it counted, so reading them again changes nothing. -/
def Vouched.stands (v : Vouched) (l : List Entry) : Bool :=
  decide (v.need ≤ v.channels.countP (fun c => !l.any (denies c v.a v.b)))

/-- Every window the cycle passed as verified silence still stands by the entries `l`. -/
def allStand (vs : List Vouched) (l : List Entry) : Bool := vs.all (fun v => v.stands l)

/-- `HEALTH_SETTLE`: how long after its end a window waits for the reports that cover it. -/
def healthSettle : Span := 3600

/-- `Ev::settled`: when a window over `[a, b)` that ended without a confirmation is decided, and the
entries after its end that the decision reads (`got`, in the order of the log). It is decided as
soon as every channel is accounted for, at the latest at `limit`; `none` while reports are awaited.
`early` holds the entries received before `b`, the list those received in `[b, limit)`. -/
def settled (chs : List Ident) (a b limit now : Instant) (early : List Entry) :
    Instant → List Entry → List Entry → Option (Instant × List Entry)
  | t, got, rest =>
    if chs.all (fun c => (observed c a b (early ++ got)).isSome) then some (t, got) else
    match rest with
    | [] => if limit > now then none else some (limit, got)
    | e :: rest => settled chs a b limit now early e.recv (got ++ [e]) rest

/-- Push a step onto the path and take the edge for the outcome (`Ev::next`): no edge is an
implicit safe pause. -/
def advance (cfg : Cfg) (s : St) (kind : Kind) (o : Outcome) (t : Instant) : Res :=
  let s' := { s with path := ⟨s.node, kind, o⟩ :: s.path, t := t }
  match cfg.plan.edge? s.node o with
  | some e => .next { s' with node := e.dst }
  | none => .stop (.paused s.node) s'

/-- `Ev::route`: `unknown` from a node that cannot continue normally always pauses (at the
declared pause node, or at the node itself). -/
def routeUnknown (cfg : Cfg) (s : St) (kind : Kind) : Res :=
  let s' := { s with path := ⟨s.node, kind, .unknown⟩ :: s.path }
  match cfg.plan.edge? s.node .unknown with
  | none => .stop (.paused s.node) s'
  | some e =>
    match cfg.plan.node? e.dst with
    | some ⟨_, .pause⟩ => .stop (.paused e.dst) s'
    | _ => .stop (.paused s.node) s'

/-- The span of the window that answers challenge node `c` (used for the challenge's expiry): the
first one an edge leads to (`Plan::window_of`). -/
def windowFor (p : Plan) (c : Ident) : Option Span :=
  p.nodes.findSome? (fun w => match w.spec with
    | .window ch d _ _ => if ch == c && p.edges.any (fun e => e.dst == w.id) then some d else none
    | _ => none)

/-- `run_cycle`, `NodeSpec::Challenge`. -/
def challengeStep (cfg : Cfg) (k : Nat) (s : St) (channels : List Ident) (purpose : Ident) : Res :=
  let down := channels.filter (fun c => !channelUpAt cfg c s.t)
  if down.length == channels.length then advance cfg s .challenge .unknown s.t else
  let nonce := cfg.hash.nonce cfg.digest k s.node (some purpose)
  let expires := match windowFor cfg.plan s.node with
    | some d => s.t + d
    | none => s.t
  let intent : Intent := ⟨effectId (cfg.hash.effect cfg.digest k s.node .challenge), .challenge, k,
    s.node, s.t, [cfg.plan.principal], none⟩
  advance cfg { s with challenges := (s.node, ⟨nonce, purpose, channels, expires, []⟩) :: s.challenges,
                       intents := s.intents ++ [intent] } .challenge .issued s.t

/-- The window's scan of its own interval: a valid cancel ends the cycle; enough valid responses
on distinct channels confirm; anything else (activity, link fetches, malformed input, invalid
responses) never confirms. -/
inductive WinScan
  | cancelled (t : Instant)
  | confirmed (t : Instant)
  | silent
  deriving DecidableEq, Repr

/-- `run_cycle`, `NodeSpec::Window`, the loop over `entries_in(ws, we)`. `chs` holds the
questions the cycle asked: a late reply to an earlier one stands the cycle down here as it does
after the window. -/
def scanWindow (cfg : Cfg) (k : Nat) (ch : ChallengeInfo) (we : Instant) (required : Nat)
    (chs : List (Ident × ChallengeInfo)) :
    List Entry → List Ident → WinScan
  | [], _ => .silent
  | e :: rest, conf =>
    if cancelValid cfg k e.ev == some true then .cancelled e.recv else
    match e.ev with
    | .response channel .. =>
      if checkResponse cfg k ch we e.ev then
        let conf' := insertId channel conf
        if conf'.length ≥ required then .confirmed e.recv
        else scanWindow cfg k ch we required chs rest conf'
      else if standDown cfg k chs e == some true then .cancelled e.recv
      else scanWindow cfg k ch we required chs rest conf
    | _ => scanWindow cfg k ch we required chs rest conf

/-- The answers the scan of the window accepted until it ended (`Ev::accept` in the same loop). -/
def heardWindow (cfg : Cfg) (k : Nat) (ch : ChallengeInfo) (we : Instant) (required : Nat)
    (chs : List (Ident × ChallengeInfo)) :
    List Entry → List Ident → List Entry
  | [], _ => []
  | e :: rest, conf =>
    if cancelValid cfg k e.ev == some true then [] else
    match e.ev with
    | .response channel .. =>
      if checkResponse cfg k ch we e.ev then
        let conf' := insertId channel conf
        if conf'.length ≥ required then [e]
        else e :: heardWindow cfg k ch we required chs rest conf'
      else if standDown cfg k chs e == some true then []
      else heardWindow cfg k ch we required chs rest conf
    | _ => heardWindow cfg k ch we required chs rest conf

/-- `Ev::stand_down` over a list: the first stand-down in it. -/
def findCancel (cfg : Cfg) (k : Nat) (chs : List (Ident × ChallengeInfo)) : List Entry → Option Instant
  | [] => none
  | e :: rest => if standDown cfg k chs e == some true then some e.recv else findCancel cfg k chs rest

/-- `Ev::stop_among`: the first entry of the list that stops the cycle, after the entries `pre`: a
stand-down cancels it, an outage that leaves a window's silence unverified pauses it. -/
def stopAmong (cfg : Cfg) (k : Nat) (s : St) : List Entry → List Entry → Option End
  | _, [] => none
  | pre, e :: rest =>
    if standDown cfg k s.challenges e == some true then some (.cancelled e.recv)
    else if allStand s.vouched (pre ++ [e]) then stopAmong cfg k s (pre ++ [e]) rest
    else some (.paused s.node)

/-- The entries before the first stand-down received from `s.t` on. -/
def beforeStandDown (cfg : Cfg) (k : Nat) (s : St) : List Entry :=
  cfg.log.takeWhile (fun e => !(decide (s.t ≤ e.recv) && standDown cfg k s.challenges e == some true))

/-- `Ev::pause_unverified`: the step's end `r`, unless an entry of `l`, all received before it, left a
window's silence unverified: then the cycle paused there (`s'` is the state it paused in). -/
def unlessWithdrawn (vs : List Vouched) (l : List Entry) (r : Res) (s' : St) : Res :=
  if allStand vs l then r else .stop (.paused s'.node) s'

/-- `run_cycle`, `NodeSpec::Window`, the window of challenge `ch`: confirmed, pending, `elapsed` only when at least
`minHealthy` challenged channels were verified healthy and complete for the whole window by the
entries the decision read, and `unknown` otherwise. A stand-down among the entries read after the
window's end ends the cycle. An outage in a window passed earlier pauses it at this window's end, or
when it is read after that; a window of a missed cycle before this one is such a window too. An elapsed window remembers the channels it stands on. -/
def windowOver (cfg : Cfg) (k : Nat) (s : St) (ch : ChallengeInfo) (dur : Span) (required : Nat)
    (minHealthy : Nat) : Res :=
  let ws := s.t
  let we := s.t + dur
  match scanWindow cfg k ch ch.expires required s.challenges (entriesIn cfg.log ws we) [] with
  | .cancelled at_ => .stop (.cancelled at_) s
  | .confirmed at_ => advance cfg s .window .confirmed at_
  | .silent =>
    if we > cfg.now then .stop (.pending s.node we) s else
    let early := cfg.log.filter (fun e => decide (e.recv < we))
    if !allStand s.vouched early then .stop (.paused s.node) s else
    let limit := we + healthSettle
    match settled ch.channels ws we limit cfg.now early we [] (entriesIn cfg.log we limit) with
    | none =>
      match stopAmong cfg k s early (cfg.log.filter (fun e => decide (we ≤ e.recv))) with
      | some e => .stop e s
      | none => .stop (.pending s.node limit) s
    | some (t, got) =>
      match stopAmong cfg k s early got with
      | some e => .stop e s
      | none =>
        let ok := (dedupNat ch.channels).filter (fun c => healthy c ws we (early ++ got))
        if ok.length ≥ minHealthy
        then advance cfg { s with vouched := ⟨s.node, ws, we, ok, minHealthy⟩ :: s.vouched }
          .window .elapsed t
        else advance cfg s .window .unknown t

/-- `run_cycle`, `NodeSpec::Window`: without its challenge, or with one issued for another
end, the window is `unknown`. From here on the
cycle remembers the answers the window accepted, so a copy of one says nothing new. -/
def windowStep (cfg : Cfg) (k : Nat) (s : St) (challenge : Ident) (dur : Span) (required : Nat)
    (minHealthy : Nat) : Res :=
  match lk challenge s.challenges with
  | none => routeUnknown cfg s .window
  | some ch =>
    if ch.expires != s.t + dur then routeUnknown cfg s .window else
    let l := heardWindow cfg k ch ch.expires required s.challenges (entriesIn cfg.log s.t (s.t + dur)) []
    windowOver cfg k (s.hears challenge l) ch dur required minHealthy

/-- `run_cycle`, `NodeSpec::Branch`: the policy proposes a route; an undeclared route or a
policy failure is `unknown`. -/
def branchStep (cfg : Cfg) (k missed : Nat) (s : St) (routes : List Ident) : Res :=
  match cfg.pol.route s.node k missed with
  | some r => if routes.contains r then advance cfg s .branch (.route r) s.t
              else advance cfg s .branch .unknown s.t
  | none => advance cfg s .branch .unknown s.t

/-- The signature and binding check of one attestation (`run_cycle`, the `check` closure of
`NodeSpec::Attestation`). -/
def attestOk (cfg : Cfg) (k : Nat) (friends : List Ident) (nonce : Nat) (ee : Instant) :
    Evidence → Bool
  | .attestation friend c n obs basis exp sig =>
    friends.contains friend && c == k && n == nonce && exp == ee &&
    (match cfg.plan.verifier? friend with
     | none => false
     | some v => cfg.crypto.verify v.pk (.attest cfg.digest k n friend obs basis exp) sig)
  | _ => false

/-- The attestation scan's end. -/
inductive AttOut
  | cancelled (t : Instant)
  | contact (t : Instant)
  | collected (r : AttestResult)
  deriving DecidableEq, Repr

/-- `run_cycle`, `NodeSpec::Attestation`, the loop over `entries_in(es, ee)`: a stand-down ends
the cycle; a valid attestation counts once per friend; a friend who attests both ways is an
abstention and flagged; enough contact attestations close the cycle. -/
def scanAttest (cfg : Cfg) (k : Nat) (friends : List Ident) (nonce : Nat) (ee : Instant) (ct : Nat)
    (chs : List (Ident × ChallengeInfo)) :
    List Entry → List (Ident × Observation) → AttestResult → AttOut
  | [], _, res => .collected res
  | e :: rest, seen, res =>
    if standDown cfg k chs e == some true then .cancelled e.recv else
    match e.ev with
    | .attestation friend _ _ obs _ _ _ =>
      if attestOk cfg k friends nonce ee e.ev then
        match lk friend seen with
        | some prev =>
          if prev == obs then scanAttest cfg k friends nonce ee ct chs rest seen res
          else scanAttest cfg k friends nonce ee ct chs rest seen
            ⟨res.noContact.filter (· != friend),
             insertId friend res.conflicted⟩
        | none =>
          match obs with
          | .noContact =>
            scanAttest cfg k friends nonce ee ct chs rest ((friend, obs) :: seen)
              { res with noContact := friend :: res.noContact }
          | .contact =>
            let contacts := (((friend, obs) :: seen).filter
              (fun p => p.2 == .contact && !res.conflicted.contains p.1)).length
            if contacts ≥ ct then .contact e.recv
            else scanAttest cfg k friends nonce ee ct chs rest ((friend, obs) :: seen) res
      else scanAttest cfg k friends nonce ee ct chs rest seen res
    | _ => scanAttest cfg k friends nonce ee ct chs rest seen res

/-- The grace period the host accepts: the default, or the policy's proposal within
`[minGrace, maxGrace]`; `none` routes `unknown`. -/
def graceSpan (cfg : Cfg) (k missed : Nat) (node : Ident) (dur : Span) (grace : Bool)
    (lo hi : Span) : Option Span :=
  if grace then
    match cfg.pol.grace node k missed with
    | some h => if lo ≤ h * HOUR && h * HOUR ≤ hi then some (h * HOUR) else none
    | none => none
  else some dur

/-- `run_cycle`, `NodeSpec::Attestation`. An outage that leaves the silence unverified pauses the cycle,
unless a stand-down or a friend's contact came first. (Received at one instant, the order of the log
decides in the engine and the contact goes first here; neither ends with an effect.) -/
def attestStep (cfg : Cfg) (k missed : Nat) (s : St) (friends : List Ident) (dur : Span)
    (grace : Bool) (lo hi : Span) (ct : Nat) : Res :=
  match graceSpan cfg k missed s.node dur grace lo hi with
  | none => routeUnknown cfg s .attestation
  | some d =>
    let es := s.t
    let ee := s.t + d
    let nonce := cfg.hash.nonce cfg.digest k s.node none
    let notice : Intent := ⟨effectId (cfg.hash.effect cfg.digest k s.node .escalationNotice),
      .escalationNotice, k, s.node, es, friends, none⟩
    let s1 := if s.intents.any (fun i => i.kind == .escalationNotice && i.cycle == k &&
        i.node == s.node) then s else { s with intents := s.intents ++ [notice] }
    match scanAttest cfg k friends nonce ee ct s.challenges (entriesIn cfg.log es ee) [] ⟨[], []⟩ with
    | .cancelled at_ =>
      unlessWithdrawn s.vouched (beforeStandDown cfg k s) (.stop (.cancelled at_) s1) s1
    | .contact at_ =>
      unlessWithdrawn s.vouched (cfg.log.filter (fun e => decide (e.recv < at_)))
        (advance cfg s1 .attestation .contact at_) s1
    | .collected res =>
      unlessWithdrawn s.vouched (cfg.log.filter (fun e => decide (e.recv < ee)))
        (if ee > cfg.now then .stop (.pending s.node ee) s1
         else advance cfg { s1 with attests := (s.node, res) :: s1.attests } .attestation .collected ee)
        s1

/-- The quorum's need: the threshold, or the policy's raise within `[threshold, friends]`;
`none` is indeterminate. -/
def quorumNeed (cfg : Cfg) (k missed : Nat) (node : Ident) (threshold : Nat) (raise : Bool)
    (friends : Nat) : Option Int :=
  if raise then
    match cfg.pol.raise node k missed with
    | some v => if (threshold : Int) ≤ v && v ≤ (friends : Int) then some v else none
    | none => none
  else some (threshold : Int)

/-- The number of attestation friends behind attestation node `a`. -/
def friendsOf (p : Plan) (a : Ident) : Nat :=
  match p.node? a with
  | some ⟨_, .attestation fs ..⟩ => fs.length
  | _ => 0

/-- Distinct public keys among friends (`eval.rs`: the quorum counts keys, not names). -/
def distinctKeys (p : Plan) (fs : List Ident) : Nat :=
  (dedupNat (fs.filterMap (fun f => (p.verifier? f).map (·.pk)))).length

/-- `run_cycle`, `NodeSpec::Quorum`. -/
def quorumStep (cfg : Cfg) (k missed : Nat) (s : St) (att : Ident) (threshold : Nat)
    (raise : Bool) : Res :=
  match quorumNeed cfg k missed s.node threshold raise (friendsOf cfg.plan att),
        lk att s.attests with
  | none, _ => advance cfg s .quorum .unknown s.t
  | _, none => advance cfg s .quorum .unknown s.t
  | some need, some r =>
    if !r.conflicted.isEmpty then advance cfg s .quorum .unknown s.t
    else if (distinctKeys cfg.plan r.noContact : Int) ≥ need then advance cfg s .quorum .met s.t
    else advance cfg s .quorum .unmet s.t

/-- Runtime invariant R1 on the path a cycle took (`Ev::action`): a window passed by `elapsed`,
a quorum passed by `met`, and no `unknown` outcome. -/
def r1 (path : List Step) : Bool :=
  path.any (fun st => st.kind == .window && st.outcome == .elapsed) &&
  path.any (fun st => st.kind == .quorum && st.outcome == .met) &&
  !path.any (fun st => st.outcome == .unknown)

/-- The registration and signature check of one acknowledgment (`Ev::action`, the `sig`
closure): over the statement with the plan digest and the ack's own fields. -/
def ackOk (cfg : Cfg) (coord : Coordination) : Evidence → Bool
  | .ack c cyc act rd pos dl vote sig =>
    coord.coordinators.contains c &&
    (match cfg.plan.verifier? c with
     | none => false
     | some v => cfg.crypto.verify v.pk (.ack cfg.digest cyc act rd pos dl c vote) sig)
  | _ => false

/-- The end of one coordination round's scan. -/
inductive RoundScan
  | cancelled (t : Instant)
  | agreed (t : Instant)
  | disputed
  | open_
  deriving DecidableEq, Repr

/-- A disputed round (`disputed.is_some()`): no acknowledgment counts any more, but the rest of the
round is still read for a stand-down. -/
def scanDisputed (cfg : Cfg) (k : Nat) (chs : List (Ident × ChallengeInfo)) (rest : List Entry) : RoundScan :=
  match findCancel cfg k chs rest with
  | some t => .cancelled t
  | none => .disputed

/-- `Ev::action`, the loop over one round's `entries_in(open, deadline)`. -/
def scanRound (cfg : Cfg) (k : Nat) (node : Ident) (coord : Coordination) (r pos : Nat)
    (deadline : Instant) (chs : List (Ident × ChallengeInfo)) : List Entry → List Ident → RoundScan
  | [], _ => .open_
  | e :: rest, proceed =>
    if standDown cfg k chs e == some true then .cancelled e.recv else
    match e.ev with
    | .ack c cyc act rd epos dl vote _ =>
      if !(cyc == k && act == node && rd == r) then scanRound cfg k node coord r pos deadline chs rest proceed
      else if !ackOk cfg coord e.ev then scanRound cfg k node coord r pos deadline chs rest proceed
      else if !(epos == pos && dl == deadline) then scanDisputed cfg k chs rest
      else if vote == .hold then scanDisputed cfg k chs rest
      else
        let p' := insertId c proceed
        if p'.length ≥ coord.threshold then .agreed e.recv
        else scanRound cfg k node coord r pos deadline chs rest p'
    | _ => scanRound cfg k node coord r pos deadline chs rest proceed

/-- The end of the coordination rounds. -/
inductive RoundsOut
  | cancelled (t : Instant)
  | agreed (t : Instant) (r : Nat)
  | pending (deadline : Instant)
  | failed
  deriving DecidableEq, Repr

/-- `Ev::action`, `for r in 0..coord.rounds`: round `r` opens at `t + ack * r`, must be
acknowledged at evidence position `position_at(open)` (the entries received before the second it
opens in, I0493) by `open + ack`. A round without agreement ends at that deadline, a disputed one
too. -/
def runRounds (cfg : Cfg) (k : Nat) (node : Ident) (coord : Coordination) (t : Instant)
    (chs : List (Ident × ChallengeInfo)) : Nat → Nat → RoundsOut
  | 0, _ => .failed
  | n + 1, r =>
    let opn := t + coord.ackWindow * r
    let dl := opn + coord.ackWindow
    let pos := positionAt cfg.rawTimes opn
    match scanRound cfg k node coord r pos dl chs (entriesIn cfg.log opn dl) [] with
    | .agreed at_ => .agreed at_ r
    | .cancelled at_ => .cancelled at_
    | .disputed | .open_ =>
      if dl > cfg.now then .pending dl else runRounds cfg k node coord t chs n (r + 1)

/-- The intent kind, recipients and document of an effect (`Ev::action`). -/
def effectParts : Effect → IntentKind × List Ident × Option Ident
  | .release d rs => (.release, rs, some d)
  | .notify rs => (.notify, rs, none)
  | .grantAccess _ rs _ _ => (.grantAccess, rs, none)
  | .transferOwnership _ rs _ => (.transferOwnership, rs, none)
  | .changeState .. => (.stateChange, [], none)

/-- `Ev::action`: R1 on the path taken, then coordination rounds, then the hold. A stand-down
received at or before the end of the hold wins, and so does an outage that leaves a window's silence
unverified, whichever the log holds first. The effect intent is produced only after that last second,
when no entry can stop it any more. -/
def actionEval (cfg : Cfg) (k : Nat) (s : St) (effect : Effect) (coord : Coordination)
    (hold : Span) : Res :=
  if !r1 s.path then .stop (.paused s.node) s else
  match runRounds cfg k s.node coord s.t s.challenges coord.rounds 0 with
  | .cancelled at_ =>
    unlessWithdrawn s.vouched (beforeStandDown cfg k s) (.stop (.cancelled at_) s) s
  | .pending d => unlessWithdrawn s.vouched cfg.log (.stop (.pending s.node d) s) s
  | .failed => .stop (.paused s.node) s
  | .agreed at_ _ =>
    let he := at_ + hold
    let before := cfg.log.filter (fun e => decide (e.recv < at_))
    if !allStand s.vouched before then .stop (.paused s.node) s else
    match stopAmong cfg k s before (entriesInIncl cfg.log at_ he) with
    | some e => .stop e s
    | none =>
      if he ≥ cfg.now then .stop (.pending s.node (he + 1)) s else
      let parts := effectParts effect
      .stop (.effected he) { s with intents := s.intents ++
        [⟨effectId (cfg.hash.effect cfg.digest k s.node parts.1), parts.1, k, s.node, he,
          parts.2.1, parts.2.2⟩] }

/-- One iteration of `Ev::run_cycle`: evaluate the current node. -/
def stepNode (cfg : Cfg) (k missed : Nat) (s : St) : Res :=
  match cfg.plan.node? s.node with
  | none => .stop (.paused s.node) s
  | some n =>
    match n.spec with
    | .schedule .. => advance cfg s .schedule .due s.t
    | .challenge channels purpose => challengeStep cfg k s channels purpose
    | .window c d req mh => windowStep cfg k s c d req mh
    | .branch routes => branchStep cfg k missed s routes
    | .attestation fs d g lo hi ct => attestStep cfg k missed s fs d g lo hi ct
    | .quorum a thr raise => quorumStep cfg k missed s a thr raise
    | .action eff coord hold => actionEval cfg k s eff coord hold
    | .pause => .stop (.paused s.node) s
    | .complete r => .stop (.completed r s.t) s

/-- `Ev::run_cycle`: iterate the step function at most `fuel` times (the engine bounds the walk
by `plan.nodes.len() + 1` and pauses past it). -/
def runCycle (cfg : Cfg) (k missed : Nat) : Nat → St → End × St
  | 0, s => (.paused s.node, s)
  | fuel + 1, s =>
    match stepNode cfg k missed s with
    | .stop e s' => (e, s')
    | .next s' => runCycle cfg k missed fuel s'

/-- The state a cycle opens with (`run_cycle`: the schedule node, no challenges). `vs` are the windows
the missed cycles right before it passed as verified silence. -/
def St.init (sched : Ident) (opn : Instant) (intents : List Intent) (vs : List Vouched := []) : St :=
  ⟨sched, opn, [], [], [], intents, vs⟩

/-- `eval.rs`, `MAX_CYCLES`. -/
def MAX_CYCLES : Nat := 520

/-- `Ev::next_open`: the first schedule slot after `opn` that is not before `closed` (closed form
of the engine's loop, for `every > 0`, which the validator requires). -/
def nextOpen (first every opn closed : Instant) : Instant :=
  let j0 := (opn - first) / every + 1
  let j1 := (closed - first + every - 1) / every
  first + (max j0 j1) * every

/-- `Status.state` (`awaiting`, `paused`, `effected`, `invalid`). -/
inductive Status
  | awaiting | paused | effected | invalid
  deriving DecidableEq, Repr

/-- The cycle loop of `evaluate_with`. A missed cycle hands the silence it stands on to the next one, as
it hands on the count of misses; a confirmation or a stand-down ends both. -/
def evalCycles (cfg : Cfg) (sched : Ident) (first every : Instant) :
    Nat → Nat → Instant → Nat → List Intent → List Vouched → Status × List Intent
  | 0, _, _, _, ints, _ => (.paused, ints)
  | fuel + 1, k, opn, missed, ints, vs =>
    if opn > cfg.now then (.awaiting, ints) else
    let r := runCycle cfg k missed (cfg.plan.nodes.length + 1) (St.init sched opn ints vs)
    match r.1 with
    | .pending .. => (.awaiting, r.2.intents)
    | .paused .. => (.paused, r.2.intents)
    | .effected .. => (.effected, r.2.intents)
    | .completed res at_ =>
      evalCycles cfg sched first every fuel (k + 1) (nextOpen first every opn at_)
        (if res == .confirmed then 0 else missed + 1) r.2.intents
        (if res == .confirmed then [] else r.2.vouched)
    | .cancelled at_ =>
      evalCycles cfg sched first every fuel (k + 1) (nextOpen first every opn at_) 0 r.2.intents
        []

/-- `validate.rs`, fn `validate`, the authorization part: `Valid` only when the authorization
names the plan's current digest, is by the principal, and its signature verifies over the plan
statement. -/
def authValid (crypto : Crypto) (p : Plan) (d : Digest) : Bool :=
  match p.authorization with
  | none => false
  | some a =>
    a.digest == d && a.verifier == p.principal &&
    (match p.verifier? a.verifier with
     | none => false
     | some v => crypto.verify v.pk (.plan p.id p.revision d) a.signature)

/-- The constant context `evaluate` builds for a plan and log. -/
def mkCfg (crypto : Crypto) (pol : Policies) (hash : Hashes) (digestOf : Plan → Digest)
    (p : Plan) (raw : List RawEntry) (now : Instant) : Cfg :=
  let ing := ingest now raw
  ⟨p, digestOf p, crypto, pol, hash, ing.log, ing.raw, now⟩

/-- `eval.rs`, fn `evaluate`: an invalid plan is `invalid`; an unauthorized revision pauses
before any cycle; otherwise the log is ingested and cycles run from the schedule's first slot.
`valid` is the structural part of the validator (`validate.rs`, `Report.ok`), `digestOf` the
GF-CJ1 digest of the plan without its authorization (`validate.rs`, fn `plan_digest`). -/
def evaluate (crypto : Crypto) (pol : Policies) (hash : Hashes) (digestOf : Plan → Digest)
    (valid : Plan → Bool) (p : Plan) (raw : List RawEntry) (now : Instant) :
    Status × List Intent :=
  if !valid p then (.invalid, []) else
  match p.schedule? with
  | some ⟨sched, .schedule every first⟩ =>
    if !authValid crypto p (digestOf p) then (.paused, []) else
    evalCycles (mkCfg crypto pol hash digestOf p raw now) sched first every MAX_CYCLES 0 first 0 [] []
  | _ => (.invalid, [])

end GrandFinale
