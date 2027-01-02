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
//! - A reply that proves `gf.duress/v1` in a window that takes one opens a track of its own, walked
//!   from the window's `duress` edge and sealed: the cycle the principal sees goes on as after a
//!   confirmation ([`principal_view`]). One that comes after its window opens the track too, and
//!   the visible cycle takes it for an ordinary late reply. The replies of a run are walked in the
//!   order of the log once its cycles are, one help at a time: a reply that comes while help is under
//!   way joins it. A run gives at most one sealed guarded effect, and a notice at most once in a
//!   cycle; a reply that could only repeat what was given says so and starts nothing.
//! - The track reaches only what [`path_refusal`] lists (runtime invariant R1b), where a quorum
//!   counts only when it was met after the reply, and asks nobody again. What the principal's key signs there, a revocation among it, stops the action only
//!   together with the listed friends' corroboration.
//! - A revoked key signs nothing more that counts, and no threshold is lowered to fit who remains.
//!   Under `revocation: required` a friend's or a coordinator's word counts only when as many
//!   coordinators as an effect needs vouch for the moment it came; one that calls the data
//!   incomplete wins, until its own key is revoked. The words an effect stands on are counted again
//!   at the end of its hold, with every acknowledgment of the agreed round that came by its deadline
//!   from a coordinator who did not also vote to hold it.
//! - Silence before a guarded effect needs a healthy channel the principal's own key signs on.
//! - A late code stands nothing down, and a cancel names a challenge already issued and expires soon.

use crate::policy::{Ctx, CtxValue, Policy, PolicyError};
use algoglyph_kernels::cover::Cover;
use gf_model::canonical::{hex, sha256_tagged, to_canonical};
use gf_model::crypto::verify_statement;
use gf_model::proofs;
use gf_model::routes::{corroboration_after, leads};
use gf_model::time::{
    format_instant, format_span, parse_instant, parse_span, Instant, HEALTH_SETTLE, HOUR,
};
use gf_model::validate::{
    action_refusal, path_refusal, validate, AuthState, Report, NO_SIGNED_STAND_DOWN,
};
use gf_model::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const TRACE_SCHEMA: &str = "grand-finale.trace/v1";
pub const MAX_CYCLES: u32 = 520;
/// The rejection code of a late response made with a response key (ADR 0020): a passkey, a wallet
/// or an SSH key answers inside the window, and its answer after the window stands no cycle down.
pub const RESPONSE_KEY_LATE: &str = "response_key_cannot_stand_down";
/// The rejection code of a late reply by code under semantics 2: whoever holds the plan computes it.
pub const CODE_LATE: &str = "code_is_not_a_stand_down";
/// What a duress reply is told when all it could start was given before it.
const HELP_WAS_GIVEN: (&str, &str) = (
    "duress.help_was_given",
    "a duress reply after the effect it leads to was given: it is recorded and tells nobody anything more",
);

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
    /// Known to the evaluator alone: what a duress reply set in motion ([`principal_view`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sealed: bool,
}

/// What the runtime would do. Inert: the evaluator never executes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Intent {
    pub effect_id: String,
    /// `simulated_challenge`, `simulated_escalation_notice`, `simulated_release`, `simulated_notify`,
    /// `simulated_publish`, `simulated_safety_notice`, `simulated_grant_access`,
    /// `simulated_transfer_ownership`, `simulated_state_change`.
    pub kind: String,
    pub cycle: u32,
    pub node: String,
    pub at: String,
    pub recipients: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    pub reason: String,
    /// Given on a duress reply's track, known to the evaluator alone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sealed: bool,
}

/// What one duress reply set in motion (semantics 2): its own path, deadlines and state, apart from
/// the cycle the principal sees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DuressTrack {
    /// The window whose question the reply answered, in time or late.
    pub window: String,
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
        /// Asked on a duress reply's track, known to the evaluator and whom it asks.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        sealed: bool,
    },
    Round {
        cycle: u32,
        action: String,
        round: u32,
        evidence_position: u64,
        opened_at: String,
        deadline: String,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        sealed: bool,
    },
    /// The friends who can corroborate a stand-down of an action on a duress reply's track.
    Corroboration {
        cycle: u32,
        action: String,
        nonce: String,
        friends: Vec<String>,
        opened_at: String,
        expires_at: String,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        sealed: bool,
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
    /// The tracks in the order of the replies that opened them. One is open at a time, and none
    /// opens after one gave its effect.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub duress: Vec<DuressTrack>,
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
    /// Where the first identical entry stands in the log: here, unless this one repeats it.
    first: usize,
    /// The same as the principal's device can tell: a duress reply and an ordinary one with the same
    /// bindings are one there, so which of the two came twice shows nothing. `first` everywhere else.
    twin: usize,
    /// Whose key signed it, by its own word until a step verifies it; a revocation's signer is the
    /// one that verified. Read under semantics 2 only.
    signer: Option<&'a str>,
}

/// Evidence as the words that make two entries one.
fn entry_key(ev: &Evidence) -> String {
    to_canonical(&serde_json::to_value(ev).expect("evidence serializes")).unwrap_or_default()
}

/// Who signs a piece of evidence. A revocation names no signer: the ingest finds out.
fn signer<'a>(plan: &'a Plan, ev: &'a Evidence) -> Option<&'a str> {
    match ev {
        Evidence::Response { verifier, .. } => Some(verifier),
        Evidence::Attestation { friend, .. } | Evidence::Corroboration { friend, .. } => {
            Some(friend)
        }
        Evidence::Ack { coordinator, .. } => Some(coordinator),
        Evidence::RevocationStatus { issuer, .. } => Some(issuer),
        Evidence::Cancel { .. } | Evidence::Sos { .. } => Some(&plan.principal.verifier),
        Evidence::Revocation { .. }
        | Evidence::LinkFetch { .. }
        | Evidence::Activity { .. }
        | Evidence::ChannelHealth { .. }
        | Evidence::Malformed { .. } => None,
    }
}

/// A key taken away: where its revocation stands in the log, and whether the principal signed it.
struct Revoked<'a> {
    who: &'a str,
    position: usize,
    at: Instant,
    by_principal: bool,
}

/// A duress reply's track while it is walked.
struct Track {
    window: String,
    /// Where the reply stands in the log.
    reply: usize,
    /// The principal's key signed a stand-down on it, which waits for the friends.
    stood_down: bool,
}

/// The friends' side of a corroborated stand-down of one action.
struct Corroborating<'a> {
    friends: &'a [String],
    threshold: usize,
    nonce: String,
    expires_at: String,
    /// Who said they spoke with the principal and when, and whose word counts.
    came: BTreeMap<String, Instant>,
    counted: BTreeSet<String>,
}

/// Signed for one cycle and counted by the step that reads it: each person counts there once.
fn counted_by_a_step(ev: &Evidence) -> Option<u32> {
    match ev {
        Evidence::Response { cycle, .. }
        | Evidence::Attestation { cycle, .. }
        | Evidence::Ack { cycle, .. }
        | Evidence::Corroboration { cycle, .. } => Some(*cycle),
        _ => None,
    }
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
    /// The window's healthy prefix: AlgoGlyph's online interval cover (algorithms/interval-cover),
    /// whose reach is the instant up to which healthy reports cover the window without a gap,
    /// and whose waiting stretches begin after it. `None` for an empty window, which nothing has
    /// to cover.
    cover: Option<Cover<Instant>>,
    /// One report said the channel was not healthy, or not seen completely.
    failed: bool,
}

impl Observed {
    fn new(from: Instant, to: Instant) -> Self {
        Observed {
            from,
            to,
            cover: Cover::new(from, to).ok(),
            failed: false,
        }
    }

    /// Healthy and complete from the window's start up to here, without a gap.
    fn covered(&self) -> Instant {
        self.cover.as_ref().map_or(self.to, Cover::reach)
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
        // Cut at its receipt, never before its start: the stretch is never reversed, so the
        // cover takes it.
        let end = r.to.min(e.at).max(r.from);
        if let Some(cover) = &mut self.cover {
            cover
                .add(r.from, end)
                .expect("a stretch never cut before its start is not reversed");
        }
    }

    /// `Some(true)` when healthy reports cover the whole window, `Some(false)` when one report
    /// says otherwise, `None` while neither holds.
    fn said(&self) -> Option<bool> {
        if self.failed {
            return Some(false);
        }
        (self.covered() >= self.to).then_some(true)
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
    /// One of them has to be a channel the principal's own key signs on: a guarded effect may follow
    /// (semantics 2).
    signed: bool,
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

/// A window that takes a duress reply, as the cycle entered it: what a track of its starts from.
struct Agreed {
    cycle: u32,
    missed: u32,
    window: String,
    opened: Instant,
    challenge: ChallengeInfo,
    challenges: BTreeMap<String, ChallengeInfo>,
    path: Vec<(String, String, String)>,
}

/// The round of acknowledgments an action stands on: when each came, whose count now, and what the
/// round announced.
#[derive(Default)]
struct Agreement {
    came: BTreeMap<String, Instant>,
    proceed: BTreeSet<String>,
    /// Who voted to hold this round after it agreed: none of them stands in for one who leaves.
    held: BTreeSet<String>,
    round: u32,
    position: u64,
    deadline: Instant,
}

/// The attestations of no contact a met quorum stands on, and how many it needs.
struct Stood {
    came: BTreeMap<String, Instant>,
    need: usize,
}

#[derive(Clone)]
struct ChallengeInfo {
    nonce: String,
    purpose: String,
    channels: Vec<String>,
    expires: Instant,
    /// Its window takes a duress reply.
    duress: bool,
}

#[derive(Default)]
struct AttestResult {
    /// Who attested no contact, and when.
    no_contact: BTreeMap<String, Instant>,
    conflicted: BTreeSet<String>,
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
    /// The words a step has accepted: where their first copy stands, and the copy it accepted.
    accepted: BTreeMap<usize, usize>,
    /// The plan runs under semantics 2 (ADR 0019).
    sem2: bool,
    revoked: Vec<Revoked<'p>>,
    /// How many coordinators have to vouch for the revocation data of a moment.
    vouchers: usize,
    /// The quorums met on the way, in this cycle or on this track.
    stood: Vec<Stood>,
    /// The windows entered so far that take a duress reply.
    agreed: Vec<Agreed>,
    /// The duress reply's track being walked, if any.
    track: Option<Track>,
    /// The effects the tracks gave: the cycle and the action.
    given: Vec<(u32, &'p Node)>,
    duress: Vec<DuressTrack>,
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

    /// Whether this revocation binds here. One the principal's key signed after a duress reply does
    /// not on that reply's track: whoever forced the reply could force it too.
    fn binds(&self, r: &Revoked) -> bool {
        !(self.track.as_ref()).is_some_and(|t| r.by_principal && r.position > t.reply)
    }

    /// Whether `who`'s key was revoked by the instant `t`.
    fn revoked_by(&self, who: &str, t: Instant) -> bool {
        let of = |r: &&Revoked| r.who == who && r.at <= t;
        self.revoked.iter().filter(of).any(|r| self.binds(r))
    }

    /// Whether this entry is read: its key was not revoked before it came.
    fn live(&self, i: usize) -> bool {
        let of = |r: &&Revoked| r.position < i && Some(r.who) == self.log[i].signer;
        !self.revoked.iter().filter(of).any(|r| self.binds(r))
    }

    /// Whether revocation data received by `by` vouches for a word received at `a`, in a plan that
    /// asks for it: as many coordinators as an effect needs acknowledgments say that the data of that
    /// moment is complete, and none says that it is not. Data speaks of no moment after it came, and
    /// of none any more once its issuer's key is gone.
    fn covered(&self, a: Instant, by: Instant) -> bool {
        if !self.sem2 || self.plan.revocation != Some(RevocationPolicy::Required) {
            return true;
        }
        let mut vouched: BTreeSet<&str> = BTreeSet::new();
        for e in &self.log {
            let Evidence::RevocationStatus {
                issuer,
                from,
                to,
                complete,
                ..
            } = e.ev
            else {
                continue;
            };
            let speaks = parse_instant(from).is_ok_and(|f| f <= a)
                && parse_instant(to).is_ok_and(|t| a < t)
                && a <= e.at
                && e.at <= by;
            if !speaks || self.revoked_by(issuer, by) {
                continue;
            }
            if !complete {
                return false;
            }
            vouched.insert(issuer);
        }
        vouched.len() >= self.vouchers
    }

    /// Judge again whose word counts at `by`: revocation data may cover one that waited or take one
    /// back, and a key may be gone. Says who changed, and whether they count now.
    fn recount(
        &self,
        came: &BTreeMap<String, Instant>,
        counted: &mut BTreeSet<String>,
        by: Instant,
    ) -> Vec<(String, bool)> {
        let mut changed = Vec::new();
        for (who, a) in came {
            let counts = self.covered(*a, by) && !self.revoked_by(who, by);
            let was = counted.contains(who);
            if counts && !was {
                counted.insert(who.clone());
            } else if !counts && was {
                counted.remove(who);
            }
            if counts != was {
                changed.push((who.clone(), counts));
            }
        }
        changed
    }

    fn entries_in(&self, from: Instant, to: Instant) -> Vec<usize> {
        (0..self.log.len())
            .filter(|&i| self.log[i].at >= from && self.log[i].at < to && self.live(i))
            .collect()
    }

    /// Whether these words were accepted before, in an earlier copy or in this very entry, which the
    /// next step reads again when it starts in the second that ended the last one: they counted
    /// once, and stand nothing down. The earlier copy is the original. The model's `hasHeard` (`Eval.lean`) says
    /// the same only of the responses to one challenge inside a stand-down; for attestations,
    /// acknowledgments and copies across steps, `tests/early_entries.rs` is the evidence.
    fn counted_before(&self, i: usize) -> bool {
        let e = &self.log[i];
        counted_by_a_step(e.ev).is_some()
            && self.accepted.get(&self.copy_of(i)).is_some_and(|&j| j <= i)
    }

    /// Where the first copy of this entry stands. A duress reply's track tells it from an ordinary
    /// reply; the cycle the principal sees does not.
    fn copy_of(&self, i: usize) -> usize {
        match self.track {
            Some(_) => self.log[i].first,
            None => self.log[i].twin,
        }
    }

    /// Whether this step skips the entry: its words counted before, or this step has read them. A
    /// copy refused by another step, or read by none, silences none that comes in time (I0221).
    fn repeats(&self, i: usize, read: &mut BTreeSet<usize>) -> bool {
        let e = &self.log[i];
        self.counted_before(i)
            || (counted_by_a_step(e.ev).is_some() && !read.insert(self.copy_of(i)))
    }

    fn accept(&mut self, i: usize) {
        self.accepted.entry(self.copy_of(i)).or_insert(i);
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

    /// Whether a cancel received at `at` is the principal's signed stand-down for `cycle`. Under
    /// semantics 2 it names a challenge of the cycle issued by then, and expires within
    /// [`CANCEL_FRESH`]. The nonce alone would show nothing: it follows from the plan, so whoever
    /// holds the plan can have a cancel signed long before the challenge goes out.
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
        let st = if self.sem2 {
            let (Some(nonce), Some(expires_at)) = (nonce, expires_at) else {
                return Some(Err("needs_nonce_and_expiry".into()));
            };
            let issued = |r: &Request| {
                matches!(r, Request::Challenge { cycle: c, nonce: n, opened_at, .. }
                    if *c == cycle && n == nonce && parse_instant(opened_at).is_ok_and(|o| o <= at))
            };
            if !self.requests.iter().any(issued) {
                return Some(Err("challenge_not_issued".into()));
            }
            match parse_instant(expires_at) {
                Err(_) => return Some(Err("bad_time".into())),
                Ok(e) if e < at => return Some(Err("expired".into())),
                Ok(e) if e > at + CANCEL_FRESH => return Some(Err("expires_too_late".into())),
                Ok(_) => cancel_statement_v2(&self.plan.id, &self.digest, cycle, nonce, expires_at),
            }
        } else if nonce.is_some() || expires_at.is_some() {
            // Nobody signed them here, so they are not read as if somebody had.
            return Some(Err("needs_semantics_2".into()));
        } else {
            cancel_statement(&self.digest, cycle)
        };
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
    /// nothing, and the trace says so. Under semantics 2 the same goes for a late code. A duress
    /// reply is told as the confirmation it looks like.
    fn stand_down(
        &self,
        cycle: u32,
        ev: &Evidence,
        at: Instant,
    ) -> Option<Result<(&'static str, &'static str), String>> {
        match ev {
            Evidence::Cancel { .. } => Some(self.cancel_valid(cycle, ev, at)?.map(|_| {
                (
                    "cancel.stand_down",
                    "the principal's signed stand-down for this cycle",
                )
            })),
            Evidence::Response {
                verifier, channel, ..
            } => {
                let ok = self
                    .challenges
                    .values()
                    .any(|ch| self.check_response(cycle, ch, ev).is_ok());
                if !ok {
                    None
                } else if *verifier != self.plan.principal.verifier {
                    Some(Err(RESPONSE_KEY_LATE.into()))
                } else if self.sem2
                    && self.plan.channel(channel).map(|c| c.proof) == Some(ResponseProof::Code)
                {
                    Some(Err(CODE_LATE.into()))
                } else {
                    Some(Ok(("evidence.accepted.late_confirmation", "a valid response to this cycle's challenge arrived after the window: it stands the cycle down")))
                }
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
        let short = (self.vouched.iter())
            .find(|v| v.channels.len() < v.need || v.signed && !self.signs_on(&v.channels))?;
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

    /// Whether the principal's own key signs on one of these channels.
    fn signs_on<'c>(&self, channels: impl IntoIterator<Item = &'c String>) -> bool {
        let signs = |c: &String| self.plan.channel(c).is_some_and(|c| self.plan.signs(c));
        channels.into_iter().any(signs)
    }

    /// Whether silence in this window can lead to a guarded effect.
    fn silence_hands_over(&self, window: &str) -> bool {
        let guarded = |n: &&Node| matches!(&n.spec, NodeSpec::Action { effect, .. } if effect.class().guarded());
        (self.plan.nodes.iter().filter(guarded)).any(|a| leads(self.plan, window, "elapsed", &a.id))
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
        let told = (self.events.iter().rev())
            .take_while(|e| e.at == second)
            .any(|e| e.evidence == Some(seq) && e.sealed == self.track.is_some());
        if told {
            return;
        }
        let rule = format!("evidence.rejected.{code}");
        let detail = match code {
            RESPONSE_KEY_LATE => {
                "a response key answers inside the window only: its late answer stands no cycle down"
            }
            CODE_LATE => {
                "whoever holds the plan can compute a code: under semantics 2 a late one stands nothing down"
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

    /// Check a reply against one challenge of `cycle`: its channel, who answers, every binding, then
    /// its proof, first as a confirmation and, where the window takes one, as a duress reply. Both
    /// answer `Ok`; the second value says that it was a duress reply. A code proves no duress, for
    /// whoever holds the plan computes the code of any statement.
    fn check_response(
        &self,
        cycle: u32,
        ch: &ChallengeInfo,
        ev: &Evidence,
    ) -> Result<(String, bool), String> {
        let Evidence::Response {
            channel,
            cycle: c,
            nonce,
            purpose,
            verifier,
            expires_at,
            ..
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
        if expires_at != &format_instant(ch.expires) {
            return Err("wrong_expiry".into());
        }
        Ok((channel.clone(), self.reply_says(ev, ch.duress)?))
    }

    /// Whether the proof of this reply holds over what it says itself: `false` for a confirmation,
    /// `true` for a duress reply where its window `agreed` one.
    fn reply_says(&self, ev: &Evidence, agreed: bool) -> Result<bool, String> {
        let Evidence::Response {
            channel,
            cycle,
            nonce,
            purpose,
            verifier,
            expires_at,
            proof,
        } = ev
        else {
            unreachable!()
        };
        let chan = self.plan.channel(channel).ok_or("unknown_channel")?;
        let key = self.plan.verifier(verifier);
        let proves = |duress: bool| {
            let statement = [response_statement, duress_statement][usize::from(duress)];
            let st = statement(
                &self.plan.id,
                &self.digest,
                *cycle,
                purpose,
                nonce,
                channel,
                verifier,
                expires_at,
            );
            proofs::verify(key, chan, &st, proof).map_err(|e| e.code().to_string())
        };
        match proves(false) {
            Err(code) if agreed && chan.proof != ResponseProof::Code => {
                proves(true).map(|_| true).map_err(|_| code)
            }
            said => said.map(|_| false),
        }
    }

    /// The bindings of a reply whose window takes a duress reply and whose proof holds as one or as
    /// a confirmation, without the proof that tells which. `None` for anything else.
    fn seen_from_outside(&self, ev: &Evidence) -> Option<String> {
        let mut bare = ev.clone();
        let Evidence::Response {
            cycle,
            nonce,
            purpose,
            proof,
            ..
        } = &mut bare
        else {
            return None;
        };
        let agreed = |n: &Node| {
            matches!(&n.spec, NodeSpec::Window { challenge, duress: true, .. }
                if derive_nonce(&self.digest, *cycle, challenge, purpose) == *nonce)
        };
        if !self.sem2 || !self.plan.nodes.iter().any(agreed) {
            return None;
        }
        proof.clear();
        self.reply_says(ev, true).ok().map(|_| entry_key(&bare))
    }

    /// Whether this is a duress reply to a challenge of the cycle being evaluated, in time or not.
    fn says_duress(&self, cycle: u32, ev: &Evidence) -> bool {
        matches!(ev, Evidence::Response { .. })
            && (self.challenges.values())
                .any(|ch| matches!(self.check_response(cycle, ch, ev), Ok((_, true))))
    }

    /// Whether a revocation received at `at` verifies, and who signed it: the key it revokes, or
    /// the principal for a friend's or a coordinator's. It is fresh for [`REVOCATION_FRESH`].
    fn revocation_valid(
        &self,
        verifier: &str,
        issued_at: &str,
        signature: &str,
        at: Instant,
    ) -> Result<&'p str, String> {
        let plan = self.plan;
        let v = plan.verifier(verifier).ok_or("unknown_verifier")?;
        let issued = parse_instant(issued_at).map_err(|_| "bad_time")?;
        if at < issued {
            return Err("not_yet_valid".into());
        }
        if at - issued > REVOCATION_FRESH {
            return Err("expired".into());
        }
        let st = revoke_statement(&plan.id, verifier, issued_at);
        let signed = |k: &Verifier| {
            verify_statement(&k.public_key, &st, signature).map_err(|e| e.code().to_string())
        };
        match signed(v) {
            Ok(()) => Ok(&v.id),
            Err(code) if v.role == Role::Principal => Err(code),
            Err(_) => {
                let principal = plan.verifier(&plan.principal.verifier).expect("validated");
                signed(principal).map(|()| principal.id.as_str())
            }
        }
    }

    /// Whether a coordinator some action of the plan asks signed this revocation data and its times can
    /// be read.
    fn status_valid(
        &self,
        issuer: &str,
        from: &str,
        to: &str,
        complete: bool,
        signature: &str,
    ) -> Result<(), String> {
        let v = self.plan.verifier(issuer).ok_or("unknown_verifier")?;
        if v.role != Role::Coordinator {
            return Err("not_registered_coordinator".into());
        }
        let asks = |n: &Node| matches!(&n.spec, NodeSpec::Action { coordination, .. } if coordination.coordinators.iter().any(|c| c == issuer));
        if !self.plan.nodes.iter().any(asks) {
            return Err("coordinator_not_named".into());
        }
        if parse_instant(from).is_err() || parse_instant(to).is_err() {
            return Err("bad_time".into());
        }
        let st = revocation_status_statement(&self.plan.id, issuer, from, to, complete);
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
        // Each channel once: one named twice is still one way to the person.
        let mut said: Vec<(String, Observed)> = channels
            .iter()
            .enumerate()
            .filter(|(i, c)| !channels[..*i].contains(c))
            .map(|(_, c)| c)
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
        self.stood.clear();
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

    /// Walk the plan from `node` at `t`, along the path taken so far: a cycle from its schedule, or
    /// a duress reply's track from the window's `duress` edge.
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
            let asks = matches!(n.spec, NodeSpec::Challenge { .. } | NodeSpec::Window { .. });
            if self.track.is_some() && asks {
                return self.refuse(
                    k,
                    &node,
                    t,
                    summary,
                    "invariant.r1b",
                    "nobody is asked again on a path through duress",
                    "invariant R1b refused the step",
                );
            }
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
                        let window = plan.window_of(&node);
                        let expires =
                            t + window.map_or(0, |(_, d)| parse_span(d).expect("validated"));
                        self.challenges.insert(
                            node.clone(),
                            ChallengeInfo {
                                nonce: nonce.clone(),
                                purpose: purpose.clone(),
                                channels: channels.clone(),
                                expires,
                                duress: self.sem2
                                    && window.is_some_and(|(w, _)| {
                                        matches!(w.spec, NodeSpec::Window { duress: true, .. })
                                    }),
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
                    ..
                } => {
                    let dur = parse_span(duration).expect("validated");
                    let (ws, we) = (t, t + dur);
                    summary
                        .deadlines
                        .insert(format!("{node}.window_end"), format_instant(we));
                    let Some(ch) = self.challenges.get(challenge).cloned() else {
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
                    if we != ch.expires {
                        // The validator refuses such a plan; here nothing is counted as silence.
                        self.ev(
                            t,
                            Some(k),
                            Some(&node),
                            "violation",
                            "window.no_challenge",
                            "the challenge was issued for a window that ends at another time",
                            None,
                        );
                        return self.route(k, &node, "unknown", t, &mut path, summary);
                    }
                    let ch = &ch;
                    // Its tracks are walked once every cycle has been (`Ev::walk_tracks`).
                    if ch.duress {
                        self.agreed.push(Agreed {
                            cycle: k,
                            missed,
                            window: node.clone(),
                            opened: ws,
                            challenge: ch.clone(),
                            challenges: self.challenges.clone(),
                            path: path.clone(),
                        });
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
                                match self.check_response(k, ch, ev) {
                                    // A duress reply reads here as the confirmation it looks like.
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
                                        // A late reply to an earlier question of this cycle stands
                                        // it down here as it does after the window.
                                        let code = match self.stand_down(k, ev, at) {
                                            Some(Ok((rule, why))) => {
                                                self.accept(i);
                                                self.ev(
                                                    at,
                                                    Some(k),
                                                    Some(&node),
                                                    "accepted",
                                                    rule,
                                                    why,
                                                    Some(seq),
                                                );
                                                return End::Cancelled { at };
                                            }
                                            Some(Err(late)) => late,
                                            None => code,
                                        };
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
                    // What a revoked key signed was refused when it came; the window counts it too.
                    rejected += (0..self.log.len())
                        .filter(|&i| self.log[i].at >= ws && self.log[i].at < we)
                        .filter(|&i| self.by_principal(i) && !self.live(i))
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
                        let well: BTreeSet<String> = (said.iter())
                            .filter(|(_, o)| o.said() == Some(true))
                            .map(|(c, _)| c.clone())
                            .collect();
                        let healthy = well.len();
                        // Before a guarded effect the person had to have a way to stop it: a code
                        // that comes late stops nothing under semantics 2.
                        let signed = self.sem2
                            && self.signs_on(&ch.channels)
                            && self.silence_hands_over(&node);
                        let unheard = signed && !self.signs_on(&well);
                        let mut detail = format!(
                            "no confirmation; channels verified healthy and complete for the whole window: {}/{} ({} needed); activity {activity}, rejected {rejected}",
                            healthy,
                            ch.channels.len(),
                            need
                        );
                        // What an operator has to repair: whose reports are missing, and from when.
                        for (c, o) in said.iter().filter(|(_, o)| o.said().is_none()) {
                            let covered = format_instant(o.covered());
                            detail.push_str(&format!("; {c} has no report from {covered} on"));
                        }
                        if unheard {
                            detail.push_str("; no channel to stand the plan down on was healthy for the whole window");
                        }
                        self.last_window =
                            Some((healthy as i64, ch.channels.len() as i64, activity, rejected));
                        if healthy >= need && !unheard {
                            self.vouched.push(Vouched {
                                cycle: k,
                                node: node.clone(),
                                from: ws,
                                to: we,
                                channels: well,
                                need,
                                signed,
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
                            // Hours too many to count in seconds are outside the bounds too.
                            Ok(h) if h.checked_mul(HOUR).is_some_and(|s| lo <= s && s <= hi) => {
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
                    // A friend whose key is gone is asked nothing more. No threshold follows suit.
                    let friends: Vec<String> = (friends.iter())
                        .filter(|f| !self.revoked_by(f, es))
                        .cloned()
                        .collect();
                    // On a duress reply's track a contact is no easier to come by than the
                    // corroboration it could stand in for.
                    let need = match &self.track {
                        Some(_) => corroboration_after(plan, &node).max(*contact_threshold),
                        None => *contact_threshold,
                    } as usize;
                    // A duress reply's track asks at a time of its own, so the same friends may be
                    // asked twice in a cycle, each time until another end.
                    let end = format_instant(ee);
                    if !self.requests.iter().any(|r| matches!(r, Request::Escalation { cycle, node: n2, expires_at, .. } if *cycle == k && n2 == &node && *expires_at == end)) {
                        self.requests.push(Request::Escalation { cycle: k, node: node.clone(), nonce: nonce.clone(), friends: friends.clone(), opened_at: format_instant(es), expires_at: end, sealed: self.track.is_some() });
                        self.intents.push(Intent {
                            effect_id: effect_id(&self.digest, k, &node, "simulated_escalation_notice"),
                            kind: "simulated_escalation_notice".into(),
                            cycle: k,
                            node: node.clone(),
                            at: format_instant(es),
                            recipients: friends.clone(),
                            document: None,
                            reason: format!("escalation to {} registered friend(s) until {}", friends.len(), format_instant(ee)),
                            sealed: self.track.is_some(),
                        });
                        self.ev(es, Some(k), Some(&node), "request", "attestation.escalated", format!("registered friends asked to attest until {}", format_instant(ee)), None);
                    }
                    let mut seen: BTreeMap<String, (Observation, Instant)> = BTreeMap::new();
                    let mut res = AttestResult::default();
                    let mut contact_at = None;
                    let mut read = BTreeSet::new();
                    for i in self.entries_in(es, ee) {
                        if self.repeats(i, &mut read) {
                            continue;
                        }
                        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
                        if self.track.is_some() {
                            self.note_track_stand_down(k, &node, i);
                            // Revocation data may cover a contact that waited for it.
                            if matches!(ev, Evidence::RevocationStatus { .. })
                                && self.contacts(&seen, &res, at) >= need
                            {
                                contact_at = Some(at);
                                break;
                            }
                        }
                        match self.stand_down_now(k, ev, at) {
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
                                Some((prev, _)) if prev == observation => {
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
                                    seen.insert(friend.clone(), (*observation, at));
                                    match observation {
                                        Observation::NoContact => {
                                            res.no_contact.insert(friend.clone(), at);
                                            self.ev(at, Some(k), Some(&node), "accepted", "attestation.no_contact", format!("{friend} attests no contact (basis recorded as digest only)"), Some(seq));
                                        }
                                        Observation::Contact => {
                                            self.ev(at, Some(k), Some(&node), "accepted", "attestation.contact", format!("{friend} attests deliberate contact with the principal"), Some(seq));
                                            if self.contacts(&seen, &res, at) >= need {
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
                            format!("{need} friend contact attestation(s) close the cycle"),
                            None,
                        );
                        "contact".into()
                    } else if ee > self.now {
                        return End::Pending {
                            node: node.clone(),
                            deadline: ee,
                            why: "waiting for friends' attestations".into(),
                        };
                    } else if self.track.is_some()
                        && self.contacts(&seen, &res, ee) < need
                        && contacts(&seen, &res).count() >= need
                    {
                        // Enough friends say that they spoke with the person, and nothing shows that
                        // their keys are still theirs: neither a contact nor its absence.
                        self.ev(
                            ee,
                            Some(k),
                            Some(&node),
                            "outcome",
                            "evidence.revocation_unverified",
                            "no complete revocation data covers the contact attestations: unknown",
                            None,
                        );
                        return self.route(k, &node, "unknown", ee, &mut path, summary);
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
                    let gone = listed.iter().filter(|f| self.revoked_by(f, t)).count() as i64;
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
                        (None, Some(_)) if gone > 0 && friends - gone < need => {
                            self.ev(
                                t,
                                Some(k),
                                Some(&node),
                                "outcome",
                                "quorum.too_few_eligible",
                                format!("{} eligible friend(s) after revocation, {need} required: the threshold is never lowered", friends - gone),
                                None,
                            );
                            "unknown".into()
                        }
                        (None, Some(r)) => {
                            let here = |f: &&String| !self.revoked_by(f, t);
                            let said = r.no_contact.keys().filter(here).count() as i64;
                            let have = self.standing(&r.no_contact, t) as i64;
                            if have < need && said >= need {
                                self.ev(
                                    t,
                                    Some(k),
                                    Some(&node),
                                    "outcome",
                                    "evidence.revocation_unverified",
                                    format!("complete revocation data covers {have} attestation(s) of no contact, {need} required: unknown"),
                                    None,
                                );
                                "unknown".into()
                            } else if have >= need {
                                self.stood.push(Stood {
                                    came: r.no_contact.clone(),
                                    need: need as usize,
                                });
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
                    stand_down,
                } => {
                    path.push((node.clone(), kind.into(), String::new()));
                    let rule = stand_down.as_ref();
                    return self.action(k, n, effect, coordination, hold, rule, t, &path, summary);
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

    /// A step a runtime invariant refuses: the reason in the trace, and a safe pause.
    #[allow(clippy::too_many_arguments)]
    fn refuse(
        &mut self,
        k: u32,
        node: &str,
        at: Instant,
        summary: &mut CycleSummary,
        rule: &str,
        detail: &str,
        reason: &str,
    ) -> End {
        self.ev(at, Some(k), Some(node), "violation", rule, detail, None);
        summary.path.push(Step {
            node: node.into(),
            kind: self.plan.node(node).map_or("", |n| n.spec.kind()).into(),
            outcome: "refused".into(),
            at: format_instant(at),
        });
        End::Paused {
            node: node.into(),
            reason: reason.into(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn action(
        &mut self,
        k: u32,
        action: &'p Node,
        effect: &Effect,
        coord: &Coordination,
        hold: &str,
        stand_down: Option<&'p StandDown>,
        t: Instant,
        path: &[(String, String, String)],
        summary: &mut CycleSummary,
    ) -> End {
        let node = action.id.as_str();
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
        let reply = path
            .iter()
            .position(|(_, kind, o)| kind == "window" && o == "duress");
        let duress = reply.is_some();
        // Friends who met before the reply said nothing about it: their quorum is not the one after it.
        let after = reply.is_some_and(|i| {
            path[i..]
                .iter()
                .any(|(_, kind, o)| kind == "quorum" && o == "met")
        });
        let flags = elapsed as u8
            | (met as u8) << 1
            | (unknown as u8) << 2
            | (sos as u8) << 3
            | (duress as u8) << 4
            | (after as u8) << 5;
        // The validator asks the same of every path to the action.
        let unsigned = self.sem2
            && effect.class().guarded()
            && !self.challenges.keys().any(|c| self.plan.stands_down(c));
        let refused = path_refusal(effect, flags)
            .or_else(|| action_refusal(self.plan, action, flags))
            .or(unsigned.then_some(NO_SIGNED_STAND_DOWN));
        let duress_notice = matches!(
            effect,
            Effect::SafetyNotice {
                reason: NoticeReason::Duress,
                ..
            }
        );
        let s1b = (duress && !sos) || duress_notice;
        if let Some((code, message)) = refused {
            let (rule, detail, reason) = match code {
                "unsafe_path" => (
                    "invariant.r1",
                    "an action needs window→elapsed and quorum→met with no unknown on its path",
                    "invariant R1 refused the action",
                ),
                "class_boundary" if !s1b => (
                    "invariant.class_boundary",
                    message,
                    "the class boundary refused the action",
                ),
                "unsafe_notice_path" if !s1b => {
                    ("invariant.r1a", message, "invariant R1a refused the notice")
                }
                "class_boundary" | "unsafe_notice_path" => {
                    ("invariant.r1b", message, "invariant R1b refused the action")
                }
                _ => (
                    "invariant.semantics_2",
                    message,
                    "semantics 2 refused the action",
                ),
            };
            return self.refuse(k, node, t, summary, rule, detail, reason);
        }
        if self.track.is_some() && self.spent(k, action) {
            return self.refuse(
                k,
                node,
                t,
                summary,
                HELP_WAS_GIVEN.0,
                HELP_WAS_GIVEN.1,
                "a duress reply already gave this effect",
            );
        }
        let ack = parse_span(&coord.ack_window).expect("validated");
        let hold = parse_span(hold).expect("validated");
        let mut friends = match stand_down {
            Some(StandDown::Corroborated { friends, threshold }) if self.sem2 => {
                let last = t + ack * i64::from(coord.rounds) + hold;
                Some(self.ask_to_corroborate(k, node, friends, *threshold, t, last))
            }
            _ => None,
        };
        // The first log entry the rounds did not read.
        let mut unread = 0;
        let mut agreed_at = None;
        // The round the agreement stands on.
        let mut stands = Agreement::default();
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
                sealed: self.track.is_some(),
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
            let mut came: BTreeMap<String, Instant> = BTreeMap::new();
            let mut disputed = None;
            let mut read = BTreeSet::new();
            for i in self.entries_in(open, deadline) {
                if self.repeats(i, &mut read) {
                    continue;
                }
                let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
                unread = i + 1;
                if let Some(c) = friends.as_mut() {
                    if let Some(stopped) = self.corroborated(k, node, i, c) {
                        return stopped;
                    }
                }
                match self.stand_down_now(k, ev, at) {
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
                if let Some(paused) = self.outage(k, node, i, summary) {
                    return paused;
                }
                // A server that disagrees or votes hold fails the round, but not the principal's
                // right to stop it: the rest of the round is still read for a stand-down.
                if disputed.is_some() {
                    continue;
                }
                if matches!(ev, Evidence::RevocationStatus { .. }) {
                    self.count_acks(k, node, i, &came, &mut proceed, coord.threshold);
                    if proceed.len() as u32 >= coord.threshold {
                        agreed_at = Some(at);
                        break;
                    }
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
                    ..
                } = ev
                else {
                    continue;
                };
                if *cycle != k || action != node || *round != r {
                    continue;
                }
                if let Err(code) = self.ack_valid(coord, ev) {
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
                let to = |r: &Request| {
                    matches!(r, Request::Round { cycle: c, action: a, round: n, evidence_position: p, deadline: d, .. }
                        if c == cycle && a == action && n == round && p == evidence_position && d == dl)
                };
                let here = *evidence_position == pos && dl == &format_instant(deadline);
                if !here && self.requests.iter().any(to) {
                    // Help asked for again in one cycle opens rounds of the same number: an answer to
                    // the earlier ones disputes nothing now.
                    self.ev(
                        at,
                        Some(k),
                        Some(node),
                        "ignored",
                        "coordination.another_round",
                        format!("{coordinator} acknowledged a round that is over"),
                        Some(seq),
                    );
                    continue;
                }
                if !here {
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
                came.entry(coordinator.clone()).or_insert(at);
                self.count_acks(k, node, i, &came, &mut proceed, coord.threshold);
                if !proceed.contains(coordinator) {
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
                if proceed.len() as u32 >= coord.threshold {
                    agreed_at = Some(at);
                    break;
                }
            }
            if agreed_at.is_some() {
                stands = Agreement {
                    came,
                    proceed,
                    held: BTreeSet::new(),
                    round: r,
                    position: pos,
                    deadline,
                };
                break;
            }
            let count = format!("{}/{} acknowledgments", proceed.len(), coord.threshold);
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
        // The end of the hold is inside: a tie goes to the stop.
        let held =
            self.log.partition_point(|e| e.at < agreed)..self.log.partition_point(|e| e.at <= he);
        for i in held.start.min(unread)..held.end {
            if i >= unread {
                self.stands_too(k, node, i, coord, &mut stands);
            }
            let stopped = match friends.as_mut() {
                Some(c) if i >= unread => self.corroborated(k, node, i, c),
                None if i >= held.start => self.stop_among(k, node, i..i + 1, summary),
                _ => None,
            };
            if let Some(stopped) = stopped {
                return stopped;
            }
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
        // The person may have asked to stop it, and it can no longer be told whether friends vouch
        // for them: nothing is given on that.
        let asked = self.track.as_ref().is_some_and(|tr| tr.stood_down);
        if let Some(c) = friends.filter(|_| asked) {
            // A friend the principal's key revoked before the reply cannot vouch either, but whoever
            // holds that key made it so, and gains nothing by it.
            let gave_up = |f: &&String| {
                let own = |r: &Revoked| r.who == f.as_str() && !r.by_principal && r.at <= he;
                self.revoked.iter().any(own)
            };
            let here = |f: &&String| !self.revoked_by(f, he);
            let left = c.friends.iter().filter(|f| !gave_up(f)).count();
            let came = c.came.keys().filter(here).count();
            if left < c.threshold || came >= c.threshold {
                return self.refuse(
                    k,
                    node,
                    he,
                    summary,
                    "cancel.corroboration_undecided",
                    "a stand-down waits for friends whose keys are revoked or not covered by revocation data: unknown, safe pause",
                    "a stand-down can no longer be corroborated",
                );
            }
        }
        // A word counts until the effect is given: a key given up in the hold, or data called
        // incomplete there, takes back the acknowledgment or the attestation it stood on.
        let Agreement {
            came, mut proceed, ..
        } = stands;
        self.recount(&came, &mut proceed, he);
        let short = |s: &Stood| self.standing(&s.came, he) < s.need;
        if proceed.len() < coord.threshold as usize || self.stood.iter().any(short) {
            return self.refuse(
                k,
                node,
                he,
                summary,
                "hold.word_taken_back",
                "fewer acknowledgments or attestations of no contact count at the end of the hold than the plan needs: unknown, safe pause",
                "a word the effect stood on no longer counts",
            );
        }
        // Without the principal's own key nobody could answer or stand down, so silence proves
        // nothing. A notice that contact was lost may still go: it claims no more than that.
        if !duress && effect.class().guarded() && self.revoked_by(&self.plan.principal.verifier, he)
        {
            return self.refuse(
                k,
                node,
                he,
                summary,
                "principal.revoked",
                "the principal's own key is revoked, so silence proves nothing: unknown, safe pause",
                "the principal's key is revoked",
            );
        }
        let guarded = if duress {
            "a signed duress reply, friends' quorum met, coordinators agreed, hold passed without a corroborated stand-down"
        } else {
            "window elapsed healthy, friends' quorum met, coordinators agreed, hold passed without stand-down"
        };
        let (kind, recipients, document, reason) = match effect {
            Effect::SimulatedRelease {
                document,
                recipients,
            } => (
                "simulated_release",
                recipients.clone(),
                Some(document.clone()),
                guarded,
            ),
            Effect::SimulatedNotify { recipients, .. } => {
                ("simulated_notify", recipients.clone(), None, guarded)
            }
            // A delegation or state change (I0302): its resource, access and purpose stay in the
            // plan, where the connector reads them; the intent names who receives it.
            Effect::GrantAccess { .. }
            | Effect::TransferOwnership { .. }
            | Effect::ChangeState { .. } => (
                effect.intent_kind(),
                effect.recipients().to_vec(),
                None,
                guarded,
            ),
            Effect::SimulatedPublish { document } => (
                "simulated_publish",
                Vec::new(),
                Some(document.clone()),
                guarded,
            ),
            Effect::SafetyNotice { recipients, reason } => (
                "simulated_safety_notice",
                recipients.clone(),
                None,
                reason.message(),
            ),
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
            sealed: self.track.is_some(),
        });
        if self.track.is_some() {
            self.given.push((k, action));
        }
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
        // A stand-down received after the effect is recorded, never rewrites history.
        let mut read = BTreeSet::new();
        for i in self.log.partition_point(|e| e.at <= he)..self.log.len() {
            let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
            let stops = self.live(i) && matches!(self.stand_down(k, ev, at), Some(Ok(_)));
            let again = self.track.is_some() && self.says_duress(k, ev);
            if self.repeats(i, &mut read) || !stops || again {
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

    /// Whether a coordinator this action names signed this acknowledgment.
    fn ack_valid(&self, coord: &Coordination, ev: &Evidence) -> Result<(), String> {
        let Evidence::Ack {
            coordinator,
            cycle,
            action,
            round,
            evidence_position,
            deadline,
            vote,
            signature,
        } = ev
        else {
            unreachable!()
        };
        if !coord.coordinators.contains(coordinator) {
            return Err("not_registered_coordinator".into());
        }
        let v = self.plan.verifier(coordinator).ok_or("unknown_verifier")?;
        let st = ack_statement(
            &self.digest,
            *cycle,
            action,
            *round,
            *evidence_position,
            deadline,
            coordinator,
            *vote,
        );
        verify_statement(&v.public_key, &st, signature).map_err(|e| e.code().to_string())
    }

    /// One log entry read in the hold for another acknowledgment of the round that agreed, in time for
    /// its deadline (semantics 2). The effect then stands on more words than it needs, and one key
    /// given up in the hold takes only its own away. Whoever votes to hold that round, before or after
    /// saying proceed, stands in for nobody; the round itself has agreed and stays agreed.
    fn stands_too(
        &mut self,
        k: u32,
        node: &str,
        i: usize,
        coord: &Coordination,
        a: &mut Agreement,
    ) {
        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
        let Evidence::Ack {
            coordinator,
            cycle,
            action,
            round,
            evidence_position,
            deadline,
            vote,
            ..
        } = ev
        else {
            return;
        };
        let same = *cycle == k
            && action == node
            && *round == a.round
            && *evidence_position == a.position
            && deadline == &format_instant(a.deadline);
        let reads = self.sem2 && at < a.deadline && self.live(i) && !self.counted_before(i);
        let settled = a.proceed.contains(coordinator) || a.held.contains(coordinator);
        if !same || !reads || settled || self.ack_valid(coord, ev).is_err() {
            return;
        }
        if *vote == Vote::Hold {
            self.accept(i);
            a.held.insert(coordinator.clone());
            a.came.remove(coordinator);
            self.ev(
                at,
                Some(k),
                Some(node),
                "rejected",
                "coordination.hold",
                format!("{coordinator} votes hold on the round that agreed: it stands in for nobody who leaves"),
                Some(seq),
            );
            return;
        }
        if a.came.contains_key(coordinator) {
            return;
        }
        self.accept(i);
        a.came.insert(coordinator.clone(), at);
        self.ev(
            at,
            Some(k),
            Some(node),
            "accepted",
            "coordination.ack_in_hold",
            format!("{coordinator} acknowledges the round that already agreed: the effect stands on it too"),
            Some(seq),
        );
    }

    /// Whether a key of the principal's signed this entry, a response key among them.
    fn by_principal(&self, i: usize) -> bool {
        let v = self.log[i].signer.and_then(|s| self.plan.verifier(s));
        v.is_some_and(|v| v.role == Role::Principal)
    }

    /// What stops a cycle at once. Nothing does on a duress reply's track, where
    /// [`Ev::note_track_stand_down`] reads the principal's word instead.
    fn stand_down_now(
        &self,
        k: u32,
        ev: &Evidence,
        at: Instant,
    ) -> Option<Result<(&'static str, &'static str), String>> {
        match self.track {
            Some(_) => None,
            None => self.stand_down(k, ev, at),
        }
    }

    /// How many friends say, as of `by`, that they spoke with the principal. On a duress reply's
    /// track only a word that revocation data covers counts; elsewhere a contact only ever keeps the
    /// plan from acting, so it needs none.
    fn contacts(
        &self,
        seen: &BTreeMap<String, (Observation, Instant)>,
        res: &AttestResult,
        by: Instant,
    ) -> usize {
        contacts(seen, res)
            .filter(|a| self.track.is_none() || self.covered(*a, by))
            .count()
    }

    /// How many of these friends' words count at `by`.
    fn standing(&self, came: &BTreeMap<String, Instant>, by: Instant) -> usize {
        let mut counted = BTreeSet::new();
        self.recount(came, &mut counted, by);
        counted.len()
    }

    /// Count the coordinators whose acknowledgment stands at log entry `i`, and say who joined or
    /// dropped out.
    fn count_acks(
        &mut self,
        k: u32,
        node: &str,
        i: usize,
        came: &BTreeMap<String, Instant>,
        proceed: &mut BTreeSet<String>,
        threshold: u32,
    ) {
        let (seq, at) = (self.log[i].seq, self.log[i].at);
        for (who, counts) in self.recount(came, proceed, at) {
            let (kind, rule, detail) = if counts {
                let detail = format!("{who} acknowledges ({}/{threshold})", proceed.len());
                ("accepted", "coordination.ack", detail)
            } else {
                let detail = format!("{who}'s acknowledgment no longer counts: its key is revoked or the revocation data is incomplete");
                ("rejected", "coordination.ack_withdrawn", detail)
            };
            self.ev(at, Some(k), Some(node), kind, rule, detail, Some(seq));
        }
    }

    /// Find every duress reply, in time or late, and walk what each sets in motion, in the order they
    /// came. It runs after the cycles, for a track changes nothing in them, and a reply to an old
    /// question may come while a later cycle is open. While help is under way another reply joins it:
    /// two tracks would answer each other's rounds and give one effect twice. Help that ended, with a
    /// notice or with nothing, can be asked for again.
    fn walk_tracks(&mut self) {
        let agreed = std::mem::take(&mut self.agreed);
        let mut replies: Vec<(usize, &Agreed)> = Vec::new();
        for a in &agreed {
            let mut heard = BTreeSet::new();
            for i in self.log.partition_point(|e| e.at < a.opened)..self.log.len() {
                let e = &self.log[i];
                let asks = self.live(i)
                    && matches!(e.ev, Evidence::Response { .. })
                    && matches!(
                        self.check_response(a.cycle, &a.challenge, e.ev),
                        Ok((_, true))
                    );
                if asks && heard.insert(e.first) {
                    replies.push((i, a));
                }
            }
        }
        replies.sort_by_key(|(i, _)| *i);
        // What a visible cycle took is not taken from a track; what one track took no later one takes.
        let accepted = std::mem::take(&mut self.accepted);
        let mut under_way = Instant::MIN;
        for (i, a) in replies {
            let (seq, at) = (self.log[i].seq, self.log[i].at);
            if at >= under_way && !self.all_spent(a) {
                under_way = self.open_track(a, i);
                continue;
            }
            let (rule, detail) = if at < under_way {
                ("duress.help_is_under_way", "another duress reply while help is under way: it joins that help and starts none of its own")
            } else {
                HELP_WAS_GIVEN
            };
            self.events.push(Event {
                at: format_instant(at),
                cycle: Some(a.cycle),
                node: Some(a.window.clone()),
                kind: "accepted".into(),
                rule: rule.into(),
                detail: detail.into(),
                evidence: Some(seq),
                sealed: true,
            });
        }
        self.accepted = accepted;
    }

    /// Whether a duress reply can give this effect no more: a guarded one is given once in a run, and
    /// a notice once in a cycle, for the same notice again would be one effect with one id.
    fn spent(&self, k: u32, action: &Node) -> bool {
        let guarded = |n: &Node| matches!(&n.spec, NodeSpec::Action { effect, .. } if effect.class().guarded());
        (self.given.iter())
            .any(|(c, n)| (*c == k && n.id == action.id) || (guarded(n) && guarded(action)))
    }

    /// Whether every effect this reply could lead to is spent, so that nobody is asked for nothing.
    fn all_spent(&self, a: &Agreed) -> bool {
        let mut led = (self.plan.nodes.iter())
            .filter(|n| matches!(n.spec, NodeSpec::Action { .. }))
            .filter(|n| leads(self.plan, &a.window, "duress", &n.id))
            .peekable();
        led.peek().is_some() && led.all(|n| self.spent(a.cycle, n))
    }

    /// Walk the track of the duress reply at log position `i`: the path from the window's `duress`
    /// edge, apart from the cycle the principal sees. All it says is sealed. Returns until when it is
    /// under way: for good while it waits.
    fn open_track(&mut self, a: &Agreed, i: usize) -> Instant {
        let (k, missed, window) = (a.cycle, a.missed, a.window.as_str());
        let (seq, at) = (self.log[i].seq, self.log[i].at);
        // A duress reply stands on no silence and on no quorum met before it, and the
        // challenges asked after its window are not read for the track.
        self.vouched.clear();
        self.stood.clear();
        self.challenges = a.challenges.clone();
        self.last_window = None;
        self.track = Some(Track {
            window: window.into(),
            reply: i,
            stood_down: false,
        });
        self.accept(i);
        let (rule, detail) = if at < a.challenge.expires {
            ("evidence.accepted.duress_reply", "the reply agreed beforehand for duress: it proves only that this signal came for this challenge")
        } else {
            ("evidence.accepted.late_duress_reply", "the reply agreed beforehand for duress, after its window: it asks for help as one in time does")
        };
        self.ev(
            at,
            Some(k),
            Some(window),
            "accepted",
            rule,
            detail,
            Some(seq),
        );
        self.ev(
            at,
            Some(k),
            Some(window),
            "outcome",
            "window.duress",
            "a duress notice may follow, or a simulated release or notify after the friends' quorum, and nothing else",
            None,
        );
        let mut summary = CycleSummary {
            cycle: k,
            opened_at: format_instant(at),
            path: vec![],
            result: String::new(),
            closed_at: None,
            deadlines: BTreeMap::new(),
        };
        let mut path = a.path.clone();
        let end = match self.next(k, window, "duress", at, &mut path, &mut summary) {
            Ok(to) => self.walk(k, missed, to, at, path, &mut summary),
            Err(end) => end,
        };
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
                "the track of the duress reply closed without an effect".into(),
                None,
                None,
                Some(at),
            ),
        };
        // A pause is over where its last step is: what comes after it can ask again.
        let paused = summary
            .path
            .last()
            .map_or(at, |s| parse_instant(&s.at).expect("the trace's own time"));
        let until = match state {
            "awaiting" => Instant::MAX,
            _ => closed.unwrap_or(paused),
        };
        summary.result = state.into();
        summary.closed_at = closed.map(format_instant);
        // A track that still waits is told by `Trace::duress` alone, so the events only grow.
        if let Some(end) = closed {
            let rule = format!("duress.track_{state}");
            self.ev(
                end,
                Some(k),
                Some(window),
                "status",
                &rule,
                reason.clone(),
                None,
            );
        }
        self.track = None;
        self.duress.push(DuressTrack {
            window: window.into(),
            status: Status {
                state: state.into(),
                reason,
                cycle: Some(k),
                node,
                next_deadline: deadline.map(format_instant),
            },
            cycle: summary,
        });
        until
    }

    /// Read log entry `i` on a duress reply's track for a word of the principal's key that would
    /// stop it: a cancel, a signed late reply, or a revocation of any key. It stops nothing by
    /// itself and waits for the friends. A second duress reply asks for no stop. Both callers have
    /// passed over what a revoked key signed and what counted before.
    fn note_track_stand_down(&mut self, k: u32, node: &str, i: usize) {
        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
        let said = match ev {
            Evidence::Revocation { .. } if self.by_principal(i) => {
                "a revocation the principal's key signed while the track is open"
            }
            _ if self.says_duress(k, ev) => return,
            _ => match self.stand_down(k, ev, at) {
                Some(Ok(_)) => "a stand-down the principal's key signed",
                Some(Err(code)) if code != "wrong_cycle" => {
                    self.refuse_stand_down(k, node, i, &code);
                    return;
                }
                _ => return,
            },
        };
        self.accept(i);
        let waits = self.track.as_mut().expect("read on a track only");
        let (kind, rule, detail) = if std::mem::replace(&mut waits.stood_down, true) {
            (
                "ignored",
                "evidence.counted_once",
                "another stand-down while one waits for the friends".to_string(),
            )
        } else {
            (
                "accepted",
                "cancel.awaiting_corroboration",
                format!("{said}: it stops the action only with the listed friends' corroboration"),
            )
        };
        self.ev(at, Some(k), Some(node), kind, rule, detail, Some(seq));
    }

    /// Ask the friends an action lists whether they spoke with the principal, until `last`.
    fn ask_to_corroborate<'f>(
        &mut self,
        k: u32,
        node: &str,
        friends: &'f [String],
        threshold: u32,
        t: Instant,
        last: Instant,
    ) -> Corroborating<'f> {
        let window = self.track.as_ref().map_or("", |tr| &tr.window);
        let nonce = derive_nonce(&self.digest, k, node, &format!("corroboration {window}"));
        let expires_at = format_instant(last);
        self.requests.push(Request::Corroboration {
            cycle: k,
            action: node.into(),
            nonce: nonce.clone(),
            friends: friends.to_vec(),
            opened_at: format_instant(t),
            expires_at: expires_at.clone(),
            sealed: self.track.is_some(),
        });
        self.ev(
            t,
            Some(k),
            Some(node),
            "request",
            "corroboration.requested",
            format!(
                "a stand-down stops this action only with {threshold} of {} friend(s) who spoke with the principal, until {expires_at}",
                friends.len()
            ),
            None,
        );
        Corroborating {
            friends,
            threshold: threshold as usize,
            nonce,
            expires_at,
            came: BTreeMap::new(),
            counted: BTreeSet::new(),
        }
    }

    /// One log entry read by an action with a corroborated stand-down. It stops once the
    /// principal's key asked for it and enough listed friends vouch, in either order.
    fn corroborated(&mut self, k: u32, node: &str, i: usize, c: &mut Corroborating) -> Option<End> {
        if !self.live(i) || self.counted_before(i) {
            return None;
        }
        self.note_track_stand_down(k, node, i);
        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
        if let Evidence::Corroboration {
            friend,
            cycle,
            action,
            nonce,
            expires_at,
            signature,
        } = ev
        {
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
                let v = self.plan.verifier(friend).ok_or("unknown_verifier")?;
                let st = corroborate_statement(&self.digest, k, action, nonce, friend, expires_at);
                verify_statement(&v.public_key, &st, signature).map_err(|e| e.code().to_string())
            };
            match check() {
                Err(code) => self.ev(
                    at,
                    Some(k),
                    Some(node),
                    "rejected",
                    &format!("evidence.rejected.{code}"),
                    format!("corroboration rejected: {code}"),
                    Some(seq),
                ),
                Ok(()) => {
                    self.accept(i);
                    c.came.entry(friend.clone()).or_insert(at);
                    if !self.covered(at, at) {
                        self.ev(
                            at,
                            Some(k),
                            Some(node),
                            "ignored",
                            "evidence.revocation_unverified",
                            format!(
                                "{friend}'s word waits for complete revocation data that covers it"
                            ),
                            Some(seq),
                        );
                    }
                }
            }
        }
        for (who, counts) in self.recount(&c.came, &mut c.counted, at) {
            let (kind, rule) = if counts {
                ("accepted", "corroboration.counted")
            } else {
                ("rejected", "corroboration.withdrawn")
            };
            let detail = format!(
                "{who} spoke with the principal ({}/{})",
                c.counted.len(),
                c.threshold
            );
            self.ev(at, Some(k), Some(node), kind, rule, detail, Some(seq));
        }
        let asked = self.track.as_ref().is_some_and(|tr| tr.stood_down);
        if !asked || c.counted.len() < c.threshold {
            return None;
        }
        self.ev(
            at,
            Some(k),
            Some(node),
            "accepted",
            "cancel.corroborated",
            format!(
                "{} listed friend(s) vouch: the stand-down stops the action",
                c.counted.len()
            ),
            None,
        );
        Some(End::Cancelled { at })
    }
}

/// When each friend who attests a contact, and nothing else, said so.
fn contacts<'s>(
    seen: &'s BTreeMap<String, (Observation, Instant)>,
    res: &'s AttestResult,
) -> impl Iterator<Item = Instant> + 's {
    seen.iter()
        .filter(|(f, (o, _))| *o == Observation::Contact && !res.conflicted.contains(*f))
        .map(|(_, (_, at))| *at)
}

/// What the principal's own device shows of a run: the plan's state and cycles, the challenges, the
/// intents addressed to the principal, and what was said of the entries the principal signed. Never
/// anything sealed: a duress reply leaves this view as a confirmation does, in time or late. The words
/// others give a track stand in the same log, so an entry is named by its place among the principal's
/// own, and a text that counts the log is left out.
pub fn principal_view(plan: &Plan, log: &[LogEntry], trace: &Trace) -> serde_json::Value {
    let mine = |who: &str| {
        plan.verifier(who)
            .is_some_and(|v| v.role == Role::Principal)
    };
    let own: BTreeMap<u64, usize> = (log.iter())
        .filter(|e| signer(plan, &e.evidence).is_some_and(mine))
        .enumerate()
        .map(|(n, e)| (e.seq, n))
        .collect();
    let counts = [
        "coordination.round_opened",
        "evidence.rejected.bad_position",
        "evidence.rejected.bad_time",
    ];
    let events = (trace.events.iter())
        .filter(|e| !e.sealed && e.evidence.is_none_or(|s| own.contains_key(&s)))
        .map(|e| {
            let mut shown = e.clone();
            shown.evidence = e.evidence.map(|s| own[&s] as u64);
            if counts.contains(&e.rule.as_str()) {
                shown.detail.clear();
            }
            shown
        });
    let intents =
        (trace.intents.iter()).filter(|i| !i.sealed && i.recipients.iter().any(|r| mine(r)));
    let challenges = (trace.requests.iter()).filter(|r| matches!(r, Request::Challenge { .. }));
    serde_json::json!({
        "status": trace.status,
        "cycles": trace.cycles,
        "challenges": challenges.collect::<Vec<_>>(),
        "intents": intents.collect::<Vec<_>>(),
        "events": events.collect::<Vec<_>>(),
    })
}

/// The most acknowledgments any effect of the plan needs.
fn most_acknowledgments(plan: &Plan) -> usize {
    let needs = plan.nodes.iter().filter_map(|n| match &n.spec {
        NodeSpec::Action { coordination, .. } => Some(coordination.threshold as usize),
        _ => None,
    });
    needs.max().unwrap_or(1)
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
        revoked: Vec::new(),
        vouchers: most_acknowledgments(plan),
        stood: Vec::new(),
        agreed: Vec::new(),
        track: None,
        given: Vec::new(),
        duress: Vec::new(),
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
        let mut seen: BTreeMap<_, usize> = BTreeMap::new();
        let mut twins: BTreeMap<_, usize> = BTreeMap::new();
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
            let key = entry_key(&e.evidence);
            // A stand-down and an SOS are never counted: the first one read in an open cycle acts.
            // So a repeat is not a duplicate. The earlier copy may have come before its cycle
            // opened, where nothing reads it, and dropping this one would leave the release
            // running or the call for help unheard. A health report is not counted either, and it
            // says more when it is received later: the same words may first have come too early. What a
            // person signs for one cycle is counted by the step that reads it, see `Ev::repeats`.
            let first = *seen.entry(key).or_insert(ev.log.len());
            let counted = !matches!(
                e.evidence,
                Evidence::Cancel { .. }
                    | Evidence::Sos { .. }
                    | Evidence::ChannelHealth { .. }
                    | Evidence::Revocation { .. }
                    | Evidence::RevocationStatus { .. }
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
            let signer = match ev.ingest_signer(e, at) {
                Ok(signer) => signer,
                Err(code) => {
                    ev.ev(
                        at,
                        None,
                        None,
                        "rejected",
                        &format!("evidence.rejected.{code}"),
                        format!("{} rejected: {code}", e.evidence.kind()),
                        Some(e.seq),
                    );
                    continue;
                }
            };
            let looks = ev.seen_from_outside(&e.evidence);
            let twin = looks.map_or(first, |words| *twins.entry(words).or_insert(ev.log.len()));
            ev.log.push(Entry {
                seq: e.seq,
                at,
                ev: &e.evidence,
                report: ChannelReport::read(&e.evidence),
                first,
                twin,
                signer,
            });
            ev.note_revocation(ev.log.len() - 1);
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
    ev.walk_tracks();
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
        // What a sealed track said of the principal's own entries is not told to the principal, so
        // here they are named as in any other run.
        let own: BTreeSet<u64> = (0..self.log.len())
            .filter(|&i| self.by_principal(i))
            .map(|i| self.log[i].seq)
            .collect();
        let named: BTreeSet<u64> = (self.events.iter())
            .filter_map(|e| e.evidence.filter(|s| !e.sealed || !own.contains(s)))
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
                    let counted = self.accepted.get(&e.twin).is_some_and(|&j| j < i);
                    let (rule, said) = if opened(e, cycle).is_none() && !counted {
                        let said = format!("{what} for cycle {cycle}, which is not open yet: nothing reads it");
                        ("evidence.ignored.cycle_not_open", said)
                    } else if e.twin != i {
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
                // A closed cycle may have a sealed track that reads this stand-down. The note is the
                // same with one and without, so it is true of both and tells nobody which.
                let then = if self.sem2 && why == "is closed already" {
                    "that cycle stays as it closed"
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
            (
                Request::Corroboration {
                    nonce, opened_at, ..
                },
                Evidence::Corroboration { nonce: n, .. },
            ) => nonce == n && when(opened_at) <= e.at,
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
            Evidence::Corroboration { cycle, .. } => Some(format!(
                "corroboration for cycle {cycle}, which came when nobody had been asked for it: nothing reads it"
            )),
            _ => None,
        }
    }

    /// Who signed an entry, as far as its receipt can tell: a revocation and revocation data are
    /// verified here, where no step has to read them; the rest says who it claims to be from.
    fn ingest_signer(&self, e: &'p LogEntry, at: Instant) -> Result<Option<&'p str>, String> {
        if !self.sem2 {
            return Ok(None);
        }
        match &e.evidence {
            Evidence::Revocation {
                verifier,
                issued_at,
                signature,
            } => {
                return Ok(Some(
                    self.revocation_valid(verifier, issued_at, signature, at)?,
                ))
            }
            Evidence::RevocationStatus {
                issuer,
                from,
                to,
                complete,
                signature,
            } => self.status_valid(issuer, from, to, *complete, signature)?,
            _ => {}
        }
        Ok(signer(self.plan, &e.evidence))
    }

    /// Refuse the log entry just taken when its key was revoked before; otherwise, when it is a
    /// revocation, take the key away. A revoked key revokes nobody but itself: the principal's
    /// revocation binds on no track that a duress reply opened before it, and must not keep a person
    /// from giving up their own key there.
    fn note_revocation(&mut self, i: usize) {
        let (seq, at, ev) = (self.log[i].seq, self.log[i].at, self.log[i].ev);
        let Some(signer) = self.log[i].signer else {
            return;
        };
        let by_principal = signer == self.plan.principal.verifier;
        let gone = |r: &Revoked, who: &str| r.who == who;
        let itself = matches!(ev, Evidence::Revocation { verifier, .. } if verifier == signer);
        if let Evidence::Revocation { verifier, .. } = ev {
            if (self.revoked.iter()).any(|r| gone(r, verifier) && r.by_principal == by_principal) {
                let said = "that key is revoked already: nothing changes";
                self.ev(
                    at,
                    None,
                    None,
                    "ignored",
                    "evidence.duplicate",
                    said,
                    Some(seq),
                );
                return;
            }
        }
        if !itself && self.revoked.iter().any(|r| gone(r, signer)) {
            let said = format!("{} signed by {signer}, whose key was revoked", ev.kind());
            self.ev(
                at,
                None,
                None,
                "rejected",
                "evidence.rejected.revoked",
                said,
                Some(seq),
            );
        } else if let Evidence::Revocation { verifier, .. } = ev {
            self.revoked.push(Revoked {
                who: verifier,
                position: i,
                at,
                by_principal,
            });
            let said = format!("{verifier}'s key is revoked for the rest of the plan");
            self.ev(
                at,
                None,
                None,
                "accepted",
                "revocation.accepted",
                said,
                Some(seq),
            );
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
