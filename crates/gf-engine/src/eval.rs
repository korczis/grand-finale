//! The deterministic evaluator: `evaluate(plan, log, now) -> Trace`.
//!
//! Pure: no wall clock, no randomness, no I/O. The same plan, log and `now` give a byte-identical
//! trace (and trace digest). It produces *intents*; it executes nothing. Evaluation replays from
//! the start of the log every time, which is how a restart recovers.
//!
//! Decision rules (see the wiki page "Evidence and Trust"):
//! - A node decides on evidence received in its own interval `[start, end)`; evidence received at
//!   or after `end` never changes that decision (it is late for that node). What a node asks for at
//!   its start is chosen from what was received before it, so no later entry takes a request back.
//! - Entries received after `now` do not exist yet. An entry whose receive time is earlier than the
//!   entry before it is refused as `non_monotonic`. An identical entry seen before is a duplicate,
//!   except what a step reads itself. A stand-down, an SOS and a health report are never counted,
//!   so a repeat of one is read. What a person signs for one cycle (an answer, an attestation, an
//!   acknowledgment) counts once: a copy of one a step accepted is read by no step, and a copy of
//!   one no step accepted is judged by each step that reads it, so a window counts a refusal it
//!   reads again, as it does an SOS refused in an earlier window (I0221).
//! - Silence counts as an elapsed healthy observation only when channel health and completeness are
//!   verified for the whole window; otherwise the window is `unknown`, and unknown pauses. A report
//!   vouches for no moment after it was received, so the window waits up to an hour for true ones.
//! - Activity, link fetches and malformed input are never confirmation.
//! - A verified SOS from the principal inside a window is that window's `sos` outcome when the
//!   plan routes one; it can lead only to a class A safety notice (runtime invariant R1a), never to
//!   a class C or D effect.
//! - An action of class C or D needs (runtime invariant R1) a path through window→elapsed and
//!   quorum→met with no unknown or sos edge, then `threshold` matching coordinator acknowledgments bound to the plan digest,
//!   cycle, action, round, evidence position and deadline, then a hold. A signed stand-down
//!   (cancel) received at or before the end of the hold wins; one received after is recorded late,
//!   and one for a cycle that is not open is recorded as stopping nothing.
//!
//! Semantics 2 (ADR 0019) adds, for a plan that declares it and for no other:
//! - A window that declares `duress` reads a reply that proves the statement `gf.duress/v1`
//!   (checked after `gf.confirm/v1`, under the same bindings) as its `duress` outcome. A duress
//!   path reaches only a class A notice or a class C effect (runtime invariant R1b), and its
//!   action declares a stand-down rule.
//! - A `corroborated` stand-down stops an action only together with the listed friends'
//!   `contact` attestations for the cycle; until then it is `cancel.awaiting_corroboration`.
//! - A class D publication needs its policy and a cycle without refused evidence or a late outage.
//! - A valid revocation refuses every later entry of the revoked key; a quorum never lowers its
//!   threshold, and under `revocation: required` an attestation of no contact or an
//!   acknowledgment counts only when complete revocation data covers it.
//! - An effect is prepared, started, then acknowledged, failed or unclear. After `unclear` it is
//!   never repeated blindly; a declared fallback follows a failure, and a late acknowledgment of
//!   the first delivery is recorded as delivered twice.

use crate::policy::{Ctx, CtxValue, Policy, PolicyError};
use gf_model::canonical::{hex, sha256_tagged, to_canonical};
use gf_model::crypto::verify_statement;
use gf_model::proofs;
use gf_model::time::{
    format_instant, format_span, parse_instant, parse_span, Instant, HEALTH_SETTLE, HOUR,
};
use gf_model::validate::{path_refusal, validate, AuthState, Report};
use gf_model::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const TRACE_SCHEMA: &str = "grand-finale.trace/v1";
pub const MAX_CYCLES: u32 = 520;
/// The rejection code of a late response made with a response key (ADR 0020): a passkey, a wallet
/// or an SSH key answers inside the window, and its answer after the window stands no cycle down.
pub const RESPONSE_KEY_LATE: &str = "response_key_cannot_stand_down";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// `cycle`, `outcome`, `accepted`, `rejected`, `ignored`, `policy`, `request`, `intent`,
    /// `violation`, `status`, `late`.
    pub kind: String,
    /// The rule that matched, e.g. `window.elapsed_healthy` or `evidence.rejected.wrong_nonce`.
    pub rule: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<u64>,
    /// Known to the evaluator alone (semantics 2): what a duress reply set in motion. The
    /// principal's own device never shows it ([`principal_view`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sealed: bool,
}

/// What the runtime would do. Inert: the evaluator never executes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Intent {
    pub effect_id: String,
    /// `simulated_challenge`, `simulated_escalation_notice`, `simulated_release`, `simulated_notify`,
    /// `simulated_publish`, `simulated_safety_notice`.
    pub kind: String,
    pub cycle: u32,
    pub node: String,
    pub at: String,
    pub recipients: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    pub reason: String,
    /// Given on a duress reply's track, known to the evaluator alone (semantics 2).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sealed: bool,
}

/// What a duress reply set in motion (semantics 2): its own path, deadlines and state, kept apart
/// from the cycle the principal sees, which closes as after a confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DuressTrack {
    pub status: Status,
    pub cycle: CycleSummary,
}

/// Public facts the runtime published that simulated parties respond to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Challenge {
        cycle: u32,
        node: String,
        nonce: String,
        purpose: String,
        channels: Vec<String>,
        opened_at: String,
        expires_at: String,
    },
    Escalation {
        cycle: u32,
        node: String,
        nonce: String,
        friends: Vec<String>,
        opened_at: String,
        expires_at: String,
    },
    Round {
        cycle: u32,
        action: String,
        round: u32,
        evidence_position: u64,
        opened_at: String,
        deadline: String,
    },
    /// The friends whose `contact` attestations a corroborated stand-down needs (semantics 2).
    Corroboration {
        cycle: u32,
        action: String,
        nonce: String,
        friends: Vec<String>,
        opened_at: String,
        expires_at: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub node: String,
    pub kind: String,
    pub outcome: String,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CycleSummary {
    pub cycle: u32,
    pub opened_at: String,
    pub path: Vec<Step>,
    /// `pending`, `confirmed`, `missed`, `cancelled`, `paused`, `effected`.
    pub result: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<String>,
    /// Deadlines in force for this cycle (window, escalation, rounds, hold).
    pub deadlines: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    /// `awaiting`, `paused`, `effected`, `invalid`.
    pub state: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_deadline: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trace {
    pub schema: String,
    pub plan: String,
    pub revision: u32,
    pub plan_digest: String,
    pub now: String,
    pub status: Status,
    pub cycles: Vec<CycleSummary>,
    pub events: Vec<Event>,
    pub intents: Vec<Intent>,
    pub requests: Vec<Request>,
    /// The duress reply's track, when one opened (semantics 2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duress: Option<DuressTrack>,
    /// SHA-256 over GF-CJ1 of everything above: equal digests mean identical decisions.
    pub trace_digest: String,
}

enum End {
    Pending {
        node: String,
        deadline: Instant,
        why: String,
    },
    Completed {
        result: CycleResult,
        at: Instant,
    },
    Cancelled {
        at: Instant,
    },
    Paused {
        node: String,
        reason: String,
    },
    Effected {
        at: Instant,
    },
}

struct Entry<'a> {
    seq: u64,
    at: Instant,
    ev: &'a Evidence,
    /// The entry as a channel report, read once: every window and every missed one asks for it.
    report: Option<ChannelReport<'a>>,
    /// Signed by a key revoked before it came (semantics 2): when that revocation was received and
    /// whether the principal's key signed it. Refused everywhere except on a duress reply's track,
    /// which a revocation the principal signs after the reply does not bind (review B3).
    revoked: Option<(Instant, bool)>,
    /// Signed by the principal's key (semantics 2): a stand-down signal on a duress reply's track.
    by_principal: bool,
    /// Where the first identical entry stands in the log: here, unless this one repeats it.
    first: usize,
}

/// Signed for one cycle and counted by the step that reads it: each person counts there once.
fn counted_by_a_step(ev: &Evidence) -> Option<u32> {
    match ev {
        Evidence::Response { cycle, .. }
        | Evidence::Attestation { cycle, .. }
        | Evidence::Ack { cycle, .. } => Some(*cycle),
        _ => None,
    }
}

/// A duress reply's track in evaluation: when the reply came, and the first stand-down the
/// principal's key gave on it, which waits for the friends' corroboration (review B3).
#[derive(Clone, Copy)]
struct Track {
    since: Instant,
    stand_down: Option<Instant>,
}

/// A channel report as the engine reads it: the span it speaks of, and whether the channel was healthy
/// and seen completely. A report whose times do not parse says nothing.
struct ChannelReport<'a> {
    channel: &'a str,
    from: Instant,
    to: Instant,
    well: bool,
}

impl<'a> ChannelReport<'a> {
    fn read(ev: &'a Evidence) -> Option<Self> {
        let Evidence::ChannelHealth {
            channel,
            from,
            to,
            status,
            complete,
        } = ev
        else {
            return None;
        };
        Some(ChannelReport {
            channel,
            from: parse_instant(from).ok()?,
            to: parse_instant(to).ok()?,
            well: *status == HealthStatus::Healthy && *complete,
        })
    }

    fn overlaps(&self, from: Instant, to: Instant) -> bool {
        self.to > from && self.from < to
    }
}

/// What the reports read so far say about one channel over the window [from, to).
struct Observed {
    from: Instant,
    to: Instant,
    /// Healthy and complete from the window's start up to here, without a gap.
    covered: Instant,
    /// Healthy stretches that begin after `covered`: a gap is still open before each.
    later: BTreeMap<Instant, Instant>,
    /// One report said the channel was not healthy, or not seen completely.
    failed: bool,
}

impl Observed {
    fn new(from: Instant, to: Instant) -> Self {
        Observed {
            from,
            to,
            covered: from,
            later: BTreeMap::new(),
            failed: false,
        }
    }

    /// Take in one log entry. A healthy report vouches for no moment after it was received
    /// (I0204): a monitor that promises a week and then falls silent has covered nothing of the
    /// rest.
    fn add(&mut self, c: &str, e: &Entry) {
        let Some(r) = &e.report else {
            return;
        };
        if r.channel != c || !r.overlaps(self.from, self.to) {
            return;
        }
        if !r.well {
            self.failed = true;
            return;
        }
        let (f, t) = (r.from, r.to);
        let end = self.later.entry(f).or_insert(f);
        *end = t.min(e.at).max(*end);
        while let Some(next) = self.later.first_entry() {
            if *next.key() > self.covered {
                break;
            }
            self.covered = self.covered.max(next.remove());
        }
    }

    /// `Some(true)` when healthy reports cover the whole window, `Some(false)` when one report
    /// says otherwise, `None` while neither holds.
    fn said(&self) -> Option<bool> {
        if self.failed {
            return Some(false);
        }
        (self.covered >= self.to).then_some(true)
    }
}

/// When an ended window is decided, how many log entries that decision reads, and what they say
/// about each challenged channel.
struct Settled {
    at: Instant,
    read: usize,
    said: Vec<(String, Observed)>,
}

/// What a window's `elapsed` stands on: the channels that were vouched for, the span they were
/// vouched for, and how many of them the plan needs. An outage reported later takes one away.
struct Vouched {
    cycle: u32,
    node: String,
    from: Instant,
    to: Instant,
    channels: BTreeSet<String>,
    need: usize,
    /// The first log entry the window's decision did not read.
    read: usize,
}

impl Vouched {
    /// The window as a step of `cycle` names it.
    fn name(&self, cycle: u32) -> String {
        if self.cycle == cycle {
            self.node.clone()
        } else {
            format!("{} of cycle {}", self.node, self.cycle)
        }
    }
}

struct ChallengeInfo {
    nonce: String,
    purpose: String,
    channels: Vec<String>,
    expires: Instant,
}

#[derive(Default)]
struct AttestResult {
    no_contact: BTreeSet<String>,
    conflicted: BTreeSet<String>,
    /// When each attestation of no contact was received.
    at: BTreeMap<String, Instant>,
}

/// A corroborated stand-down in progress for one action (semantics 2).
struct Corroboration {
    friends: Vec<String>,
    threshold: usize,
    nonce: String,
    expires_at: String,
    /// The stand-down received, waiting for the friends.
    pending: bool,
    contacts: BTreeSet<String>,
    /// Contacts that wait for revocation data to cover them, and when they came.
    uncovered: BTreeMap<String, Instant>,
}

/// Who signs a piece of evidence, so a revoked key is refused whatever it signs. A revocation's
/// signer is known only once it verifies: the ingest asks [`Ev::revocation_valid`].
fn signer<'a>(plan: &'a Plan, ev: &'a Evidence) -> Option<&'a str> {
    match ev {
        Evidence::Response { verifier, .. } => Some(verifier),
        Evidence::Attestation { friend, .. } | Evidence::Corroboration { friend, .. } => {
            Some(friend)
        }
        Evidence::Ack { coordinator, .. } => Some(coordinator),
        Evidence::RevocationStatus { issuer, .. } => Some(issuer),
        Evidence::Cancel { .. } | Evidence::Sos { .. } => Some(&plan.principal.verifier),
        _ => None,
    }
}

fn effect_kind(effect: &Effect) -> &'static str {
    match effect {
        Effect::SimulatedRelease { .. } => "simulated_release",
        Effect::SimulatedNotify { .. } => "simulated_notify",
        Effect::SimulatedPublish { .. } => "simulated_publish",
        Effect::SafetyNotice { .. } => "simulated_safety_notice",
    }
}

/// Why a guarded effect was given, read from the path it took (flags as in
/// [`gf_model::validate::path_refusal`], which lets a guarded effect follow only verified silence
/// or a duress reply, each with the friends' quorum). The path of verified silence keeps the words
/// semantics 1 pinned.
fn guarded_reason(flags: u8) -> &'static str {
    if flags & 16 != 0 {
        "a signed duress reply in the window, friends' quorum met, coordinators agreed, hold passed without a corroborated stand-down"
    } else {
        "window elapsed healthy, friends' quorum met, coordinators agreed, hold passed without stand-down"
    }
}

/// `fx-` and 16 lowercase hex digits: what [`effect_id`] makes.
fn is_effect_id(s: &str) -> bool {
    s.strip_prefix("fx-").is_some_and(|h| {
        h.len() == 16
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

pub fn derive_nonce(digest: &str, cycle: u32, node: &str, purpose: &str) -> String {
    hex(&Sha256::digest(
        format!("gf-nonce/v1|{digest}|{cycle}|{node}|{purpose}").as_bytes(),
    ))[..32]
        .to_string()
}

pub fn effect_id(digest: &str, cycle: u32, node: &str, kind: &str) -> String {
    format!(
        "fx-{}",
        &hex(&Sha256::digest(
            format!("gf-effect/v1|{digest}|{cycle}|{node}|{kind}").as_bytes()
        ))[..16]
    )
}

struct Ev<'p> {
    plan: &'p Plan,
    digest: String,
    policies: BTreeMap<String, Result<Policy, PolicyError>>,
    log: Vec<Entry<'p>>,
    /// The receive time of every entry read whose time is known, in log order (not necessarily
    /// sorted: a misnumbered entry does not move the last accepted time), refused entries
    /// included: what [`Ev::position_at`] counts. An entry without a valid time, or one earlier
    /// than the entry accepted before it (refused as out of order), has no known receive time and
    /// is not here (I0494).
    raw_times: Vec<Instant>,
    events: Vec<Event>,
    intents: Vec<Intent>,
    requests: Vec<Request>,
    now: Instant,
    every: Instant,
    first: Instant,
    /// The last window's (healthy channels, channels, activity, rejected), read by a branch policy.
    last_window: Option<(i64, i64, i64, i64)>,
    /// Challenges issued in the cycle being evaluated.
    challenges: BTreeMap<String, ChallengeInfo>,
    /// The windows passed as verified silence, in this cycle and in the missed ones right before it:
    /// a policy that counts misses stands on each of them.
    vouched: Vec<Vouched>,
    /// The plan runs under semantics 2 (ADR 0019).
    sem2: bool,
    /// Every key a valid revocation took away: when that revocation was received, and whether
    /// the principal's key signed it.
    revoked: BTreeMap<String, (Instant, bool)>,
    /// The duress reply's track being evaluated, if any.
    track: Option<Track>,
    /// The duress reply's track, once evaluated.
    duress: Option<DuressTrack>,
    /// When the window of the cycle being evaluated closed (semantics 2, for the words of a late
    /// reply).
    window_closed: Option<Instant>,
    /// The words a step has accepted: where their first copy stands, and the copy it accepted.
    accepted: BTreeMap<usize, usize>,
}

impl<'p> Ev<'p> {
    // One trace event is these seven fields; a struct literal at ~80 call sites would only move them.
    #[allow(clippy::too_many_arguments)]
    fn ev(
        &mut self,
        at: Instant,
        cycle: Option<u32>,
        node: Option<&str>,
        kind: &str,
        rule: &str,
        detail: impl Into<String>,
        evidence: Option<u64>,
    ) {
        self.events.push(Event {
            at: format_instant(at),
            cycle,
            node: node.map(String::from),
            kind: kind.into(),
            rule: rule.into(),
            detail: detail.into(),
            evidence,
            sealed: self.track.is_some(),
        });
    }

    fn entries_in(&self, from: Instant, to: Instant) -> Vec<usize> {
        (0..self.log.len())
            .filter(|&i| self.log[i].at >= from && self.log[i].at < to && self.live(i))
            .collect()
    }

    /// Whether this entry is read: not signed by a revoked key, unless the principal's key
    /// revoked it after the duress reply whose track is being evaluated (review B3).
    fn live(&self, i: usize) -> bool {
        match self.log[i].revoked {
            None => true,
            Some((at, by_principal)) => self.track.is_some_and(|t| by_principal && at >= t.since),
        }
    }

    /// The nonces of the challenges a cycle issues: what a semantics 2 cancel binds.
    fn cycle_nonces(&self, cycle: u32) -> Vec<String> {
        (self.plan.nodes.iter())
            .filter_map(|n| match &n.spec {
                NodeSpec::Challenge { purpose, .. } => {
                    Some(derive_nonce(&self.digest, cycle, &n.id, purpose))
                }
                _ => None,
            })
            .collect()
    }

    /// Whether an earlier copy of these words was accepted: they counted once, and the copy stands
    /// nothing down. The earlier copy is the original. The model's `hasHeard` (`Eval.lean`) says
    /// the same only of the responses to one challenge inside a stand-down; for attestations,
    /// acknowledgments and copies across steps, `tests/early_entries.rs` is the evidence.
    fn counted_before(&self, i: usize) -> bool {
        let e = &self.log[i];
        counted_by_a_step(e.ev).is_some() && self.accepted.get(&e.first).is_some_and(|&j| j < i)
    }

    /// Whether this step skips the entry: its words counted before, or this step has read them. A
    /// copy refused by another step, or read by none, silences none that comes in time (I0221).
    fn repeats(&self, i: usize, read: &mut BTreeSet<usize>) -> bool {
        let e = &self.log[i];
        self.counted_before(i) || (counted_by_a_step(e.ev).is_some() && !read.insert(e.first))
    }

    fn accept(&mut self, i: usize) {
        self.accepted.entry(self.log[i].first).or_insert(i);
    }

    /// The evidence position a round that opens at `t` announces: the log entries received before
    /// the second `t`, refused ones included. An entry of that second may come after the round
    /// opened, an acknowledgment of the round among them, so it never changes what the round
    /// announced (I0493). An entry refused as out of order has no known receive time and never
    /// counts, so it cannot change it either (I0494).
    fn position_at(&self, t: Instant) -> u64 {
        self.raw_times.iter().filter(|&&x| x < t).count() as u64
    }

    fn policy(&self, id: &str) -> Result<&Policy, PolicyError> {
        match self.policies.get(id) {
            Some(Ok(p)) => Ok(p),
            Some(Err(e)) => Err(e.clone()),
            None => Err(PolicyError {
                code: "missing_policy".into(),
                message: format!("no policy '{id}'"),
            }),
        }
    }

    fn cancel_valid(&self, cycle: u32, ev: &Evidence, at: Instant) -> Option<Result<(), String>> {
        let Evidence::Cancel {
            cycle: c,
            signature,
            nonce,
            expires_at,
        } = ev
        else {
            return None;
        };
        if *c != cycle {
            return Some(Err("wrong_cycle".into()));
        }
        let pk = &self
            .plan
            .verifier(&self.plan.principal.verifier)
            .expect("validated")
            .public_key;
        if !self.sem2 {
            return Some(
                verify_statement(pk, &cancel_statement(&self.digest, cycle), signature)
                    .map_err(|e| e.code().into()),
            );
        }
        // Semantics 2: one of this cycle's challenge nonces and an expiry (review M2).
        let (Some(nonce), Some(expires_at)) = (nonce, expires_at) else {
            return Some(Err("needs_nonce_and_expiry".into()));
        };
        if !self.cycle_nonces(cycle).contains(nonce) {
            return Some(Err("wrong_nonce".into()));
        }
        match parse_instant(expires_at) {
            Ok(e) if e >= at => {}
            Ok(_) => return Some(Err("expired".into())),
            Err(_) => return Some(Err("bad_time".into())),
        }
        let st = cancel_statement_v2(&self.plan.id, &self.digest, cycle, nonce, expires_at);
        Some(verify_statement(pk, &st, signature).map_err(|e| e.code().into()))
    }

    fn sos_valid(&self, cycle: u32, ev: &Evidence) -> Option<Result<(), String>> {
        let Evidence::Sos {
            cycle: c,
            signature,
        } = ev
        else {
            return None;
        };
        if *c != cycle {
            return Some(Err("wrong_cycle".into()));
        }
        let pk = &self
            .plan
            .verifier(&self.plan.principal.verifier)
            .expect("validated")
            .public_key;
        Some(
            verify_statement(pk, &sos_statement(&self.digest, cycle), signature)
                .map_err(|e| e.code().into()),
        )
    }

    /// A stand-down by the principal after the answer window: a valid signed cancel, or a valid
    /// response to this cycle's challenge that arrived late. `Err` carries a rejection code for a
    /// cancel that does not verify, and for a late response made with a response key: such a key
    /// answers inside the window and signs no cancellation (ADR 0020), so its late answer stops
    /// nothing, and the trace says so.
    fn stand_down(
        &self,
        cycle: u32,
        ev: &Evidence,
        at: Instant,
    ) -> Option<Result<(&'static str, String), String>> {
        match ev {
            Evidence::Cancel { .. } => Some(self.cancel_valid(cycle, ev, at)?.map(|_| {
                (
                    "cancel.stand_down",
                    "the principal's signed stand-down for this cycle".to_string(),
                )
            })),
            Evidence::Response {
                channel, verifier, ..
            } => {
                let ok = self.challenges.values().any(|ch| {
                    matches!(
                        self.check_response(cycle, ch, ch.expires, ev, false),
                        Ok((_, false))
                    )
                });
                if !ok {
                    return None;
                }
                // A response key answers inside the window only (ADR 0020).
                if *verifier != self.plan.principal.verifier {
                    return Some(Err(RESPONSE_KEY_LATE.into()));
                }
                if !self.sem2 {
                    return Some(Ok(("evidence.accepted.late_confirmation", "a valid response to this cycle's challenge arrived after the window: it stands the cycle down".to_string())));
                }
                // Semantics 2: whoever holds the plan computes a code, so a late reply stands a
                // cycle down only as a signature (review M2).
                let signed = (self.plan.channel(channel))
                    .is_some_and(|c| c.proof == ResponseProof::Signature);
                if !signed {
                    return Some(Err("code_is_not_a_stand_down".into()));
                }
                // Told by its own timing: the window may have closed early, at a reply.
                let detail = match self.window_closed {
                    Some(w) => format!(
                        "a signed reply to this cycle's challenge, received {} after the cycle's window closed at {}: it stands the cycle down",
                        format_span(at - w),
                        format_instant(w)
                    ),
                    None => "a signed reply to this cycle's challenge: it stands the cycle down"
                        .to_string(),
                };
                Some(Ok(("evidence.accepted.late_confirmation", detail)))
            }
            _ => None,
        }
    }

    /// A true report of an outage during a window passed as verified silence (I0207). It
    /// takes its channel away from that window for good: a monitor that corrects itself again gives
    /// nothing back.
    fn note_outage(&mut self, cycle: u32, node: Option<&str>, position: usize) {
        let (seq, at) = (self.log[position].seq, self.log[position].at);
        for (window, channel, left, need) in self.withdraw(cycle, position) {
            self.ev(
                at,
                Some(cycle),
                node,
                "accepted",
                "evidence.accepted.late_outage",
                format!("{channel} was not healthy for the whole of {window} after all: {left} verified channel(s) left, {need} needed"),
                Some(seq),
            );
        }
    }

    /// When a window already passed has fewer verified channels left than the plan needs, its
    /// silence was never verified, and the cycle pauses before any effect.
    fn pause_unverified(
        &mut self,
        cycle: u32,
        node: &str,
        at: Instant,
        summary: &mut CycleSummary,
    ) -> Option<End> {
        let short = self.vouched.iter().find(|v| v.channels.len() < v.need)?;
        let window = short.name(cycle);
        self.ev(
            at,
            Some(cycle),
            Some(node),
            "status",
            "pause.silence_withdrawn",
            format!("the silence in {window} is no longer verified: safe pause before any effect"),
            None,
        );
        summary.path.push(Step {
            node: node.into(),
            kind: self.plan.node(node).map_or("", |n| n.spec.kind()).into(),
            outcome: "paused".into(),
            at: format_instant(at),
        });
        Some(End::Paused {
            node: node.into(),
            reason: format!("{window}: an outage reported late left too few verified channels"),
        })
    }

    /// Read one log entry for an outage, and stop on it when it leaves a silence unverified.
    fn outage(
        &mut self,
        cycle: u32,
        node: &str,
        position: usize,
        summary: &mut CycleSummary,
    ) -> Option<End> {
        self.note_outage(cycle, Some(node), position);
        self.pause_unverified(cycle, node, self.log[position].at, summary)
    }

    /// Take away the channels this log entry says were not healthy in a window already passed:
    /// the window, the channel, how many remain and how many the plan needs.
    fn withdraw(&mut self, cycle: u32, position: usize) -> Vec<(String, String, usize, usize)> {
        // A report that all was well takes nothing away, and most reports are such.
        let Some(r) = self.log[position].report.as_ref().filter(|r| !r.well) else {
            return Vec::new();
        };
        let mut taken = Vec::new();
        let stood = self.vouched.iter_mut();
        for v in stood.filter(|v| position >= v.read && r.overlaps(v.from, v.to)) {
            if v.channels.remove(r.channel) {
                let (left, need) = (v.channels.len(), v.need);
                taken.push((v.name(cycle), r.channel.to_string(), left, need));
            }
        }
        taken
    }

    /// What stops the cycle among these positions of the log: the first stand-down, or the first
    /// outage that leaves the silence of a window already passed unverified.
    fn stop_among(
        &mut self,
        cycle: u32,
        node: &str,
        positions: std::ops::Range<usize>,
        summary: &mut CycleSummary,
    ) -> Option<End> {
        for i in positions {
            if !self.live(i) {
                continue;
            }
            if let Some(at) = self.cancel_at(cycle, node, i) {
                return Some(End::Cancelled { at });
            }
            if let Some(paused) = self.outage(cycle, node, i, summary) {
                return Some(paused);
            }
        }
        None
    }

    /// The stand-down at this position of the log, if it is one. The scans after a window and in the
    /// hold read one entry at a time, and a copy of words that counted before stands nothing down.
    fn cancel_at(&mut self, cycle: u32, node: &str, i: usize) -> Option<Instant> {
        if !self.live(i) || self.counted_before(i) {
            return None;
        }
        let (seq, at) = (self.log[i].seq, self.log[i].at);
        match self.stand_down(cycle, self.log[i].ev, at) {
            Some(Ok((rule, detail))) => {
                self.accept(i);
                self.ev(
                    at,
                    Some(cycle),
                    Some(node),
                    "accepted",
                    rule,
                    detail,
                    Some(seq),
                );
                Some(at)
            }
            Some(Err(code)) => {
                self.refuse_stand_down(cycle, node, i, &code);
                None
            }
            None => None,
        }
    }

    /// A stand-down that does not verify stops nothing, and the trace says so in every step of the
    /// cycle, or its sender could believe that it worked (I0188). Two steps that meet in one second
    /// both read what came in it; it is told once.
    fn refuse_stand_down(&mut self, cycle: u32, node: &str, position: usize, code: &str) {
        let (seq, at) = (self.log[position].seq, self.log[position].at);
        let second = format_instant(at);
        let sealed = self.track.is_some();
        let told = (self.events.iter().rev())
            .take_while(|e| e.at == second)
            .any(|e| e.evidence == Some(seq) && e.sealed == sealed);
        if told {
            return;
        }
        let rule = format!("evidence.rejected.{code}");
        let detail = match code {
            "code_is_not_a_stand_down" => {
                "a late reply by code stands nothing down under semantics 2: whoever holds the plan can compute the code"
            }
            RESPONSE_KEY_LATE => {
                "a response key answers inside the window only: its late answer stands no cycle down"
            }
            _ => "cancellation does not verify for this cycle",
        };
        self.ev(
            at,
            Some(cycle),
            Some(node),
            "rejected",
            &rule,
            detail,
            Some(seq),
        );
    }

    /// Check a response against this cycle's challenge: the channel, the principal, the cycle, the
    /// nonce, the purpose and the expiry, then its proof against `gf.confirm/v1` and, where the
    /// window takes one, against `gf.duress/v1`. `Ok((channel, true))` is a duress reply.
    fn check_response(
        &self,
        cycle: u32,
        ch: &ChallengeInfo,
        expires: Instant,
        ev: &Evidence,
        duress: bool,
    ) -> Result<(String, bool), String> {
        let Evidence::Response {
            channel,
            cycle: c,
            nonce,
            purpose,
            verifier,
            expires_at,
            proof,
        } = ev
        else {
            unreachable!()
        };
        if !ch.channels.contains(channel) {
            return Err("channel_not_challenged".into());
        }
        // The principal answers, or the response key the channel names (ADR 0020).
        if verifier != self.plan.answering(channel) {
            return Err("not_principal".into());
        }
        if *c != cycle {
            return Err("wrong_cycle".into());
        }
        if nonce != &ch.nonce {
            return Err("wrong_nonce".into());
        }
        if purpose != &ch.purpose {
            return Err("wrong_purpose".into());
        }
        if expires_at != &format_instant(expires) {
            return Err("wrong_expiry".into());
        }
        let st = response_statement(
            &self.plan.id,
            &self.digest,
            cycle,
            purpose,
            nonce,
            channel,
            verifier,
            expires_at,
        );
        let chan = self.plan.channel(channel).ok_or("unknown_channel")?;
        let proves = |st: &serde_json::Value| -> Result<(), String> {
            proofs::verify(self.plan.verifier(verifier), chan, st, proof)
                .map_err(|e| e.code().to_string())
        };
        match proves(&st) {
            Ok(()) => Ok((channel.clone(), false)),
            Err(code) => {
                let agreed = duress_statement(
                    &self.plan.id,
                    &self.digest,
                    cycle,
                    purpose,
                    nonce,
                    channel,
                    verifier,
                    expires_at,
                );
                // A code is derived from the statement, so whoever holds the plan computes the
                // duress code as well: a duress reply counts only as a signature (review B1).
                let signed = chan.proof == ResponseProof::Signature;
                if duress && signed && proves(&agreed).is_ok() {
                    return Ok((channel.clone(), true));
                }
                Err(code)
            }
        }
    }

    /// Whether complete revocation data received after `a` and no later than `by` covers `a`.
    fn revocation_covered(&self, a: Instant, by: Instant) -> bool {
        self.log.iter().any(|e| {
            e.at >= a
                && e.at <= by
                && matches!(e.ev, Evidence::RevocationStatus { from, to, complete: true, .. }
                    if parse_instant(from).is_ok_and(|f| f <= a)
                        && parse_instant(to).is_ok_and(|t| a < t))
        })
    }

    fn revocation_required(&self) -> bool {
        self.sem2 && self.plan.revocation == Some(RevocationPolicy::Required)
    }

    /// Whether `who`'s key was revoked by `t`. On a duress reply's track, a revocation the
    /// principal's key signed after the reply binds nothing (review B3).
    fn revoked_by(&self, who: &str, t: Instant) -> bool {
        self.revoked.get(who).is_some_and(|(r, by_principal)| {
            *r <= t && !self.track.is_some_and(|tr| *by_principal && *r >= tr.since)
        })
    }

    /// A revocation verifies when the revoked key signed it, or the principal for a friend's or a
    /// coordinator's key, within [`REVOCATION_FRESH`] of the time it names. `Ok(true)` when the
    /// principal's key signed it (its own revocation included).
    fn revocation_valid(
        &self,
        verifier: &str,
        issued_at: &str,
        signature: &str,
        at: Instant,
    ) -> Result<bool, String> {
        let v = self.plan.verifier(verifier).ok_or("unknown_verifier")?;
        let issued = parse_instant(issued_at).map_err(|_| "bad_time")?;
        if at < issued {
            return Err("not_yet_valid".into());
        }
        if at > issued + REVOCATION_FRESH {
            return Err("expired".into());
        }
        let st = revoke_statement(&self.plan.id, verifier, issued_at);
        let own = verify_statement(&v.public_key, &st, signature);
        if own.is_ok() || v.role == Role::Principal {
            return own
                .map(|_| v.role == Role::Principal)
                .map_err(|e| e.code().to_string());
        }
        let principal = self
            .plan
            .verifier(&self.plan.principal.verifier)
            .ok_or("unknown_verifier")?;
        verify_statement(&principal.public_key, &st, signature)
            .map(|_| true)
            .map_err(|e| e.code().to_string())
    }

    /// A revocation status counts only when a coordinator of the plan signed it (review WIP).
    fn status_valid(&self, ev: &Evidence) -> Result<(), String> {
        let Evidence::RevocationStatus {
            issuer,
            from,
            to,
            complete,
            signature,
        } = ev
        else {
            return Ok(());
        };
        let v = self.plan.verifier(issuer).ok_or("unknown_verifier")?;
        if v.role != Role::Coordinator {
            return Err("not_registered_coordinator".into());
        }
        let st = revocation_status_statement(&self.plan.id, issuer, from, to, *complete);
        verify_statement(&v.public_key, &st, signature).map_err(|e| e.code().to_string())
    }

    /// The decision of a window over [from, to) that ended without a confirmation: as soon as every
    /// challenged channel is accounted for, and at the latest [`HEALTH_SETTLE`] after the end.
    /// `None` while the reports are still awaited. Entries are taken in the order of the log, so
    /// one that arrives later never changes the answer.
    fn settled(&self, channels: &[String], from: Instant, to: Instant) -> Option<Settled> {
        let limit = to + HEALTH_SETTLE;
        let ended = self.log.partition_point(|e| e.at < to);
        let last = self.log.partition_point(|e| e.at < limit);
        let mut said: Vec<(String, Observed)> = channels
            .iter()
            .map(|c| (c.clone(), Observed::new(from, to)))
            .collect();
        let mut at = to;
        for seen in 0..=last {
            if seen >= ended {
                if said.iter().all(|(_, o)| o.said().is_some()) {
                    return Some(Settled {
                        at,
                        read: seen,
                        said,
                    });
                }
                if seen == last {
                    break;
                }
                at = self.log[seen].at;
            }
            if seen < last {
                for (c, o) in &mut said {
                    o.add(c, &self.log[seen]);
                }
            }
        }
        (limit <= self.now).then_some(Settled {
            at: limit,
            read: last,
            said,
        })
    }

    fn run_cycle(&mut self, k: u32, open: Instant, missed: u32, summary: &mut CycleSummary) -> End {
        let node = self.plan.schedule().expect("validated").id.clone();
        self.challenges.clear();
        self.window_closed = None;
        self.ev(
            open,
            Some(k),
            Some(&node),
            "cycle",
            "schedule.due",
            format!("cycle {k} opened"),
            None,
        );
        self.walk(k, missed, node, open, Vec::new(), summary)
    }

    /// Walk the plan from `node` at `t` along the path taken so far: a cycle from its schedule,
    /// or a duress reply's track from the window's `duress` edge.
    fn walk(
        &mut self,
        k: u32,
        missed: u32,
        mut node: String,
        mut t: Instant,
        mut path: Vec<(String, String, String)>,
        summary: &mut CycleSummary,
    ) -> End {
        let plan = self.plan;
        let mut attests: BTreeMap<String, AttestResult> = BTreeMap::new();
        for _ in 0..plan.nodes.len() + 1 {
            let n = plan.node(&node).expect("edges are validated");
            let kind = n.spec.kind();
            let outcome: String = match &n.spec {
                NodeSpec::Schedule { .. } => "due".into(),
                NodeSpec::Challenge { channels, purpose } => {
                    let down: Vec<&String> = channels
                        .iter()
                        .filter(|c| !self.channel_up_at(c, t))
                        .collect();
                    if down.len() == channels.len() {
                        self.ev(
                            t,
                            Some(k),
                            Some(&node),
                            "outcome",
                            "challenge.no_channel",
                            "every challenge channel was reported down",
                            None,
                        );
                        "unknown".into()
                    } else {
                        let nonce = derive_nonce(&self.digest, k, &node, purpose);
                        // The window that follows sets the expiry; find it now so the request is complete.
                        let expires = plan
                            .nodes
                            .iter()
                            .find_map(|w| match &w.spec {
                                NodeSpec::Window {
                                    challenge,
                                    duration,
                                    ..
                                } if challenge == &node => parse_span(duration).ok(),
                                _ => None,
                            })
                            .map(|d| t + d)
                            .unwrap_or(t);
                        self.challenges.insert(
                            node.clone(),
                            ChallengeInfo {
                                nonce: nonce.clone(),
                                purpose: purpose.clone(),
                                channels: channels.clone(),
                                expires,
                            },
                        );
                        self.requests.push(Request::Challenge {
                            cycle: k,
                            node: node.clone(),
                            nonce,
                            purpose: purpose.clone(),
                            channels: channels.clone(),
                            opened_at: format_instant(t),
                            expires_at: format_instant(expires),
                        });
                        let id = effect_id(&self.digest, k, &node, "simulated_challenge");
                        self.intents.push(Intent {
                            effect_id: id,
                            kind: "simulated_challenge".into(),
                            cycle: k,
                            node: node.clone(),
                            at: format_instant(t),
                            recipients: vec![plan.principal.verifier.clone()],
                            document: None,
                            reason: format!(
                                "fresh challenge for cycle {k} on {}",
                                channels.join(", ")
                            ),
                            sealed: false,
                        });
                        self.ev(
                            t,
                            Some(k),
                            Some(&node),
                            "request",
                            "challenge.issued",
                            format!("fresh nonce bound to plan, cycle {k} and purpose {purpose}"),
                            None,
                        );
                        "issued".into()
                    }
                }
                NodeSpec::Window {
                    challenge,
                    duration,
                    required_confirmations,
                    min_healthy_channels,
                    duress,
                } => {
                    let takes_duress = self.sem2 && *duress;
                    let dur = parse_span(duration).expect("validated");
                    let (ws, we) = (t, t + dur);
                    self.window_closed = Some(we);
                    summary
                        .deadlines
                        .insert(format!("{node}.window_end"), format_instant(we));
                    let Some(ch) = self.challenges.get(challenge).map(|c| ChallengeInfo {
                        nonce: c.nonce.clone(),
                        purpose: c.purpose.clone(),
                        channels: c.channels.clone(),
                        expires: c.expires,
                    }) else {
                        self.ev(
                            t,
                            Some(k),
                            Some(&node),
                            "violation",
                            "window.no_challenge",
                            "the challenge was not issued on this path",
                            None,
                        );
                        return self.route(k, &node, "unknown", t, &mut path, summary);
                    };
                    let ch = &ch;
                    // A valid duress reply anywhere in the window opens its track, whatever came
                    // first: a confirmation (perhaps a code whoever holds the plan computed) never
                    // discards it. The principal's own view then goes on as for a confirmation.
                    if takes_duress && self.track.is_none() && self.duress.is_none() {
                        let first = self.entries_in(ws, we).into_iter().find(|&i| {
                            matches!(self.log[i].ev, Evidence::Response { .. })
                                && matches!(
                                    self.check_response(k, ch, we, self.log[i].ev, true),
                                    Ok((_, true))
                                )
                        });
                        if let Some(i) = first {
                            self.open_track(k, missed, &node, i, &path);
                        }
                    }
                    let mut confirmed_on: BTreeSet<String> = BTreeSet::new();
                    let mut confirmed_at = None;
                    let mut sos_at = None;
                    let (mut activity, mut rejected) = (0i64, 0i64);
                    // Ingest keeps every copy of an SOS, so a refused one delivered again is told
                    // apart here: a policy reads how many refusals a window saw.
                    let mut refused_sos: Vec<&Evidence> = Vec::new();
                    let mut read = BTreeSet::new();
                    for i in self.entries_in(ws, we) {
                        // While this window is open the principal may still answer or call for help,
                        // so an outage in an earlier one is noted here and acts at the end.
                        self.note_outage(k, Some(&node), i);
                        if self.repeats(i, &mut read) {
                            continue;
                        }
                        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
                        match self.cancel_valid(k, ev, at) {
                            Some(Ok(())) => {
                                self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "accepted",
                                    "cancel.stand_down",
                                    "the principal's signed stand-down for this cycle",
                                    Some(seq),
                                );
                                return End::Cancelled { at };
                            }
                            // One for another cycle is named by `note_unread`, here
                            // and in the friends' time and the rounds. The hold refuses it itself,
                            // as `wrong_cycle`.
                            Some(Err(code)) if code != "wrong_cycle" => {
                                self.refuse_stand_down(k, &node, i, &code)
                            }
                            _ => {}
                        }
                        if let Some(r) = self.sos_valid(k, ev) {
                            match r {
                                Ok(()) if plan.edge(&node, "sos").is_some() => {
                                    self.ev(
                                        at,
                                        Some(k),
                                        Some(&node),
                                        "accepted",
                                        "sos.verified",
                                        "the principal's signed SOS for this cycle",
                                        Some(seq),
                                    );
                                    sos_at = Some(at);
                                    break;
                                }
                                Ok(()) => self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "ignored",
                                    "evidence.ignored.sos_not_routed",
                                    "a verified SOS, but this plan routes no SOS from this window",
                                    Some(seq),
                                ),
                                Err(_) if refused_sos.contains(&ev) => self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "ignored",
                                    "evidence.duplicate",
                                    "identical to a refused SOS of this window: counted once",
                                    Some(seq),
                                ),
                                Err(code) => {
                                    refused_sos.push(ev);
                                    rejected += 1;
                                    self.ev(
                                        at,
                                        Some(k),
                                        Some(&node),
                                        "rejected",
                                        &format!("evidence.rejected.{code}"),
                                        format!("SOS rejected: {code}"),
                                        Some(seq),
                                    );
                                }
                            }
                            continue;
                        }
                        match ev {
                            Evidence::Response { channel, .. } => {
                                // A duress reply reads here exactly as a confirmation: its track
                                // was opened above, apart from what the principal sees.
                                match self.check_response(k, ch, we, ev, takes_duress) {
                                    Ok((c, _)) => {
                                        self.accept(i);
                                        if confirmed_on.insert(c.clone()) {
                                            self.ev(at, Some(k), Some(&node), "accepted", "evidence.accepted.deliberate_confirmation", format!("deliberate response on {c} answers this cycle's challenge"), Some(seq));
                                        } else {
                                            self.ev(
                                                at,
                                                Some(k),
                                                Some(&node),
                                                "ignored",
                                                "evidence.counted_once",
                                                format!("another response on {c} counts once"),
                                                Some(seq),
                                            );
                                        }
                                        if confirmed_on.len() as u32 >= *required_confirmations
                                            && confirmed_at.is_none()
                                        {
                                            confirmed_at = Some(at);
                                            break;
                                        }
                                    }
                                    Err(code) => {
                                        rejected += 1;
                                        let rule = format!("evidence.rejected.{code}");
                                        self.ev(
                                            at,
                                            Some(k),
                                            Some(&node),
                                            "rejected",
                                            &rule,
                                            format!("response on {channel} rejected: {code}"),
                                            Some(seq),
                                        );
                                    }
                                }
                            }
                            Evidence::LinkFetch { channel } => {
                                rejected += 1;
                                self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "rejected",
                                    "evidence.rejected.automated_link_fetch",
                                    format!(
                                        "a link fetch on {channel} is automated, not deliberate"
                                    ),
                                    Some(seq),
                                );
                            }
                            Evidence::Activity { source } => {
                                activity += 1;
                                self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "ignored",
                                    "evidence.ignored.activity_is_not_confirmation",
                                    format!("activity ({source}) does not answer a challenge"),
                                    Some(seq),
                                );
                            }
                            Evidence::Malformed { reason } => {
                                rejected += 1;
                                self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "rejected",
                                    "evidence.rejected.malformed",
                                    format!("malformed input: {reason}"),
                                    Some(seq),
                                );
                            }
                            _ => {}
                        }
                    }
                    // A reply signed by a revoked key was refused on receipt; the window counts it
                    // among its refusals too (D13).
                    rejected += (0..self.log.len())
                        .filter(|&i| {
                            let e = &self.log[i];
                            e.at >= ws && e.at < we && e.by_principal && !self.live(i)
                        })
                        .count() as i64;
                    if let Some(at) = sos_at {
                        t = at;
                        self.ev(
                            at,
                            Some(k),
                            Some(&node),
                            "outcome",
                            "window.sos",
                            "a verified SOS: only a class A safety notice may follow",
                            None,
                        );
                        // A call for help stands on no silence: no report about a channel stops it.
                        self.vouched.clear();
                        "sos".into()
                    } else if let Some(at) = confirmed_at {
                        t = at;
                        self.window_closed = Some(at);
                        self.ev(
                            at,
                            Some(k),
                            Some(&node),
                            "outcome",
                            "window.confirmed",
                            format!(
                                "{} valid confirmation(s), {} required",
                                confirmed_on.len(),
                                required_confirmations
                            ),
                            None,
                        );
                        "confirmed".into()
                    } else if we > self.now {
                        return End::Pending {
                            node: node.clone(),
                            deadline: we,
                            why: "waiting for a deliberate confirmation".into(),
                        };
                    } else {
                        if let Some(paused) = self.pause_unverified(k, &node, we, summary) {
                            return paused;
                        }
                        let settled = self.settled(&ch.channels, ws, we);
                        // What the principal sends while the reports are awaited still counts: the
                        // next step reads the log from the decision on.
                        let ended = self.log.partition_point(|e| e.at < we);
                        let read = settled.as_ref().map_or(self.log.len(), |s| s.read);
                        if let Some(stopped) = self.stop_among(k, &node, ended..read, summary) {
                            return stopped;
                        }
                        let Some(Settled { at, said, .. }) = settled else {
                            return End::Pending {
                                node: node.clone(),
                                deadline: we + HEALTH_SETTLE,
                                why: "waiting for the channels' reports on the whole window".into(),
                            };
                        };
                        t = at;
                        let need = *min_healthy_channels as usize;
                        let healthy = said.iter().filter(|(_, o)| o.said() == Some(true)).count();
                        let mut detail = format!(
                            "no confirmation; channels verified healthy and complete for the whole window: {}/{} ({} needed); activity {activity}, rejected {rejected}",
                            healthy,
                            ch.channels.len(),
                            need
                        );
                        // What an operator has to repair: whose reports are missing, and from when.
                        for (c, o) in said.iter().filter(|(_, o)| o.said().is_none()) {
                            let covered = format_instant(o.covered);
                            detail.push_str(&format!("; {c} has no report from {covered} on"));
                        }
                        self.last_window =
                            Some((healthy as i64, ch.channels.len() as i64, activity, rejected));
                        if healthy >= need {
                            self.vouched.push(Vouched {
                                cycle: k,
                                node: node.clone(),
                                from: ws,
                                to: we,
                                channels: said
                                    .iter()
                                    .filter(|(_, o)| o.said() == Some(true))
                                    .map(|(c, _)| c.clone())
                                    .collect(),
                                need,
                                read,
                            });
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "outcome",
                                "window.elapsed_healthy",
                                detail,
                                None,
                            );
                            "elapsed".into()
                        } else {
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "outcome",
                                "window.unknown_observation",
                                detail,
                                None,
                            );
                            "unknown".into()
                        }
                    }
                }
                NodeSpec::Branch { call, routes } => {
                    let mut ctx = Ctx::new();
                    let (h, total, act, rej) = self.last_window.unwrap_or((0, 0, 0, 0));
                    ctx.insert("cycle".into(), CtxValue::Int(k as i64));
                    ctx.insert("missed_cycles".into(), CtxValue::Int(missed as i64));
                    ctx.insert("channels_healthy".into(), CtxValue::Int(h));
                    ctx.insert("channels_total".into(), CtxValue::Int(total));
                    ctx.insert("activity".into(), CtxValue::Int(act));
                    ctx.insert("rejected".into(), CtxValue::Int(rej));
                    let rule = format!("rhai.{}.{}", call.policy, call.function);
                    let r = self
                        .policy(&call.policy)
                        .and_then(|p| p.call_str(&call.function, &ctx));
                    match r {
                        Ok(route) if routes.contains(&route) => {
                            self.ev(t, Some(k), Some(&node), "policy", &rule, format!("policy chose route '{route}' (missed cycles {missed}, activity {act})"), None);
                            route
                        }
                        Ok(route) => {
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "violation",
                                &rule,
                                format!("policy proposed undeclared route '{route}'; host refuses"),
                                None,
                            );
                            "unknown".into()
                        }
                        Err(e) => {
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "violation",
                                &format!("{rule}.{}", e.code),
                                format!("policy failed ({}): indeterminate", e.code),
                                None,
                            );
                            "unknown".into()
                        }
                    }
                }
                NodeSpec::Attestation {
                    friends,
                    duration,
                    grace,
                    min_grace,
                    max_grace,
                    contact_threshold,
                } => {
                    let mut dur = parse_span(duration).expect("validated");
                    let (lo, hi) = (
                        parse_span(min_grace).expect("validated"),
                        parse_span(max_grace).expect("validated"),
                    );
                    if let Some(call) = grace {
                        let mut ctx = Ctx::new();
                        ctx.insert("cycle".into(), CtxValue::Int(k as i64));
                        ctx.insert("missed_cycles".into(), CtxValue::Int(missed as i64));
                        ctx.insert("friends".into(), CtxValue::Int(friends.len() as i64));
                        ctx.insert("default_grace_hours".into(), CtxValue::Int(dur / HOUR));
                        let rule = format!("rhai.{}.{}", call.policy, call.function);
                        match self
                            .policy(&call.policy)
                            .and_then(|p| p.call_int(&call.function, &ctx))
                        {
                            Ok(h) if h * HOUR >= lo && h * HOUR <= hi => {
                                dur = h * HOUR;
                                self.ev(
                                    t,
                                    Some(k),
                                    Some(&node),
                                    "policy",
                                    &rule,
                                    format!(
                                        "grace period {} (bounds {}..{})",
                                        format_span(dur),
                                        min_grace,
                                        max_grace
                                    ),
                                    None,
                                );
                            }
                            Ok(h) => {
                                self.ev(t, Some(k), Some(&node), "violation", &rule, format!("policy proposed {h}h outside {min_grace}..{max_grace}; host refuses"), None);
                                return self.route(k, &node, "unknown", t, &mut path, summary);
                            }
                            Err(e) => {
                                self.ev(
                                    t,
                                    Some(k),
                                    Some(&node),
                                    "violation",
                                    &format!("{rule}.{}", e.code),
                                    format!("policy failed ({}): indeterminate", e.code),
                                    None,
                                );
                                return self.route(k, &node, "unknown", t, &mut path, summary);
                            }
                        }
                    }
                    let (es, ee) = (t, t + dur);
                    summary
                        .deadlines
                        .insert(format!("{node}.escalation_end"), format_instant(ee));
                    let nonce = derive_nonce(&self.digest, k, &node, "escalation");
                    // A friend whose key is revoked is asked nothing more (D15); the threshold
                    // stays what the plan says.
                    let friends: Vec<String> = (friends.iter())
                        .filter(|f| !self.revoked_by(f, es))
                        .cloned()
                        .collect();
                    if !self.requests.iter().any(|r| matches!(r, Request::Escalation { cycle, node: n2, .. } if *cycle == k && n2 == &node)) {
                        self.requests.push(Request::Escalation { cycle: k, node: node.clone(), nonce: nonce.clone(), friends: friends.clone(), opened_at: format_instant(es), expires_at: format_instant(ee) });
                        self.intents.push(Intent {
                            effect_id: effect_id(&self.digest, k, &node, "simulated_escalation_notice"),
                            kind: "simulated_escalation_notice".into(),
                            cycle: k,
                            node: node.clone(),
                            at: format_instant(es),
                            recipients: friends.clone(),
                            document: None,
                            reason: format!("escalation to {} registered friend(s) until {}", friends.len(), format_instant(ee)),
                            sealed: false,
                        });
                        self.ev(es, Some(k), Some(&node), "request", "attestation.escalated", format!("registered friends asked to attest until {}", format_instant(ee)), None);
                    }
                    let mut seen: BTreeMap<String, Observation> = BTreeMap::new();
                    let mut res = AttestResult::default();
                    let mut contact_at = None;
                    let mut read = BTreeSet::new();
                    for i in self.entries_in(es, ee) {
                        if self.repeats(i, &mut read) {
                            continue;
                        }
                        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
                        if self.track_stand_down(k, &node, i) {
                            continue;
                        }
                        match self.stand_down(k, ev, at) {
                            Some(Ok((rule, detail))) => {
                                self.accept(i);
                                self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "accepted",
                                    rule,
                                    detail,
                                    Some(seq),
                                );
                                return End::Cancelled { at };
                            }
                            Some(Err(code)) if code != "wrong_cycle" => {
                                self.refuse_stand_down(k, &node, i, &code)
                            }
                            _ => {}
                        }
                        if let Some(paused) = self.outage(k, &node, i, summary) {
                            return paused;
                        }
                        let Evidence::Attestation {
                            friend,
                            cycle,
                            nonce: n,
                            observation,
                            basis_digest,
                            expires_at,
                            signature,
                        } = ev
                        else {
                            continue;
                        };
                        let check = || -> Result<(), String> {
                            if !friends.contains(friend) {
                                return Err("not_registered_friend".into());
                            }
                            if *cycle != k {
                                return Err("wrong_cycle".into());
                            }
                            if n != &nonce {
                                return Err("wrong_nonce".into());
                            }
                            if expires_at != &format_instant(ee) {
                                return Err("wrong_expiry".into());
                            }
                            let pk = &self
                                .plan
                                .verifier(friend)
                                .ok_or("unknown_verifier")?
                                .public_key;
                            let st = attestation_statement(
                                &self.digest,
                                k,
                                n,
                                friend,
                                *observation,
                                basis_digest,
                                expires_at,
                            );
                            verify_statement(pk, &st, signature).map_err(|e| e.code().to_string())
                        };
                        let checked = check();
                        if checked.is_ok() {
                            self.accept(i);
                        }
                        match checked {
                            Err(code) => {
                                let rule = format!("evidence.rejected.{code}");
                                self.ev(
                                    at,
                                    Some(k),
                                    Some(&node),
                                    "rejected",
                                    &rule,
                                    format!("attestation by {friend} rejected: {code}"),
                                    Some(seq),
                                );
                            }
                            Ok(()) => match seen.get(friend) {
                                Some(prev) if prev == observation => {
                                    self.ev(
                                        at,
                                        Some(k),
                                        Some(&node),
                                        "ignored",
                                        "evidence.counted_once",
                                        format!("{friend} already attested; counted once"),
                                        Some(seq),
                                    );
                                }
                                Some(_) => {
                                    res.conflicted.insert(friend.clone());
                                    res.no_contact.remove(friend);
                                    self.ev(at, Some(k), Some(&node), "rejected", "attestation.conflicting", format!("{friend} attested both contact and no contact; counted as abstention and flagged"), Some(seq));
                                }
                                None => {
                                    seen.insert(friend.clone(), *observation);
                                    match observation {
                                        Observation::NoContact => {
                                            res.no_contact.insert(friend.clone());
                                            res.at.insert(friend.clone(), at);
                                            self.ev(at, Some(k), Some(&node), "accepted", "attestation.no_contact", format!("{friend} attests no contact (basis recorded as digest only)"), Some(seq));
                                        }
                                        Observation::Contact => {
                                            self.ev(at, Some(k), Some(&node), "accepted", "attestation.contact", format!("{friend} attests deliberate contact with the principal"), Some(seq));
                                            let contacts = seen
                                                .iter()
                                                .filter(|(f, o)| {
                                                    **o == Observation::Contact
                                                        && !res.conflicted.contains(*f)
                                                })
                                                .count();
                                            if contacts as u32 >= *contact_threshold {
                                                contact_at = Some(at);
                                                break;
                                            }
                                        }
                                    }
                                }
                            },
                        }
                    }
                    if let Some(at) = contact_at {
                        t = at;
                        self.ev(
                            at,
                            Some(k),
                            Some(&node),
                            "outcome",
                            "attestation.contact_confirmed",
                            format!(
                                "{contact_threshold} friend contact attestation(s) close the cycle"
                            ),
                            None,
                        );
                        "contact".into()
                    } else if ee > self.now {
                        return End::Pending {
                            node: node.clone(),
                            deadline: ee,
                            why: "waiting for friends' attestations".into(),
                        };
                    } else {
                        t = ee;
                        self.ev(
                            ee,
                            Some(k),
                            Some(&node),
                            "outcome",
                            "attestation.collected",
                            format!(
                                "{} no-contact attestation(s), {} conflicted",
                                res.no_contact.len(),
                                res.conflicted.len()
                            ),
                            None,
                        );
                        attests.insert(node.clone(), res);
                        "collected".into()
                    }
                }
                NodeSpec::Quorum {
                    attestation,
                    threshold,
                    raise,
                } => {
                    let listed: &[String] = match plan.node(attestation).map(|a| &a.spec) {
                        Some(NodeSpec::Attestation { friends, .. }) => friends,
                        _ => &[],
                    };
                    let friends = listed.len() as i64;
                    let mut need = *threshold as i64;
                    let mut indeterminate = None;
                    if let Some(call) = raise {
                        let mut ctx = Ctx::new();
                        ctx.insert("cycle".into(), CtxValue::Int(k as i64));
                        ctx.insert("friends".into(), CtxValue::Int(friends));
                        ctx.insert("threshold".into(), CtxValue::Int(need));
                        ctx.insert("missed_cycles".into(), CtxValue::Int(missed as i64));
                        let rule = format!("rhai.{}.{}", call.policy, call.function);
                        match self
                            .policy(&call.policy)
                            .and_then(|p| p.call_int(&call.function, &ctx))
                        {
                            Ok(v) if v >= need && v <= friends => {
                                need = v;
                                self.ev(
                                    t,
                                    Some(k),
                                    Some(&node),
                                    "policy",
                                    &rule,
                                    format!("threshold {v} of {friends}"),
                                    None,
                                );
                            }
                            Ok(v) => {
                                self.ev(t, Some(k), Some(&node), "violation", &rule, format!("policy proposed threshold {v}; it may only raise {need}..={friends}; host refuses"), None);
                                indeterminate = Some(());
                            }
                            Err(e) => {
                                self.ev(
                                    t,
                                    Some(k),
                                    Some(&node),
                                    "violation",
                                    &format!("{rule}.{}", e.code),
                                    format!("policy failed ({})", e.code),
                                    None,
                                );
                                indeterminate = Some(());
                            }
                        }
                    }
                    match (indeterminate, attests.get(attestation)) {
                        (Some(()), _) | (_, None) => "unknown".into(),
                        (None, Some(r)) if !r.conflicted.is_empty() => {
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "outcome",
                                "quorum.conflict",
                                "conflicting attestations make the quorum indeterminate",
                                None,
                            );
                            "unknown".into()
                        }
                        // A revoked friend is no longer eligible, and the threshold is never lowered
                        // to fit the friends that remain (ADR 0019 decision 7).
                        (None, Some(_))
                            if self.sem2
                                && (listed.iter().filter(|f| !self.revoked_by(f, t)).count()
                                    as i64)
                                    < need =>
                        {
                            let left = listed.iter().filter(|f| !self.revoked_by(f, t)).count();
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "outcome",
                                "quorum.too_few_eligible",
                                format!("{left} eligible friend(s) after revocation, {need} required: the threshold is never lowered"),
                                None,
                            );
                            "unknown".into()
                        }
                        (None, Some(r))
                            if self.revocation_required()
                                && r.no_contact.iter().any(|f| {
                                    !self.revocation_covered(r.at.get(f).copied().unwrap_or(t), t)
                                }) =>
                        {
                            let open: Vec<&str> = r
                                .no_contact
                                .iter()
                                .filter(|f| {
                                    !self.revocation_covered(r.at.get(*f).copied().unwrap_or(t), t)
                                })
                                .map(String::as_str)
                                .collect();
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "outcome",
                                "evidence.revocation_unverified",
                                format!("no complete revocation data covers the attestation(s) of {}: unknown", open.join(", ")),
                                None,
                            );
                            "unknown".into()
                        }
                        (None, Some(r)) => {
                            let keys: BTreeSet<&str> = r
                                .no_contact
                                .iter()
                                .filter(|f| !(self.sem2 && self.revoked_by(f, t)))
                                .filter_map(|f| plan.verifier(f))
                                .map(|v| v.public_key.as_str())
                                .collect();
                            let have = keys.len() as i64;
                            if have >= need {
                                self.ev(t, Some(k), Some(&node), "outcome", "quorum.met", format!("{have} distinct friends of {need} required attest no contact"), None);
                                "met".into()
                            } else {
                                self.ev(t, Some(k), Some(&node), "outcome", "quorum.unmet", format!("{have} of {need} required; a missing quorum never authorizes"), None);
                                "unmet".into()
                            }
                        }
                    }
                }
                NodeSpec::Action {
                    effect,
                    coordination,
                    hold,
                    ..
                } => {
                    path.push((node.clone(), kind.into(), String::new()));
                    return self.action(k, &node, effect, coordination, hold, t, &path, summary);
                }
                NodeSpec::Pause { reason } => {
                    path.push((node.clone(), kind.into(), String::new()));
                    summary.path.push(Step {
                        node: node.clone(),
                        kind: kind.into(),
                        outcome: "paused".into(),
                        at: format_instant(t),
                    });
                    self.ev(
                        t,
                        Some(k),
                        Some(&node),
                        "status",
                        "pause.declared",
                        reason.clone(),
                        None,
                    );
                    return End::Paused {
                        node: node.clone(),
                        reason: reason.clone(),
                    };
                }
                NodeSpec::Complete { result } => {
                    summary.path.push(Step {
                        node: node.clone(),
                        kind: kind.into(),
                        outcome: "closed".into(),
                        at: format_instant(t),
                    });
                    let r = match result {
                        CycleResult::Confirmed => "confirmed",
                        CycleResult::Missed => "missed",
                    };
                    self.ev(
                        t,
                        Some(k),
                        Some(&node),
                        "outcome",
                        &format!("cycle.{r}"),
                        format!("cycle {k} closed as {r}"),
                        None,
                    );
                    return End::Completed {
                        result: *result,
                        at: t,
                    };
                }
            };
            match self.next(k, &node, &outcome, t, &mut path, summary) {
                Ok(next) => node = next,
                Err(end) => return end,
            }
        }
        End::Paused {
            node,
            reason: "evaluation exceeded the node count (host invariant)".into(),
        }
    }

    /// No report received before `t` says that channel `c` is down at `t`. One received in that very
    /// second comes after the request: the window reads it, and what was asked stays asked (I0213).
    fn channel_up_at(&self, c: &str, t: Instant) -> bool {
        !self.log.iter().any(|e| {
            e.at < t
                && matches!(e.ev, Evidence::ChannelHealth { channel, from, to, status: HealthStatus::Down, .. }
                    if channel == c && parse_instant(from).map(|f| f <= t).unwrap_or(false) && parse_instant(to).map(|x| x > t).unwrap_or(false))
        })
    }

    fn next(
        &mut self,
        k: u32,
        node: &str,
        outcome: &str,
        t: Instant,
        path: &mut Vec<(String, String, String)>,
        summary: &mut CycleSummary,
    ) -> Result<String, End> {
        let kind = self.plan.node(node).map(|n| n.spec.kind()).unwrap_or("");
        path.push((node.into(), kind.into(), outcome.into()));
        summary.path.push(Step {
            node: node.into(),
            kind: kind.into(),
            outcome: outcome.into(),
            at: format_instant(t),
        });
        match self.plan.edge(node, outcome) {
            Some(e) => Ok(e.to.clone()),
            None => {
                self.ev(
                    t,
                    Some(k),
                    Some(node),
                    "status",
                    "pause.implicit_unknown",
                    format!("outcome '{outcome}' of {node} has no edge: safe pause"),
                    None,
                );
                Err(End::Paused {
                    node: node.into(),
                    reason: format!("{node}: {outcome} (implicit safe pause)"),
                })
            }
        }
    }

    fn route(
        &mut self,
        k: u32,
        node: &str,
        outcome: &str,
        t: Instant,
        path: &mut Vec<(String, String, String)>,
        summary: &mut CycleSummary,
    ) -> End {
        // Used only for `unknown` from a node that cannot continue normally: follow its edge if
        // declared (validation guarantees it cannot lead to an action), else pause.
        match self.next(k, node, outcome, t, path, summary) {
            Err(end) => end,
            Ok(to) => match self.plan.node(&to).map(|n| &n.spec) {
                Some(NodeSpec::Pause { reason }) => {
                    let reason = reason.clone();
                    summary.path.push(Step {
                        node: to.clone(),
                        kind: "pause".into(),
                        outcome: "paused".into(),
                        at: format_instant(t),
                    });
                    self.ev(
                        t,
                        Some(k),
                        Some(&to),
                        "status",
                        "pause.declared",
                        reason.clone(),
                        None,
                    );
                    End::Paused { node: to, reason }
                }
                _ => {
                    self.ev(
                        t,
                        Some(k),
                        Some(node),
                        "status",
                        "pause.unknown",
                        "unknown is never routed onward from here: safe pause",
                        None,
                    );
                    End::Paused {
                        node: node.into(),
                        reason: format!("{node}: unknown"),
                    }
                }
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn action(
        &mut self,
        k: u32,
        node: &str,
        effect: &Effect,
        coord: &Coordination,
        hold: &str,
        t: Instant,
        path: &[(String, String, String)],
        summary: &mut CycleSummary,
    ) -> End {
        // Runtime invariant R1, re-checked on the path this cycle actually took.
        let elapsed = path
            .iter()
            .any(|(_, kind, o)| kind == "window" && o == "elapsed");
        let met = path
            .iter()
            .any(|(_, kind, o)| kind == "quorum" && o == "met");
        let unknown = path.iter().any(|(_, _, o)| o == "unknown");
        let sos = path
            .iter()
            .any(|(_, kind, o)| kind == "window" && o == "sos");
        let duress = path
            .iter()
            .any(|(_, kind, o)| kind == "window" && o == "duress");
        let flags = elapsed as u8
            | (met as u8) << 1
            | (unknown as u8) << 2
            | (sos as u8) << 3
            | (duress as u8) << 4;
        let plan = self.plan;
        let (stand_down, publication, fallback) = match plan.node(node).map(|n| &n.spec) {
            Some(NodeSpec::Action {
                stand_down,
                publication,
                fallback,
                ..
            }) if self.sem2 => (stand_down.as_ref(), publication.as_ref(), fallback.as_ref()),
            _ => (None, None, None),
        };
        let class_d = effect.class() == EffectClass::PublicDisclosure;
        // What semantics 2 adds to R1, re-checked here as S1b and decision 5 are statically.
        let refusal = path_refusal(effect, flags).or(match () {
            _ if !self.sem2 => None,
            _ if duress && stand_down.is_none() => Some((
                "needs_stand_down",
                "an action on a path through duress declares its stand-down rule (ADR 0019 decision 6)",
            )),
            _ if class_d && publication.is_none() => Some((
                "needs_publication",
                "a class D effect needs its own publication policy (ADR 0019 decision 5)",
            )),
            _ => None,
        });
        let duress_notice = matches!(
            effect,
            Effect::SafetyNotice {
                reason: NoticeReason::Duress,
                ..
            }
        );
        if let Some((code, message)) = refusal {
            let (rule, detail, reason) = match code {
                "unsafe_path" => (
                    "invariant.r1",
                    "an action needs window→elapsed and quorum→met with no unknown on its path",
                    "invariant R1 refused the action",
                ),
                "class_boundary" | "needs_stand_down" if duress && !sos => {
                    ("invariant.r1b", message, "invariant R1b refused the action")
                }
                "unsafe_notice_path" if duress_notice => {
                    ("invariant.r1b", message, "invariant R1b refused the notice")
                }
                "needs_publication" => (
                    "invariant.r1.class_d",
                    message,
                    "the publication policy refused the action",
                ),
                "class_boundary" => (
                    "invariant.class_boundary",
                    message,
                    "the class boundary refused the action",
                ),
                _ => ("invariant.r1a", message, "invariant R1a refused the notice"),
            };
            self.ev(t, Some(k), Some(node), "violation", rule, detail, None);
            summary.path.push(Step {
                node: node.into(),
                kind: "action".into(),
                outcome: "refused".into(),
                at: format_instant(t),
            });
            return End::Paused {
                node: node.into(),
                reason: reason.into(),
            };
        }
        let ack = parse_span(&coord.ack_window).expect("validated");
        let mut hold = parse_span(hold).expect("validated");
        // A publication is read for a stand-down until its decisive moment.
        if let Some(d) = publication.and_then(|p| parse_span(&p.decisive_after).ok()) {
            hold = hold.max(d);
        }
        let mut corr = match stand_down {
            Some(StandDown::Corroborated { friends, threshold }) => {
                let nonce = derive_nonce(&self.digest, k, node, "corroboration");
                let expires = format_instant(t + ack * coord.rounds as i64 + hold);
                self.requests.push(Request::Corroboration {
                    cycle: k,
                    action: node.into(),
                    nonce: nonce.clone(),
                    friends: friends.clone(),
                    opened_at: format_instant(t),
                    expires_at: expires.clone(),
                });
                self.ev(
                    t,
                    Some(k),
                    Some(node),
                    "request",
                    "corroboration.requested",
                    format!(
                        "a stand-down stops this action only with {threshold} contact attestation(s) of {} until {expires}",
                        friends.join(", ")
                    ),
                    None,
                );
                Some(Corroboration {
                    friends: friends.clone(),
                    threshold: *threshold as usize,
                    nonce,
                    expires_at: expires,
                    // A stand-down the principal's key gave earlier on a duress reply's track
                    // waits here for the friends.
                    pending: self.track.is_some_and(|tr| tr.stand_down.is_some()),
                    contacts: BTreeSet::new(),
                    uncovered: BTreeMap::new(),
                })
            }
            _ => None,
        };
        let mut agreed_at = None;
        // The log positions the rounds read: a corroboration is read once (semantics 2).
        let mut read_to = 0;
        let mut why_failed = String::new();
        let mut ended = t;
        for r in 0..coord.rounds {
            let open = t + ack * r as i64;
            let deadline = open + ack;
            let pos = self.position_at(open);
            summary.deadlines.insert(
                format!("{node}.round{r}_deadline"),
                format_instant(deadline),
            );
            self.requests.push(Request::Round {
                cycle: k,
                action: node.into(),
                round: r,
                evidence_position: pos,
                opened_at: format_instant(open),
                deadline: format_instant(deadline),
            });
            self.ev(
                open,
                Some(k),
                Some(node),
                "request",
                "coordination.round_opened",
                format!(
                    "round {r}: coordinators must acknowledge evidence position {pos} by {}",
                    format_instant(deadline)
                ),
                None,
            );
            let mut proceed: BTreeSet<String> = BTreeSet::new();
            let mut disputed = None;
            // Acknowledgments that wait for revocation data to cover them.
            let mut uncovered: BTreeMap<String, Instant> = BTreeMap::new();
            let mut read = BTreeSet::new();
            for i in self.entries_in(open, deadline) {
                if self.repeats(i, &mut read) {
                    continue;
                }
                let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
                if let Some(c) = corr.as_mut() {
                    if let Some(end) = self.corroborated(k, node, i, c) {
                        return end;
                    }
                } else {
                    match self.stand_down(k, ev, at) {
                        Some(Ok((rule, detail))) => {
                            self.accept(i);
                            self.ev(at, Some(k), Some(node), "accepted", rule, detail, Some(seq));
                            return End::Cancelled { at };
                        }
                        Some(Err(code)) if code != "wrong_cycle" => {
                            self.refuse_stand_down(k, node, i, &code)
                        }
                        _ => {}
                    }
                }
                if let Some(paused) = self.outage(k, node, i, summary) {
                    return paused;
                }
                if matches!(ev, Evidence::RevocationStatus { .. })
                    && disputed.is_none()
                    && !uncovered.is_empty()
                {
                    let now: Vec<String> = uncovered
                        .iter()
                        .filter(|(_, a)| self.revocation_covered(**a, at))
                        .map(|(c, _)| c.clone())
                        .collect();
                    for c in now {
                        uncovered.remove(&c);
                        if proceed.insert(c.clone()) {
                            self.ev(
                                at,
                                Some(k),
                                Some(node),
                                "accepted",
                                "coordination.ack",
                                format!(
                                    "{c} acknowledges ({}/{}); revocation data now covers it",
                                    proceed.len(),
                                    coord.threshold
                                ),
                                Some(seq),
                            );
                        }
                    }
                    if proceed.len() as u32 >= coord.threshold {
                        agreed_at = Some(at);
                        break;
                    }
                    continue;
                }
                // A server that disagrees or votes hold fails the round, but not the principal's
                // right to stop it: the rest of the round is still read for a stand-down.
                if disputed.is_some() {
                    continue;
                }
                let Evidence::Ack {
                    coordinator,
                    cycle,
                    action,
                    round,
                    evidence_position,
                    deadline: dl,
                    vote,
                    signature,
                } = ev
                else {
                    continue;
                };
                if *cycle != k || action != node || *round != r {
                    continue;
                }
                let sig = (|| {
                    if !coord.coordinators.contains(coordinator) {
                        return Err("not_registered_coordinator".to_string());
                    }
                    let pk = &self
                        .plan
                        .verifier(coordinator)
                        .ok_or("unknown_verifier")?
                        .public_key;
                    let st = ack_statement(
                        &self.digest,
                        *cycle,
                        action,
                        *round,
                        *evidence_position,
                        dl,
                        coordinator,
                        *vote,
                    );
                    verify_statement(pk, &st, signature).map_err(|e| e.code().to_string())
                })();
                if let Err(code) = sig {
                    let rule = format!("evidence.rejected.{code}");
                    self.ev(
                        at,
                        Some(k),
                        Some(node),
                        "rejected",
                        &rule,
                        format!("acknowledgment by {coordinator} rejected: {code}"),
                        Some(seq),
                    );
                    continue;
                }
                self.accept(i);
                if *evidence_position != pos || dl != &format_instant(deadline) {
                    self.ev(at, Some(k), Some(node), "rejected", "coordination.disagreement", format!("{coordinator} acknowledged position {evidence_position}, the host holds {pos}: views differ"), Some(seq));
                    disputed = Some(format!("{coordinator} saw a different evidence position"));
                    continue;
                }
                if *vote == Vote::Hold {
                    self.ev(
                        at,
                        Some(k),
                        Some(node),
                        "rejected",
                        "coordination.hold",
                        format!("{coordinator} votes hold"),
                        Some(seq),
                    );
                    disputed = Some(format!("{coordinator} voted hold"));
                    continue;
                }
                if self.revocation_required() && !self.revocation_covered(at, at) {
                    if uncovered.insert(coordinator.clone(), at).is_none() {
                        self.ev(
                            at,
                            Some(k),
                            Some(node),
                            "ignored",
                            "evidence.revocation_unverified",
                            format!("{coordinator}'s acknowledgment waits for complete revocation data that covers it"),
                            Some(seq),
                        );
                    }
                    continue;
                }
                if proceed.insert(coordinator.clone()) {
                    self.ev(
                        at,
                        Some(k),
                        Some(node),
                        "accepted",
                        "coordination.ack",
                        format!(
                            "{coordinator} acknowledges ({}/{})",
                            proceed.len(),
                            coord.threshold
                        ),
                        Some(seq),
                    );
                }
                if proceed.len() as u32 >= coord.threshold {
                    agreed_at = Some(at);
                    read_to = i + 1;
                    break;
                }
            }
            if agreed_at.is_some() {
                break;
            }
            let mut count = format!("{}/{} acknowledgments", proceed.len(), coord.threshold);
            if !uncovered.is_empty() {
                count.push_str(&format!(
                    ", {} unverified against revocation",
                    uncovered.len()
                ));
            }
            // A round without agreement ends at its deadline, a disputed one too: until then a
            // stand-down still counts, and the next round has not opened (I0210).
            if deadline > self.now {
                let why = disputed.unwrap_or(count);
                return End::Pending {
                    node: node.into(),
                    deadline,
                    why: format!("coordination round {r}: {why}"),
                };
            }
            why_failed = disputed.unwrap_or(format!("{count} by the deadline"));
            ended = deadline;
            self.ev(
                deadline,
                Some(k),
                Some(node),
                "outcome",
                "coordination.round_failed",
                format!("round {r} failed: {why_failed}"),
                None,
            );
        }
        let Some(agreed) = agreed_at else {
            summary.path.push(Step {
                node: node.into(),
                kind: "action".into(),
                outcome: "paused".into(),
                at: format_instant(ended),
            });
            self.ev(
                ended,
                Some(k),
                Some(node),
                "status",
                "coordination.pause",
                format!(
                    "no agreement after {} round(s): safe pause ({why_failed})",
                    coord.rounds
                ),
                None,
            );
            return End::Paused {
                node: node.into(),
                reason: format!("coordination failed: {why_failed}"),
            };
        };
        let he = agreed + hold;
        summary
            .deadlines
            .insert(format!("{node}.hold_end"), format_instant(he));
        self.ev(
            agreed,
            Some(k),
            Some(node),
            "outcome",
            "coordination.agreed",
            format!("coordinators agree; hold until {}", format_instant(he)),
            None,
        );
        if self.sem2 {
            self.ev(
                agreed,
                Some(k),
                Some(node),
                "status",
                "effect.prepared",
                format!(
                    "{}: prepared for the simulated carrier, given at the end of the hold",
                    effect_id(&self.digest, k, node, effect_kind(effect))
                ),
                None,
            );
        }
        // The end of the hold is inside: a tie goes to the stop.
        let held =
            self.log.partition_point(|e| e.at < agreed)..self.log.partition_point(|e| e.at <= he);
        if let Some(c) = corr.as_mut() {
            let held = held.start.max(if self.sem2 { read_to } else { 0 })..held.end;
            for i in held {
                if let Some(end) = self.corroborated(k, node, i, c) {
                    return end;
                }
                if let Some(paused) = self.outage(k, node, i, summary) {
                    return paused;
                }
            }
        } else if let Some(stopped) = self.stop_among(k, node, held, summary) {
            return stopped;
        }
        // The last second of the hold still takes a stand-down, so nothing is final within it: an
        // effect once given is never taken back by an entry that comes later (I0213).
        if he >= self.now {
            return End::Pending {
                node: node.into(),
                deadline: he + 1,
                why: "hold before the simulated effect".into(),
            };
        }
        // A stand-down waits for friends who can no longer vouch: nothing is given on it.
        if let Some(c) = corr.as_ref().filter(|c| c.pending) {
            let left = c.friends.iter().filter(|f| !self.revoked_by(f, he)).count();
            if left < c.threshold {
                return self.refuse_effect(
                    k,
                    node,
                    he,
                    summary,
                    "cancel.corroboration_impossible",
                    format!("a stand-down waits for {} contact attestation(s) and {left} listed friend(s) remain: safe pause", c.threshold),
                    "a stand-down can no longer be corroborated",
                );
            }
        }
        // Silence proves nothing once the principal's own key is revoked: the principal could no
        // longer answer. A guarded effect on a path that is not a duress reply's pauses as
        // unknown (review M1); a class A notice may still go.
        let principal = plan.principal.verifier.as_str();
        if self.sem2
            && self.track.is_none()
            && effect.class().guarded()
            && self.revoked_by(principal, he)
        {
            return self.refuse_effect(
                k,
                node,
                he,
                summary,
                "principal.revoked",
                "the principal's own key is revoked, so silence proves nothing: unknown, safe pause until a new signed revision".into(),
                "the principal's key is revoked",
            );
        }
        // A publication follows only a cycle with no refused evidence, no late outage and every
        // escalation notice delivered.
        if self.sem2 && class_d {
            let notices: BTreeSet<String> = (self.intents.iter())
                .filter(|i| i.cycle == k && i.kind == "simulated_escalation_notice")
                .map(|i| i.effect_id.clone())
                .collect();
            let undelivered = self.log.iter().any(|e| {
                e.at <= he
                    && matches!(e.ev, Evidence::Delivery { effect, state }
                        if notices.contains(effect) && *state != DeliveryState::Acknowledged)
            });
            let tainted = undelivered
                || self.events.iter().any(|e| {
                    e.cycle == Some(k)
                        && (e.kind == "rejected" || e.rule == "evidence.accepted.late_outage")
                });
            if tainted {
                return self.refuse_effect(
                    k,
                    node,
                    he,
                    summary,
                    "invariant.r1.class_d",
                    "a forged or refused piece of evidence, or an outage, in this cycle never yields a publication".into(),
                    "the publication policy refused the action",
                );
            }
        }
        let guarded = guarded_reason(flags);
        let kind = effect_kind(effect);
        let (recipients, document, reason) = match effect {
            Effect::SimulatedRelease {
                document,
                recipients,
            } => (recipients.clone(), Some(document.clone()), guarded),
            Effect::SimulatedNotify { recipients, .. } => (recipients.clone(), None, guarded),
            Effect::SimulatedPublish { document } => (Vec::new(), Some(document.clone()), guarded),
            Effect::SafetyNotice { recipients, reason } => {
                (recipients.clone(), None, reason.message())
            }
        };
        let id = effect_id(&self.digest, k, node, kind);
        self.intents.push(Intent {
            effect_id: id.clone(),
            kind: kind.into(),
            cycle: k,
            node: node.into(),
            at: format_instant(he),
            recipients,
            document,
            reason: reason.into(),
            sealed: false,
        });
        self.ev(
            he,
            Some(k),
            Some(node),
            "intent",
            &format!("effect.{kind}"),
            format!("{id}: simulated effect (inert)"),
            None,
        );
        summary.path.push(Step {
            node: node.into(),
            kind: "action".into(),
            outcome: "effected".into(),
            at: format_instant(he),
        });
        if self.sem2 {
            self.ev(
                he,
                Some(k),
                Some(node),
                "status",
                "effect.started",
                format!("{id}: handed to the simulated carrier"),
                None,
            );
            let plain = corr.is_none();
            self.deliver(k, node, &id, he, fallback, plain);
        }
        // A stand-down received after the effect is recorded, never rewrites history.
        let mut read = BTreeSet::new();
        for i in self.log.partition_point(|e| e.at <= he)..self.log.len() {
            let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
            if self.repeats(i, &mut read) || !matches!(self.stand_down(k, ev, at), Some(Ok(_))) {
                continue;
            }
            self.ev(
                at,
                Some(k),
                Some(node),
                "late",
                "cancel.after_effect",
                "stand-down received after the simulated effect: recorded, the effect stands",
                Some(seq),
            );
        }
        // So is a late outage: the effect was decided on the reports there were.
        for i in self.log.partition_point(|e| e.at <= he)..self.log.len() {
            let (seq, at) = (self.log[i].seq, self.log[i].at);
            for (window, channel, ..) in self.withdraw(k, i) {
                self.ev(
                    at,
                    Some(k),
                    Some(node),
                    "late",
                    "evidence.late_outage.after_effect",
                    format!("{channel} was not healthy for the whole of {window}: reported after the simulated effect, the effect stands"),
                    Some(seq),
                );
            }
        }
        End::Effected { at: he }
    }
}

impl<'p> Ev<'p> {
    /// Open the track of a duress reply (log position `i`) received in `window`: the path from the
    /// window's `duress` edge, evaluated apart from the cycle the principal sees (review B1). Its
    /// events and intents are sealed: the evaluator knows them, the principal's own view does
    /// not show them. One track per run.
    fn open_track(
        &mut self,
        k: u32,
        missed: u32,
        window: &str,
        i: usize,
        path: &[(String, String, String)],
    ) {
        let (seq, at) = (self.log[i].seq, self.log[i].at);
        let (e0, i0) = (self.events.len(), self.intents.len());
        let channel = match self.log[i].ev {
            Evidence::Response { channel, .. } => channel.clone(),
            _ => String::new(),
        };
        let saved = (
            std::mem::take(&mut self.vouched),
            self.last_window,
            self.window_closed,
        );
        self.track = Some(Track {
            since: at,
            stand_down: None,
        });
        self.ev(
            at,
            Some(k),
            Some(window),
            "accepted",
            "evidence.accepted.duress_reply",
            format!("the reply agreed beforehand for duress, signed on {channel}: it proves only that this signal came for this challenge"),
            Some(seq),
        );
        self.ev(
            at,
            Some(k),
            Some(window),
            "outcome",
            "window.duress",
            "the reply agreed for duress: a class A notice, or a class C effect to recipients the action names after the friends' quorum, may follow, never a publication",
            None,
        );
        self.window_closed = Some(at);
        let mut summary = CycleSummary {
            cycle: k,
            opened_at: format_instant(at),
            path: vec![],
            result: "pending".into(),
            closed_at: None,
            deadlines: BTreeMap::new(),
        };
        let mut tpath = path.to_vec();
        let end = match self.next(k, window, "duress", at, &mut tpath, &mut summary) {
            Ok(to) => self.walk(k, missed, to, at, tpath, &mut summary),
            Err(end) => end,
        };
        (self.vouched, self.last_window, self.window_closed) = saved;
        self.track = None;
        let (state, reason, node, deadline, closed) = match end {
            End::Pending {
                node,
                deadline,
                why,
            } => ("awaiting", why, Some(node), Some(deadline), None),
            End::Paused { node, reason } => ("paused", reason, Some(node), None, None),
            End::Effected { at } => (
                "effected",
                "the simulated effect of the duress reply was produced".into(),
                None,
                None,
                Some(at),
            ),
            End::Cancelled { at } => (
                "cancelled",
                "stood down with the listed friends' corroboration".into(),
                None,
                None,
                Some(at),
            ),
            End::Completed { result, at } => (
                match result {
                    CycleResult::Confirmed => "confirmed",
                    CycleResult::Missed => "missed",
                },
                "the duress reply's track closed without an effect".into(),
                None,
                None,
                Some(at),
            ),
        };
        summary.result = state.into();
        summary.closed_at = closed.map(format_instant);
        // A track that ended says so at its end; one still waiting is told by `Trace::duress`
        // alone, so the trace only grows as the clock moves.
        if let Some(end) = closed {
            self.track = Some(Track {
                since: at,
                stand_down: None,
            });
            self.ev(
                end,
                Some(k),
                node.as_deref(),
                "status",
                &format!("duress.track_{state}"),
                reason.clone(),
                None,
            );
            self.track = None;
        }
        debug_assert!(self.events[e0..].iter().all(|e| e.sealed));
        for x in &mut self.intents[i0..] {
            x.sealed = true;
        }
        self.duress = Some(DuressTrack {
            status: Status {
                state: state.into(),
                reason,
                cycle: Some(k),
                node,
                next_deadline: deadline.map(format_instant),
            },
            cycle: summary,
        });
    }

    /// On a duress reply's track, entry `i` as a stand-down the principal's key gave: a valid
    /// cancel or signed late reply, or a revocation the principal's key signed after the reply.
    /// Neither stops the track alone; the first is recorded as waiting for corroboration
    /// (review B3). True when the entry was one.
    fn track_stand_down(&mut self, k: u32, node: &str, i: usize) -> bool {
        let Some(track) = self.track else {
            return false;
        };
        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
        let said = match ev {
            Evidence::Revocation { verifier, .. } if self.log[i].by_principal && at >= track.since => {
                Some(format!("a revocation of {verifier} signed by the principal's key while a duress action is open: read as a stand-down"))
            }
            _ => match self.stand_down(k, ev, at) {
                Some(Ok((_, detail))) => Some(detail),
                Some(Err(code)) if code != "wrong_cycle" => {
                    self.refuse_stand_down(k, node, i, &code);
                    None
                }
                _ => None,
            },
        };
        let Some(detail) = said else {
            return false;
        };
        if track.stand_down.is_none() {
            self.track = Some(Track {
                stand_down: Some(at),
                ..track
            });
            self.ev(
                at,
                Some(k),
                Some(node),
                "accepted",
                "cancel.awaiting_corroboration",
                format!("{detail}: on a duress reply's track it stops the action only with the listed friends' corroboration"),
                Some(seq),
            );
        } else {
            self.ev(
                at,
                Some(k),
                Some(node),
                "ignored",
                "evidence.counted_once",
                "another stand-down while one waits for corroboration",
                Some(seq),
            );
        }
        true
    }

    /// An action that may not give its effect: the reason in the trace, a safe pause.
    #[allow(clippy::too_many_arguments)]
    fn refuse_effect(
        &mut self,
        k: u32,
        node: &str,
        at: Instant,
        summary: &mut CycleSummary,
        rule: &str,
        detail: String,
        reason: &str,
    ) -> End {
        self.ev(at, Some(k), Some(node), "violation", rule, detail, None);
        summary.path.push(Step {
            node: node.into(),
            kind: "action".into(),
            outcome: "refused".into(),
            at: format_instant(at),
        });
        End::Paused {
            node: node.into(),
            reason: reason.into(),
        }
    }

    /// One log entry read by an action with a corroborated stand-down: a stand-down waits for the
    /// listed friends' contact attestations for this cycle, and stops the action with the last
    /// one it needs.
    fn corroborated(&mut self, k: u32, node: &str, i: usize, c: &mut Corroboration) -> Option<End> {
        // An entry signed by a revoked key was refused when it came, and counts for nothing here.
        if !self.live(i) {
            return None;
        }
        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
        // On a duress reply's track a revocation the principal's key signed after the reply is
        // a stand-down too (review B3).
        let coerced = matches!(ev, Evidence::Revocation { .. })
            && self.log[i].by_principal
            && self.track.is_some_and(|t| at >= t.since);
        let said = if coerced {
            let Evidence::Revocation { verifier, .. } = ev else {
                unreachable!()
            };
            Some(Ok((
                "",
                format!("a revocation of {verifier} signed by the principal's key while a duress action is open: read as a stand-down"),
            )))
        } else {
            self.stand_down(k, ev, at)
        };
        match said {
            Some(Ok((_, detail))) if !c.pending => {
                c.pending = true;
                self.ev(
                    at,
                    Some(k),
                    Some(node),
                    "accepted",
                    "cancel.awaiting_corroboration",
                    format!(
                        "{detail}: it stops the action only with {} contact attestation(s) of the listed friends ({} so far)",
                        c.threshold,
                        c.contacts.len()
                    ),
                    Some(seq),
                );
            }
            Some(Ok(_)) => self.ev(
                at,
                Some(k),
                Some(node),
                "ignored",
                "evidence.counted_once",
                "another stand-down while one waits for corroboration",
                Some(seq),
            ),
            Some(Err(code)) if code != "wrong_cycle" => self.refuse_stand_down(k, node, i, &code),
            _ => {}
        }
        // Revocation data that comes later covers a contact it waited for.
        if matches!(ev, Evidence::RevocationStatus { .. }) {
            let waiting: Vec<(String, Instant)> =
                c.uncovered.iter().map(|(f, a)| (f.clone(), *a)).collect();
            for (friend, a) in waiting {
                if self.revocation_covered(a, at) {
                    c.uncovered.remove(&friend);
                    c.contacts.insert(friend.clone());
                    self.ev(
                        at,
                        Some(k),
                        Some(node),
                        "accepted",
                        "attestation.corroborates",
                        format!(
                            "{friend} attests contact, now covered by revocation data ({}/{})",
                            c.contacts.len(),
                            c.threshold
                        ),
                        Some(seq),
                    );
                }
            }
        }
        if let Evidence::Corroboration {
            friend,
            cycle,
            action,
            nonce,
            expires_at,
            signature,
        } = ev
        {
            if c.friends.contains(friend) || nonce == &c.nonce {
                let check = || -> Result<(), String> {
                    if !c.friends.contains(friend) {
                        return Err("not_registered_friend".into());
                    }
                    if *cycle != k {
                        return Err("wrong_cycle".into());
                    }
                    if action != node {
                        return Err("wrong_action".into());
                    }
                    if nonce != &c.nonce {
                        return Err("wrong_nonce".into());
                    }
                    if expires_at != &c.expires_at {
                        return Err("wrong_expiry".into());
                    }
                    let pk = &self
                        .plan
                        .verifier(friend)
                        .ok_or("unknown_verifier")?
                        .public_key;
                    let st = corroborate_statement(
                        &self.plan.id,
                        &self.digest,
                        k,
                        action,
                        nonce,
                        friend,
                        expires_at,
                    );
                    verify_statement(pk, &st, signature).map_err(|e| e.code().to_string())
                };
                match check() {
                    Err(code) => self.ev(
                        at,
                        Some(k),
                        Some(node),
                        "rejected",
                        &format!("evidence.rejected.{code}"),
                        format!("corroboration by {friend} rejected: {code}"),
                        Some(seq),
                    ),
                    Ok(()) if c.contacts.contains(friend) || c.uncovered.contains_key(friend) => {
                        self.ev(
                            at,
                            Some(k),
                            Some(node),
                            "ignored",
                            "evidence.counted_once",
                            format!("{friend} already corroborated; counted once"),
                            Some(seq),
                        )
                    }
                    // Under `revocation: required` a contact counts once complete revocation data
                    // covers it, like any other signed statement (review M3).
                    Ok(()) if self.revocation_required() && !self.revocation_covered(at, at) => {
                        c.uncovered.insert(friend.clone(), at);
                        self.ev(
                            at,
                            Some(k),
                            Some(node),
                            "ignored",
                            "evidence.revocation_unverified",
                            format!("{friend}'s corroboration waits for complete revocation data that covers it"),
                            Some(seq),
                        );
                    }
                    Ok(()) => {
                        c.contacts.insert(friend.clone());
                        self.ev(
                            at,
                            Some(k),
                            Some(node),
                            "accepted",
                            "attestation.corroborates",
                            format!(
                                "{friend} attests contact ({}/{})",
                                c.contacts.len(),
                                c.threshold
                            ),
                            Some(seq),
                        )
                    }
                }
            }
        }
        if c.pending && c.contacts.len() >= c.threshold {
            self.ev(
                at,
                Some(k),
                Some(node),
                "accepted",
                "cancel.corroborated",
                format!(
                    "{} listed friend(s) attest contact: the stand-down stops the action",
                    c.contacts.len()
                ),
                None,
            );
            return Some(End::Cancelled { at });
        }
        None
    }

    /// What the simulated carrier reported about an effect given at `he` (ADR 0019 decision 8).
    /// The first report decides; after `unclear` nothing is retried, after `failed` a declared
    /// fallback runs once, and a later acknowledgment of the first delivery is recorded.
    fn deliver(
        &mut self,
        k: u32,
        node: &str,
        id: &str,
        he: Instant,
        fallback: Option<&Fallback>,
        plain: bool,
    ) {
        let fb_id = effect_id(&self.digest, k, node, "simulated_fallback");
        let mut first: Option<DeliveryState> = None;
        let mut fell_back = false;
        // Reports on this run's other effects (a friend's escalation notice) are theirs.
        let others: BTreeSet<String> = (self.intents.iter())
            .filter(|i| i.effect_id != id)
            .map(|i| i.effect_id.clone())
            .collect();
        for i in self.log.partition_point(|e| e.at < he)..self.log.len() {
            let (seq, at) = (self.log[i].seq, self.log[i].at);
            let Evidence::Delivery { effect, state } = self.log[i].ev else {
                continue;
            };
            if others.contains(effect) && effect != &fb_id {
                continue;
            }
            let (rule, detail): (String, String) = if effect == id {
                let said = match (first, state) {
                    (None, DeliveryState::Acknowledged) => {
                        ("effect.acknowledged", "the carrier acknowledged the delivery")
                    }
                    (None, DeliveryState::Failed) => {
                        ("effect.delivery_failed", "the carrier reports that the delivery failed")
                    }
                    (None, DeliveryState::Unclear) => (
                        "effect.delivery_unclear",
                        "the carrier cannot say whether it arrived: no blind retry, waiting for reconciliation evidence",
                    ),
                    (Some(DeliveryState::Failed), DeliveryState::Acknowledged) if fell_back => (
                        "effect.delivered_twice",
                        "the first delivery was acknowledged after the fallback ran: delivered twice",
                    ),
                    (
                        Some(DeliveryState::Failed | DeliveryState::Unclear),
                        DeliveryState::Acknowledged,
                    ) => (
                        "effect.reconciled",
                        "a later acknowledgment reconciles the delivery",
                    ),
                    // Semantics 2: a failure reconciles an unclear delivery, and may start the
                    // fallback (review M5).
                    (Some(DeliveryState::Unclear), DeliveryState::Failed) if self.sem2 => (
                        "effect.delivery_failed",
                        "a later report reconciles the unclear delivery as failed",
                    ),
                    (Some(_), _) => (
                        "evidence.ignored.delivery_repeated",
                        "a later report changes nothing already decided",
                    ),
                };
                let reconciled_failed =
                    first == Some(DeliveryState::Unclear) && said.0 == "effect.delivery_failed";
                if reconciled_failed {
                    first = None;
                }
                let first_report = first.is_none();
                if said.0 == "effect.reconciled" {
                    first = Some(DeliveryState::Acknowledged);
                } else if first_report {
                    first = Some(*state);
                }
                let kind = if said.0.starts_with("evidence.ignored") {
                    "ignored"
                } else {
                    "accepted"
                };
                self.ev(
                    at,
                    Some(k),
                    Some(node),
                    kind,
                    said.0,
                    format!("{id}: {}", said.1),
                    Some(seq),
                );
                if first_report && *state == DeliveryState::Failed {
                    if let Some(fb) = fallback {
                        // A new effect with its own deadline, that re-reads the stand-downs
                        // received since the primary one started (review M5).
                        let within = (fb.within.as_deref())
                            .or(self.sem2.then_some(FALLBACK_WITHIN))
                            .and_then(|w| parse_span(w).ok());
                        if let Some(w) = within.filter(|w| at > he + w) {
                            self.ev(
                                at,
                                Some(k),
                                Some(node),
                                "ignored",
                                "effect.fallback_expired",
                                format!("{fb_id}: the failure came more than {} after the delivery started: no fallback", format_span(w)),
                                Some(seq),
                            );
                            continue;
                        }
                        let stood_down = self.sem2
                            && plain
                            && (self.log.partition_point(|e| e.at <= he)..i).any(|j| {
                                self.live(j)
                                    && matches!(
                                        self.stand_down(k, self.log[j].ev, self.log[j].at),
                                        Some(Ok(_))
                                    )
                            });
                        if stood_down {
                            self.ev(
                                at,
                                Some(k),
                                Some(node),
                                "ignored",
                                "effect.fallback_withheld",
                                format!("{fb_id}: a stand-down came after the effect and before its failure: no fallback"),
                                Some(seq),
                            );
                            continue;
                        }
                        fell_back = true;
                        self.intents.push(Intent {
                            effect_id: fb_id.clone(),
                            kind: "simulated_fallback".into(),
                            cycle: k,
                            node: node.into(),
                            at: format_instant(at),
                            recipients: fb.recipients.clone(),
                            document: fb.document.clone(),
                            reason: "fallback after a failed delivery: the same document to a subset of the recipients".into(),
                            sealed: false,
                        });
                        self.ev(
                            at,
                            Some(k),
                            Some(node),
                            "intent",
                            "effect.fallback",
                            format!("{fb_id}: the declared fallback for {id} (inert)"),
                            None,
                        );
                    }
                }
                continue;
            } else if fell_back && effect == &fb_id {
                let word = match state {
                    DeliveryState::Acknowledged => "acknowledged",
                    DeliveryState::Failed => "failed",
                    DeliveryState::Unclear => "unclear",
                };
                (
                    format!("effect.fallback_{word}"),
                    format!("{fb_id}: the fallback delivery is {word}"),
                )
            } else {
                (
                    "evidence.ignored.unknown_effect".into(),
                    format!("a delivery report for {effect}, which this run did not give"),
                )
            };
            let kind = if rule.starts_with("evidence.ignored") {
                "ignored"
            } else {
                "accepted"
            };
            self.ev(at, Some(k), Some(node), kind, &rule, detail, Some(seq));
        }
    }
}

/// What the principal's own device shows of a run (review B1): the plan's state and cycles, the
/// challenges it receives, the intents addressed to it, and what the trace says of the entries it
/// signed itself, never anything sealed. A duress reply leaves this view exactly as a
/// confirmation does; the tests hold it equal, stand-downs included.
pub fn principal_view(plan: &Plan, log: &[LogEntry], trace: &Trace) -> serde_json::Value {
    let principal = plan.principal.verifier.as_str();
    let own: BTreeSet<u64> = (log.iter())
        .filter(|e| match &e.evidence {
            Evidence::Response { verifier, .. } => verifier == principal,
            Evidence::Cancel { .. } | Evidence::Sos { .. } => true,
            _ => false,
        })
        .map(|e| e.seq)
        .collect();
    let events: Vec<&Event> = (trace.events.iter())
        .filter(|e| !e.sealed && e.evidence.is_none_or(|s| own.contains(&s)))
        .collect();
    let intents: Vec<&Intent> = (trace.intents.iter())
        .filter(|i| !i.sealed && i.recipients.iter().any(|r| r == principal))
        .collect();
    let challenges: Vec<&Request> = (trace.requests.iter())
        .filter(|r| matches!(r, Request::Challenge { .. }))
        .collect();
    serde_json::json!({
        "status": trace.status,
        "cycles": trace.cycles,
        "challenges": challenges,
        "intents": intents,
        "events": events,
    })
}

/// Evaluate a plan against an evidence log at virtual time `now`.
pub fn evaluate(plan: &Plan, log: &[LogEntry], now: Instant) -> Trace {
    let report = validate(plan);
    evaluate_with(plan, &report, log, now)
}

pub fn evaluate_with(plan: &Plan, report: &Report, log: &[LogEntry], now: Instant) -> Trace {
    let digest = report.digest.clone().unwrap_or_default();
    let mut ev = Ev {
        plan,
        digest: digest.clone(),
        policies: BTreeMap::new(),
        log: Vec::new(),
        raw_times: Vec::new(),
        events: Vec::new(),
        intents: Vec::new(),
        requests: Vec::new(),
        now,
        every: 0,
        first: 0,
        last_window: None,
        vouched: Vec::new(),
        accepted: BTreeMap::new(),
        challenges: BTreeMap::new(),
        sem2: plan.semantics() == 2,
        revoked: BTreeMap::new(),
        track: None,
        duress: None,
        window_closed: None,
    };
    let mut cycles: Vec<CycleSummary> = Vec::new();
    let status = (|| {
        if !report.ok {
            let msg = report
                .errors
                .iter()
                .map(|e| format!("{}: {}", e.code, e.message))
                .collect::<Vec<_>>()
                .join("; ");
            ev.ev(now, None, None, "status", "plan.invalid", msg.clone(), None);
            return Status {
                state: "invalid".into(),
                reason: msg,
                cycle: None,
                node: None,
                next_deadline: None,
            };
        }
        let NodeSpec::Schedule { every, first } = &plan.schedule().expect("validated").spec else {
            unreachable!()
        };
        ev.every = parse_span(every).expect("validated");
        ev.first = parse_instant(first).expect("validated");
        if report.authorization != AuthState::Valid {
            let why = match &report.authorization {
                AuthState::Missing => "missing".to_string(),
                AuthState::Invalid { reason } => reason.clone(),
                AuthState::Valid => unreachable!(),
            };
            ev.ev(
                ev.first.min(now),
                None,
                None,
                "status",
                "plan.unauthorized",
                format!(
                    "revision {} is not authorized by the principal ({why}): paused",
                    plan.revision
                ),
                None,
            );
            return Status {
                state: "paused".into(),
                reason: format!("unauthorized revision: {why}"),
                cycle: None,
                node: None,
                next_deadline: None,
            };
        }
        for p in &plan.policies {
            ev.policies
                .insert(p.id.clone(), Policy::load(&p.id, &p.source));
        }
        // Ingest: positions, monotonic receive times, duplicates, future entries.
        let mut last = i64::MIN;
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for (i, e) in log.iter().enumerate() {
            let at = match parse_instant(&e.at) {
                Ok(a) => a,
                Err(_) => {
                    ev.ev(
                        now,
                        None,
                        None,
                        "rejected",
                        "evidence.rejected.bad_time",
                        format!("entry {} has no valid receive time", e.seq),
                        Some(e.seq),
                    );
                    continue;
                }
            };
            if at > now {
                break;
            }
            // An entry earlier than the one accepted before it has no known receive time, as one
            // without a valid time has none: it never counts in an evidence position (I0494).
            if at >= last {
                ev.raw_times.push(at);
            }
            if e.seq != i as u64 {
                ev.ev(
                    at,
                    None,
                    None,
                    "rejected",
                    "evidence.rejected.bad_position",
                    format!("entry claims position {} at index {i}", e.seq),
                    Some(e.seq),
                );
                continue;
            }
            if at < last {
                ev.ev(
                    at,
                    None,
                    None,
                    "rejected",
                    "evidence.rejected.non_monotonic",
                    "receive time earlier than the previous entry: refused",
                    Some(e.seq),
                );
                continue;
            }
            last = at;
            let key =
                to_canonical(&serde_json::to_value(&e.evidence).expect("evidence serializes"))
                    .unwrap_or_default();
            // A stand-down and an SOS are never counted: the first one read in an open cycle acts.
            // So a repeat is not a duplicate. The earlier copy may have come before its cycle
            // opened, where nothing reads it, and dropping this one would leave the release
            // running or the call for help unheard. A health report is not counted either, and it
            // says more when it is received later: the same words may first have come too early. What a
            // person signs for one cycle is counted by the step that reads it, see `Ev::repeats`.
            let first = *seen.entry(key).or_insert(ev.log.len());
            let counted = !matches!(
                e.evidence,
                Evidence::Cancel { .. } | Evidence::Sos { .. } | Evidence::ChannelHealth { .. }
            ) && counted_by_a_step(&e.evidence).is_none();
            if first != ev.log.len() && counted {
                ev.ev(
                    at,
                    None,
                    None,
                    "ignored",
                    "evidence.duplicate",
                    format!(
                        "identical to an earlier entry ({}): counted once",
                        e.evidence.kind()
                    ),
                    Some(e.seq),
                );
                continue;
            }
            let defensive = matches!(
                e.evidence,
                Evidence::Revocation { .. }
                    | Evidence::RevocationStatus { .. }
                    | Evidence::Delivery { .. }
                    | Evidence::Corroboration { .. }
            );
            if defensive && !ev.sem2 {
                ev.ev(
                    at,
                    None,
                    None,
                    "ignored",
                    "evidence.ignored.needs_semantics_2",
                    format!("{} is read only under semantics 2", e.evidence.kind()),
                    Some(e.seq),
                );
                continue;
            }
            let principal = plan.principal.verifier.as_str();
            let mut by_principal = match &e.evidence {
                Evidence::Cancel { .. } | Evidence::Sos { .. } => true,
                Evidence::Response { verifier, .. } => verifier == principal,
                _ => false,
            };
            let mut revoked = None;
            if ev.sem2 {
                let refuse = |ev: &mut Ev, rule: &str, detail: String| {
                    ev.ev(at, None, None, "rejected", rule, detail, Some(e.seq));
                };
                // Text from the log reaches the trace only once the plan names it.
                if let Evidence::Delivery { effect, .. } = &e.evidence {
                    if !is_effect_id(effect) {
                        refuse(
                            &mut ev,
                            "evidence.rejected.malformed",
                            "a delivery report that names no effect id".into(),
                        );
                        continue;
                    }
                }
                if let Err(code) = ev.status_valid(&e.evidence) {
                    refuse(
                        &mut ev,
                        &format!("evidence.rejected.{code}"),
                        format!("revocation data rejected: {code}"),
                    );
                    continue;
                }
                let signed_by = match &e.evidence {
                    Evidence::Revocation {
                        verifier,
                        issued_at,
                        signature,
                    } => match ev.revocation_valid(verifier, issued_at, signature, at) {
                        Ok(true) => {
                            by_principal = true;
                            Some(principal)
                        }
                        Ok(false) => Some(verifier.as_str()),
                        Err(code) => {
                            let whom = match plan.verifier(verifier) {
                                Some(v) => v.id.clone(),
                                None => "a verifier the plan does not name".into(),
                            };
                            refuse(
                                &mut ev,
                                &format!("evidence.rejected.{code}"),
                                format!("revocation of {whom} rejected: {code}"),
                            );
                            continue;
                        }
                    },
                    other => signer(plan, other),
                };
                // A revoked key is refused for the rest of the plan, whatever it signs, except on
                // a duress reply's track that a revocation by the principal's key after the reply
                // does not bind (review B3).
                if let Some((who, r)) =
                    signed_by.and_then(|w| ev.revoked.get(w).map(|r| (w.to_string(), *r)))
                {
                    ev.ev(
                        at,
                        None,
                        None,
                        "rejected",
                        "evidence.rejected.revoked",
                        format!(
                            "{} signed by {who}, whose key was revoked",
                            e.evidence.kind()
                        ),
                        Some(e.seq),
                    );
                    revoked = Some(r);
                } else if let Evidence::Revocation { verifier, .. } = &e.evidence {
                    ev.revoked
                        .entry(verifier.clone())
                        .or_insert((at, by_principal));
                    ev.ev(
                        at,
                        None,
                        None,
                        "accepted",
                        "revocation.accepted",
                        format!("{verifier}'s key is revoked for the rest of the plan"),
                        Some(e.seq),
                    );
                }
            }
            ev.log.push(Entry {
                seq: e.seq,
                at,
                ev: &e.evidence,
                report: ChannelReport::read(&e.evidence),
                revoked,
                by_principal,
                first,
            });
        }
        let mut k = 0u32;
        let mut open = ev.first;
        let mut missed = 0u32;
        loop {
            if k >= MAX_CYCLES {
                return Status {
                    state: "paused".into(),
                    reason: format!("{MAX_CYCLES} cycles evaluated; split the log"),
                    cycle: Some(k),
                    node: None,
                    next_deadline: None,
                };
            }
            if open > now {
                return Status {
                    state: "awaiting".into(),
                    reason: format!("next cycle {k} opens"),
                    cycle: Some(k),
                    node: None,
                    next_deadline: Some(format_instant(open)),
                };
            }
            let mut summary = CycleSummary {
                cycle: k,
                opened_at: format_instant(open),
                path: vec![],
                result: "pending".into(),
                closed_at: None,
                deadlines: BTreeMap::new(),
            };
            ev.last_window = None;
            if missed == 0 {
                ev.vouched.clear();
            }
            let end = ev.run_cycle(k, open, missed, &mut summary);
            let st = match end {
                End::Pending {
                    node,
                    deadline,
                    why,
                } => {
                    cycles.push(summary);
                    return Status {
                        state: "awaiting".into(),
                        reason: why,
                        cycle: Some(k),
                        node: Some(node),
                        next_deadline: Some(format_instant(deadline)),
                    };
                }
                End::Paused { node, reason } => {
                    summary.result = "paused".into();
                    cycles.push(summary);
                    Some(Status {
                        state: "paused".into(),
                        reason,
                        cycle: Some(k),
                        node: Some(node),
                        next_deadline: None,
                    })
                }
                End::Effected { at } => {
                    summary.result = "effected".into();
                    summary.closed_at = Some(format_instant(at));
                    cycles.push(summary);
                    Some(Status {
                        state: "effected".into(),
                        reason: "the simulated effect was produced; the plan ends".into(),
                        cycle: Some(k),
                        node: None,
                        next_deadline: None,
                    })
                }
                End::Completed { result, at } => {
                    summary.result = match result {
                        CycleResult::Confirmed => "confirmed",
                        CycleResult::Missed => "missed",
                    }
                    .into();
                    summary.closed_at = Some(format_instant(at));
                    missed = if result == CycleResult::Confirmed {
                        0
                    } else {
                        missed + 1
                    };
                    cycles.push(summary);
                    open = ev.next_open(open, at);
                    // No step reads what comes before the next cycle opens. An outage in a missed
                    // cycle's window is noted here and acts where the next window ends without an
                    // answer, so the principal is asked once more before anything stops.
                    if missed > 0 {
                        for i in ev.entries_in(at, open) {
                            ev.note_outage(k, None, i);
                        }
                    }
                    None
                }
                End::Cancelled { at } => {
                    summary.result = "cancelled".into();
                    summary.closed_at = Some(format_instant(at));
                    ev.ev(
                        at,
                        Some(k),
                        None,
                        "outcome",
                        "cycle.stood_down",
                        format!("cycle {k} stood down by the principal"),
                        None,
                    );
                    missed = 0;
                    cycles.push(summary);
                    open = ev.next_open(open, at);
                    None
                }
            };
            if let Some(s) = st {
                return s;
            }
            k += 1;
        }
    })();
    ev.note_unread(&cycles);
    let mut order: Vec<(usize, Event)> = ev.events.into_iter().enumerate().collect();
    order.sort_by(|a, b| a.1.at.cmp(&b.1.at).then(a.0.cmp(&b.0)));
    let events: Vec<Event> = order.into_iter().map(|(_, e)| e).collect();
    let mut trace = Trace {
        schema: TRACE_SCHEMA.into(),
        plan: plan.id.clone(),
        revision: plan.revision,
        plan_digest: digest,
        now: format_instant(now),
        status,
        cycles,
        events,
        intents: ev.intents,
        requests: ev.requests,
        duress: ev.duress,
        trace_digest: String::new(),
    };
    let v = serde_json::to_value(&trace).expect("trace serializes");
    trace.trace_digest = sha256_tagged(to_canonical(&v).expect("integers only").as_bytes());
    trace
}

impl<'p> Ev<'p> {
    /// Names, at the time it came, a statement that no step read, so that its sender does not
    /// believe that it worked. A stand-down for a cycle that is not open stops nothing, whether it
    /// verifies or not (I0188), and one in a paused cycle is not named: that cycle is neither open
    /// nor closed, it waits for a person. An answer, an attestation or an acknowledgment for a cycle
    /// that is not open yet counts for nothing, and an early one silences no copy that comes in time
    /// (I0221). An attestation or an acknowledgment that came when the step that reads it was not
    /// open counts for nothing either, and if its cycle is closed already the name says so (I0232).
    /// What the trace already names (accepted, refused, after the effect) is not named again. Not
    /// named yet (I0492): an attestation or an acknowledgment that came after its step was over, an
    /// answer that came after its cycle closed and that no window read, and an answer after its
    /// window that does not verify. Like everything said on receipt a name stands before what was
    /// decided in the same second, and it says only what was true when the statement came, so a
    /// trace read later only grows.
    fn note_unread(&mut self, cycles: &[CycleSummary]) {
        // What a duress reply's sealed track said is not told to the principal: it is named
        // here as for any other run.
        let named: BTreeSet<u64> = (self.events.iter())
            .filter(|e| !e.sealed)
            .filter_map(|e| e.evidence)
            .collect();
        let when = |t: &str| parse_instant(t).expect("the trace's own time");
        let opened = |e: &Entry, cycle: u32| {
            let of_it = cycles.iter().find(|c| c.cycle == cycle);
            of_it.filter(|c| e.at >= when(&c.opened_at))
        };
        let closed = |e: &Entry, cycle: u32| {
            let at = opened(e, cycle).and_then(|c| c.closed_at.as_deref());
            at.is_some_and(|t| e.at >= when(t))
        };
        let unread: Vec<(usize, &str, String, String)> = (self.log.iter().enumerate())
            .filter(|(_, e)| !named.contains(&e.seq))
            .filter_map(|(i, e)| {
                let what = e.ev.kind();
                if let Some(cycle) = counted_by_a_step(e.ev) {
                    // Only a copy accepted before this one: a later one would change what is told.
                    let counted = self.accepted.get(&e.first).is_some_and(|&j| j < i);
                    let (rule, said) = if opened(e, cycle).is_none() && !counted {
                        let said = format!("{what} for cycle {cycle}, which is not open yet: nothing reads it");
                        ("evidence.ignored.cycle_not_open", said)
                    } else if e.first != i {
                        let but = if counted { "counted once" } else { "it adds nothing" };
                        let said = format!("identical to an earlier entry ({what}): {but}");
                        ("evidence.duplicate", said)
                    } else {
                        let said = self.before_its_step(e)?;
                        if closed(e, cycle) {
                            // Its step did not open in time for it, and its cycle is over.
                            let said = format!("{what} for cycle {cycle}, which is closed already: nothing reads it");
                            ("evidence.ignored.cycle_not_open", said)
                        } else {
                            ("evidence.ignored.step_not_open", said)
                        }
                    };
                    return Some((i, "ignored", rule.to_string(), said));
                }
                let Evidence::Cancel { cycle, .. } = e.ev else {
                    return None;
                };
                if let Err(code) = self.cancel_valid(*cycle, e.ev, e.at)? {
                    let said = format!("cancellation does not verify for cycle {cycle}");
                    return Some((i, "rejected", format!("evidence.rejected.{code}"), said));
                }
                let why = match opened(e, *cycle) {
                    Some(c) => {
                        let closed = when(c.closed_at.as_deref()?);
                        (e.at >= closed).then_some("is closed already")?
                    }
                    None => "is not open yet",
                };
                // Under semantics 2 a closed cycle may have a duress reply's sealed track, which
                // reads the stand-down itself; this note says only what the principal sees.
                let then = if self.sem2 && why == "is closed already" {
                    "the cycle stays as it closed"
                } else {
                    "it stops nothing"
                };
                let said = format!("the principal's signed stand-down for cycle {cycle}, which {why}: {then}");
                Some((i, "ignored", "cancel.cycle_not_open".into(), said))
            })
            .collect();
        let decided = std::mem::take(&mut self.events);
        for (i, kind, rule, detail) in unread {
            let (seq, at) = (self.log[i].seq, self.log[i].at);
            self.ev(at, None, None, kind, &rule, detail, Some(seq));
        }
        self.events.extend(decided);
    }

    /// Why an attestation or an acknowledgment was not read, when the step that reads it had not
    /// opened by the time it came (I0232): the friends asked with its nonce, or its round. Such a
    /// statement answers a request not made yet, so only a host whose clock was behind logs one;
    /// whether the step opens later is not known when it comes, so the name does not say. A step
    /// reads what comes in the second it opens; an answer is read by its window, which opens with
    /// its cycle.
    fn before_its_step(&self, e: &Entry) -> Option<String> {
        let when = |t: &str| parse_instant(t).expect("the trace's own time");
        let opened = |r: &Request| match (r, e.ev) {
            (
                Request::Escalation {
                    cycle,
                    nonce,
                    opened_at,
                    ..
                },
                Evidence::Attestation {
                    cycle: c, nonce: n, ..
                },
            ) => cycle == c && nonce == n && when(opened_at) <= e.at,
            (
                Request::Round {
                    cycle,
                    action,
                    round,
                    opened_at,
                    ..
                },
                Evidence::Ack {
                    cycle: c,
                    action: a,
                    round: n,
                    ..
                },
            ) => cycle == c && action == a && round == n && when(opened_at) <= e.at,
            _ => false,
        };
        if self.requests.iter().any(opened) {
            return None;
        }
        match e.ev {
            // Unread, it is not verified either, so the sender it claims is not repeated.
            Evidence::Attestation { cycle, .. } => Some(format!(
                "attestation for cycle {cycle}, which came when no friend had been asked for it: nothing reads it"
            )),
            Evidence::Ack { cycle, action, round, .. } => Some(format!(
                "acknowledgment for round {round} of {action} in cycle {cycle}, which came when that round was not open: nothing reads it"
            )),
            _ => None,
        }
    }

    /// The first schedule slot after `open` that is not before `closed`.
    fn next_open(&self, open: Instant, closed: Instant) -> Instant {
        let mut j = (open - self.first) / self.every + 1;
        while self.first + j * self.every < closed {
            j += 1;
        }
        self.first + j * self.every
    }
}
