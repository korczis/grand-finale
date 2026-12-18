//! `safety_evaluate(session, log, now)` (I0138): the session's lifecycle, its alerts and its
//! observation status from one replay of its log, deterministic like the plan engine.
//!
//! The log holds signals ([`super::signal`]), geo observations ([`super::observe`]) and stop
//! requests, each with the host's sequence number and receive time. The replay walks host time
//! from the start to `now` (at the latest the expiry). At one instant, evidence is taken before
//! the clock, so a completion that arrives on the second of a deadline counts.
//!
//! - **Deadlines.** One every `checkin.cadence_s` after the start while it is before
//!   `expected_at`, then `expected_at` itself. An intermediate deadline opens challenge `n` and is
//!   answered by a check-in for that challenge; the last is answered only by a completion. An
//!   unanswered deadline sends a reminder to the subject after `reminder_after_s` and alerts the
//!   recipients (overdue) after `escalate_after_s`. A deadline that comes while an earlier one is
//!   unanswered is folded into it, so missed check-ins never stack alerts.
//! - **SOS.** A verified SOS alerts the recipients at once and keeps the session escalating until
//!   it ends.
//! - **Incident candidate.** It waits `stop.cancel_grace_s` for a dismissal or a check-in, then
//!   alerts the recipients as a candidate. A dismissal names the candidate it dismisses.
//! - **Heartbeat.** With `checkin.heartbeat_s`, no contact from an observer for that long makes
//!   the session `paused_unknown`; for `escalate_after_s` more, the recipients are told that
//!   contact could not be established. Contact restored clears both; what was sent stays sent.
//! - **Geography.** [`super::track::geo_evaluate`] decides it. A stale, unavailable or revoked
//!   position makes a session with geofences `paused_unknown` until the next accepted fix. A
//!   route deviation makes it `attention` and tells the recipients; a return into the corridor
//!   clears it. An arrival is recorded and never resolves anything: only the subject's
//!   completion does.
//! - **Stop.** A cancellation by a party in `stop.cancel_by`, or an emergency stop by one in
//!   `stop.emergency_stop_by`, ends the session as `cancelled`.
//!
//! An alert's location is the last validated fix at the moment the alert is raised, at the
//! recipient's precision; after the subject revokes location permission, alerts carry none.
//! Once the session is resolved, cancelled or expired, the replay emits nothing new: later
//! evidence is recorded as ignored.

use super::alert::{compose, AlertEvent, LastFix, SafetyAlert};
use super::fence::FenceRole;
use super::lifecycle::{check_transition, Phase};
use super::observe::{GeoEntry, GeoObservation, ObservationKind};
use super::session::SafetySession;
use super::signal::{challenge, check_signal, Meaning, SafetySignal};
use super::track::{geo_evaluate, GeoEventKind, GeoTrace};
use super::Problem;
use crate::canonical::digest_value;
use crate::crypto::verify_statement;
use crate::time::{format_instant, parse_instant, Instant};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const SAFETY_TRACE_SCHEMA: &str = "grand-finale.safety-trace/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum StopKind {
    /// End the session (`stop.cancel_by`).
    Cancel,
    /// Stop all monitoring at once (`stop.emergency_stop_by`).
    EmergencyStop,
    /// Dismiss one incident candidate as a false positive within its grace (`stop.cancel_by`).
    Dismiss,
}

/// A signed request to stop the session or dismiss a candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StopRequest {
    pub session: String,
    pub session_digest: String,
    pub by: String,
    pub kind: StopKind,
    /// The log position of the candidate a dismissal dismisses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate: Option<u64>,
    pub signature: String,
}

impl StopRequest {
    pub fn statement(&self) -> Value {
        json!({"type": "gf.safety-stop/v1", "session": self.session,
               "session_digest": self.session_digest, "by": self.by, "kind": self.kind,
               "candidate": self.candidate})
    }

    pub fn signed(mut self, key: &ed25519_dalek::SigningKey) -> Self {
        self.signature = crate::crypto::sign_statement(key, &self.statement());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Item {
    Signal(SafetySignal),
    Geo(GeoObservation),
    Stop(StopRequest),
}

/// One log entry: the host's position and receive time, and what arrived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SafetyEntry {
    pub seq: u64,
    pub at: String,
    pub item: Item,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub at: String,
    pub from: Phase,
    pub to: Phase,
    /// The rule of the event that moved it.
    pub rule: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SessionEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    pub at: String,
    pub rule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SafetyTrace {
    pub schema: String,
    pub session: String,
    pub now: String,
    pub phase: Phase,
    pub transitions: Vec<Transition>,
    pub events: Vec<SessionEvent>,
    /// Every alert raised, each with its own delivery state (always `simulated` here).
    pub alerts: Vec<SafetyAlert>,
    /// What the geography shows, apart from the lifecycle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geo: Option<GeoTrace>,
    /// The time of the last accepted observation or signal, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_observation_at: Option<String>,
}

impl SafetyTrace {
    /// The trace's identity: GF-CJ1, SHA-256. Equal digests mean equal phases, events and alerts.
    pub fn digest(&self) -> String {
        let v = serde_json::to_value(self).expect("a trace is JSON");
        digest_value(&v).expect("traces hold integers only")
    }
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    n: u32,
    due: Instant,
    last: bool,
    reminded: bool,
    escalated: bool,
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    seq: u64,
    until: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Timer {
    Start,
    Deadline,
    Reminder,
    Escalation,
    Grace,
    HeartbeatLost,
    ContactLost,
    Expiry,
}

struct Run<'a> {
    s: &'a SafetySession,
    start: Instant,
    expiry: Instant,
    deadlines: Vec<Instant>,
    next_deadline: usize,
    phase: Phase,
    ended: Option<Phase>,
    started: bool,
    pending: Option<Pending>,
    sos: bool,
    candidate: Option<Candidate>,
    candidate_escalated: bool,
    last_contact: Instant,
    heartbeat_lost: bool,
    contact_escalated: bool,
    geo_unknown: bool,
    deviation: bool,
    last_fix: Option<LastFix>,
    last_observation: Option<Instant>,
    sender_seq: BTreeMap<String, u64>,
    transitions: Vec<Transition>,
    events: Vec<SessionEvent>,
    alerts: Vec<SafetyAlert>,
}

impl Run<'_> {
    fn event(&mut self, seq: Option<u64>, at: Instant, rule: &str, code: Option<&str>) {
        self.events.push(SessionEvent {
            seq,
            at: format_instant(at),
            rule: rule.into(),
            code: code.map(Into::into),
        });
        self.settle(at, rule);
    }

    fn derived(&self) -> Phase {
        if let Some(end) = self.ended {
            end
        } else if !self.started {
            Phase::Scheduled
        } else if self.sos
            || self.candidate_escalated
            || self.contact_escalated
            || self.pending.is_some_and(|p| p.escalated)
        {
            Phase::Escalating
        } else if self.pending.is_some_and(|p| p.reminded) || self.deviation {
            Phase::Attention
        } else if self.pending.is_some() {
            Phase::CheckinPending
        } else if self.geo_unknown || self.heartbeat_lost {
            Phase::PausedUnknown
        } else {
            Phase::Active
        }
    }

    fn settle(&mut self, at: Instant, rule: &str) {
        let to = self.derived();
        if to != self.phase {
            check_transition(self.phase, to).expect("the replay moves only along legal edges");
            self.transitions.push(Transition {
                at: format_instant(at),
                from: self.phase,
                to,
                rule: rule.into(),
            });
            self.phase = to;
        }
    }

    fn alert(&mut self, at: Instant, event: AlertEvent) {
        let to: Vec<String> = if event == AlertEvent::Reminder {
            vec![self.s.subject.clone()]
        } else {
            self.s.recipients.iter().map(|r| r.party.clone()).collect()
        };
        for r in to {
            let a = compose(self.s, &r, event, at, self.last_observation, self.last_fix)
                .expect("recipients come from the session");
            self.alerts.push(a);
        }
    }

    fn timers(&self) -> Vec<(Instant, Timer)> {
        let mut t = vec![(self.expiry, Timer::Expiry)];
        if !self.started {
            t.push((self.start, Timer::Start));
            return t;
        }
        if let Some(&d) = self.deadlines.get(self.next_deadline) {
            t.push((d, Timer::Deadline));
        }
        if let Some(p) = self.pending {
            if !p.reminded {
                t.push((
                    p.due + i64::from(self.s.deadlines.reminder_after_s),
                    Timer::Reminder,
                ));
            }
            if !p.escalated {
                t.push((
                    p.due + i64::from(self.s.deadlines.escalate_after_s),
                    Timer::Escalation,
                ));
            }
        }
        if let Some(c) = self.candidate {
            t.push((c.until, Timer::Grace));
        }
        if let Some(h) = self.s.checkin.heartbeat_s {
            let lost = self.last_contact + i64::from(h);
            if !self.heartbeat_lost {
                t.push((lost, Timer::HeartbeatLost));
            }
            if !self.contact_escalated {
                t.push((
                    lost + i64::from(self.s.deadlines.escalate_after_s),
                    Timer::ContactLost,
                ));
            }
        }
        t
    }

    fn fire(&mut self, at: Instant, timer: Timer) {
        match timer {
            Timer::Start => {
                self.started = true;
                self.event(None, at, "session.start", None);
            }
            Timer::Deadline => {
                let n = self.next_deadline as u32;
                let last = self.next_deadline + 1 == self.deadlines.len();
                self.next_deadline += 1;
                match &mut self.pending {
                    Some(p) => {
                        // folded into the unanswered one; a last deadline needs a completion
                        p.last |= last;
                        self.event(None, at, "deadline.folded", None);
                    }
                    None => {
                        self.pending = Some(Pending {
                            n,
                            due: at,
                            last,
                            reminded: false,
                            escalated: false,
                        });
                        self.event(None, at, "deadline.open", None);
                    }
                }
            }
            Timer::Reminder => {
                if let Some(p) = &mut self.pending {
                    p.reminded = true;
                }
                self.alert(at, AlertEvent::Reminder);
                self.event(None, at, "deadline.reminder", None);
            }
            Timer::Escalation => {
                if let Some(p) = &mut self.pending {
                    p.escalated = true;
                }
                self.alert(at, AlertEvent::Overdue);
                self.event(None, at, "deadline.escalation", None);
            }
            Timer::Grace => {
                self.candidate = None;
                self.candidate_escalated = true;
                self.alert(at, AlertEvent::IncidentCandidate);
                self.event(None, at, "candidate.escalated", None);
            }
            Timer::HeartbeatLost => {
                self.heartbeat_lost = true;
                self.event(None, at, "contact.unknown", None);
            }
            Timer::ContactLost => {
                self.contact_escalated = true;
                self.alert(at, AlertEvent::ContactLost);
                self.event(None, at, "contact.lost", None);
            }
            Timer::Expiry => {
                self.ended = Some(Phase::Expired);
                self.event(None, at, "session.expired", None);
            }
        }
    }

    fn contact(&mut self, at: Instant) {
        self.last_contact = at;
        if self.heartbeat_lost || self.contact_escalated {
            self.heartbeat_lost = false;
            self.contact_escalated = false;
            self.event(None, at, "contact.restored", None);
        }
    }

    fn signal(&mut self, seq: u64, at: Instant, sig: &SafetySignal) {
        let open = self
            .pending
            .filter(|p| !p.last)
            .map(|p| challenge(self.s, p.n));
        let meaning = match check_signal(self.s, sig, open.as_ref()) {
            Ok(m) => m,
            Err(p) => return self.event(Some(seq), at, "signal.refused", Some(&p.code)),
        };
        if self
            .sender_seq
            .get(&sig.from)
            .is_some_and(|&last| sig.seq <= last)
        {
            return self.event(Some(seq), at, "signal.refused", Some("signal_replay"));
        }
        self.sender_seq.insert(sig.from.clone(), sig.seq);
        self.last_observation = Some(at);
        match meaning {
            Meaning::Confirmation(super::session::ConfirmationKind::SafeCompletion) => {
                self.ended = Some(Phase::Resolved);
                self.event(Some(seq), at, "completion.accepted", None);
            }
            Meaning::Confirmation(_) => {
                self.pending = None;
                self.candidate = None;
                self.candidate_escalated = false;
                self.event(Some(seq), at, "checkin.accepted", None);
                self.contact(at);
            }
            Meaning::Reachable => {
                self.event(Some(seq), at, "heartbeat.accepted", None);
                self.contact(at);
            }
            Meaning::Sos => {
                self.sos = true;
                self.alert(at, AlertEvent::Sos);
                self.event(Some(seq), at, "sos.verified", None);
            }
            Meaning::Candidate => {
                if self.candidate.is_none() && !self.candidate_escalated {
                    self.candidate = Some(Candidate {
                        seq,
                        until: at + i64::from(self.s.stop.cancel_grace_s),
                    });
                    self.event(Some(seq), at, "candidate.raised", None);
                } else {
                    self.event(Some(seq), at, "candidate.repeated", None);
                }
                self.contact(at);
            }
        }
    }

    fn stop(&mut self, seq: u64, at: Instant, r: &StopRequest) {
        let key = self
            .s
            .party(&r.by)
            .map(|p| p.public_key.as_str())
            .unwrap_or_default();
        let allowed = match r.kind {
            StopKind::Cancel | StopKind::Dismiss => self.s.stop.cancel_by.contains(&r.by),
            StopKind::EmergencyStop => self.s.stop.emergency_stop_by.contains(&r.by),
        };
        let code = if r.session != self.s.id || r.session_digest != self.s.digest() {
            Some("stop_replay_session")
        } else if !allowed {
            Some("stop_not_allowed")
        } else if (r.kind == StopKind::Dismiss) != r.candidate.is_some() {
            Some("stop_malformed")
        } else if verify_statement(key, &r.statement(), &r.signature).is_err() {
            Some("stop_forged")
        } else if r.kind == StopKind::Dismiss && self.candidate.map(|c| c.seq) != r.candidate {
            Some("candidate_not_open")
        } else {
            None
        };
        if let Some(code) = code {
            return self.event(Some(seq), at, "stop.refused", Some(code));
        }
        match r.kind {
            StopKind::Dismiss => {
                self.candidate = None;
                self.event(Some(seq), at, "candidate.dismissed", None);
            }
            StopKind::Cancel => {
                self.ended = Some(Phase::Cancelled);
                self.event(Some(seq), at, "session.cancelled", None);
            }
            StopKind::EmergencyStop => {
                self.ended = Some(Phase::Cancelled);
                self.event(Some(seq), at, "session.emergency_stop", None);
            }
        }
    }
}

/// The geography's effect on the lifecycle, per log entry or clock instant.
enum GeoStep {
    Fix(LastFix),
    Unknown(&'static str),
    Deviation,
    Return,
    Arrival,
    Refused(String),
}

fn geo_steps(
    s: &SafetySession,
    entries: &[SafetyEntry],
    geo: &GeoTrace,
) -> Vec<(Instant, Option<u64>, GeoStep)> {
    let route: BTreeSet<&str> = s
        .geofences
        .iter()
        .filter(|f| f.role == FenceRole::Route)
        .map(|f| f.id.as_str())
        .collect();
    let mut rejected = BTreeSet::new();
    let mut steps = vec![];
    for e in &geo.events {
        let at = parse_instant(&e.at).expect("traces hold canonical instants");
        let step = match e.kind {
            GeoEventKind::Refused => {
                rejected.extend(e.seq);
                GeoStep::Refused(e.code.clone().unwrap_or_default())
            }
            GeoEventKind::ImplausibleJump => {
                rejected.extend(e.seq);
                GeoStep::Refused("implausible_jump".into())
            }
            GeoEventKind::Stale => GeoStep::Unknown("geo.stale"),
            GeoEventKind::Unavailable => GeoStep::Unknown("geo.unavailable"),
            GeoEventKind::PermissionRevoked => GeoStep::Unknown("geo.permission_revoked"),
            GeoEventKind::Deviation => GeoStep::Deviation,
            GeoEventKind::Enter if e.fence.as_deref().is_some_and(|f| route.contains(f)) => {
                GeoStep::Return
            }
            GeoEventKind::Arrival => GeoStep::Arrival,
            _ => continue,
        };
        steps.push((at, e.seq, step));
    }
    for e in entries {
        if let Item::Geo(o) = &e.item {
            if o.kind == ObservationKind::Fix && !rejected.contains(&e.seq) {
                if let (Ok(at), Some(point), Some(accuracy_m)) =
                    (parse_instant(&e.at), o.position, o.accuracy_m)
                {
                    let fix = LastFix {
                        point,
                        accuracy_m,
                        at,
                    };
                    steps.push((at, Some(e.seq), GeoStep::Fix(fix)));
                }
            }
        }
    }
    // a fix before the events it caused, then the clock's own events
    steps.sort_by_key(|(at, seq, step)| {
        (*at, seq.is_none(), *seq, !matches!(step, GeoStep::Fix(_)))
    });
    steps
}

/// Replay `log` against `session` up to `now`. An invalid or unauthorized session stays a
/// `draft`, with the first problem recorded and nothing else. Refused only when `now` is not a
/// canonical instant.
pub fn safety_evaluate(
    session: &SafetySession,
    log: &[SafetyEntry],
    now: &str,
) -> Result<SafetyTrace, Problem> {
    let now_t = parse_instant(now).map_err(|_| Problem {
        code: "safety_now".into(),
        path: "now".into(),
        message: "now is a canonical instant".into(),
    })?;
    let mut trace = SafetyTrace {
        schema: SAFETY_TRACE_SCHEMA.into(),
        session: session.id.clone(),
        now: format_instant(now_t),
        phase: Phase::Draft,
        transitions: vec![],
        events: vec![],
        alerts: vec![],
        geo: None,
        last_observation_at: None,
    };
    if let Some(p) = session.validate().into_iter().next() {
        trace.events.push(SessionEvent {
            seq: None,
            at: format_instant(now_t),
            rule: "session.draft".into(),
            code: Some(p.code),
        });
        return Ok(trace);
    }
    let instant = |s: &str| parse_instant(s).expect("a valid session has canonical instants");
    let (start, expected, expiry) = (
        instant(&session.start),
        instant(&session.expected_at),
        instant(&session.expiry),
    );
    let cadence = i64::from(session.checkin.cadence_s);
    let mut deadlines: Vec<Instant> = (1..)
        .map(|k| start + k * cadence)
        .take_while(|&d| d < expected)
        .collect();
    deadlines.push(expected);

    let end = now_t.min(expiry);
    let geo_entries: Vec<GeoEntry> = log
        .iter()
        .filter_map(|e| match &e.item {
            Item::Geo(o) => Some(GeoEntry {
                seq: e.seq,
                at: e.at.clone(),
                observation: o.clone(),
            }),
            _ => None,
        })
        .collect();
    let geo = geo_evaluate(session, &geo_entries, &format_instant(now_t))?;
    let mut steps = geo_steps(session, log, &geo).into_iter().peekable();

    let mut items: Vec<&SafetyEntry> = log
        .iter()
        .filter(|e| !matches!(e.item, Item::Geo(_)))
        .collect();
    items.sort_by_key(|e| (parse_instant(&e.at).unwrap_or(Instant::MAX), e.seq));
    let mut items = items.into_iter().peekable();

    let mut run = Run {
        s: session,
        start,
        expiry,
        deadlines,
        next_deadline: 0,
        phase: Phase::Scheduled,
        ended: None,
        started: false,
        pending: None,
        sos: false,
        candidate: None,
        candidate_escalated: false,
        last_contact: start,
        heartbeat_lost: false,
        contact_escalated: false,
        geo_unknown: false,
        deviation: false,
        last_fix: None,
        last_observation: None,
        sender_seq: BTreeMap::new(),
        transitions: vec![],
        events: vec![],
        alerts: vec![],
    };
    let mut seen = BTreeSet::new();
    loop {
        let timer = run.timers().into_iter().min();
        let entry_at = items
            .peek()
            .map(|e| parse_instant(&e.at).unwrap_or(Instant::MAX));
        let geo_at = steps.peek().map(|s| s.0);
        let evidence_at = match (entry_at, geo_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let evidence_first = match (evidence_at, timer) {
            // evidence on the start's own second is in the session
            (Some(e), Some((t, Timer::Start))) => e < t,
            (Some(e), Some((t, _))) => e <= t,
            (Some(_), None) => true,
            _ => false,
        };
        let at = if evidence_first {
            evidence_at.unwrap()
        } else {
            match timer {
                Some((t, _)) => t,
                None => break,
            }
        };
        if at > end || run.ended.is_some() {
            break;
        }
        if !evidence_first {
            run.fire(at, timer.expect("checked above").1);
            continue;
        }
        if geo_at == Some(at) && entry_at.is_none_or(|e| e >= at) {
            let (_, seq, step) = steps.next().expect("peeked");
            if !run.started {
                continue;
            }
            match step {
                GeoStep::Fix(f) => {
                    run.last_fix = Some(f);
                    run.last_observation = Some(at);
                    run.geo_unknown = false;
                    run.event(seq, at, "geo.fix", None);
                    run.contact(at);
                }
                GeoStep::Unknown(rule) => {
                    // a withdrawn permission withdraws the last position from every alert too
                    if rule == "geo.permission_revoked" {
                        run.last_fix = None;
                    }
                    if seq.is_some() {
                        run.last_observation = Some(at);
                        run.contact(at);
                    }
                    // only a session that watches a place pauses on not knowing where
                    run.geo_unknown = !session.geofences.is_empty();
                    run.event(seq, at, rule, None);
                }
                GeoStep::Deviation => {
                    if !run.deviation {
                        run.deviation = true;
                        run.alert(at, AlertEvent::Deviation);
                    }
                    run.event(seq, at, "geo.deviation", None);
                }
                GeoStep::Return => {
                    run.deviation = false;
                    run.event(seq, at, "geo.return", None);
                }
                GeoStep::Arrival => run.event(seq, at, "geo.arrival", None),
                GeoStep::Refused(code) => run.event(seq, at, "geo.refused", Some(&code)),
            }
            continue;
        }
        let e = items.next().expect("peeked");
        if !seen.insert(e.seq) {
            run.event(Some(e.seq), at, "evidence.refused", Some("seq_reused"));
            continue;
        }
        if !run.started {
            run.events.push(SessionEvent {
                seq: Some(e.seq),
                at: format_instant(at),
                rule: "evidence.before_start".into(),
                code: None,
            });
            continue;
        }
        match &e.item {
            Item::Signal(sig) => run.signal(e.seq, at, sig),
            Item::Stop(r) => run.stop(e.seq, at, r),
            Item::Geo(_) => unreachable!("geo entries come from the geo trace"),
        }
    }
    // evidence that came after the session ended, or after its expiry, changes nothing
    let after: Vec<(u64, String)> = items
        .filter(|e| parse_instant(&e.at).is_ok_and(|t| t <= now_t))
        .map(|e| (e.seq, e.at.clone()))
        .collect();
    for (seq, at) in after {
        run.events.push(SessionEvent {
            seq: Some(seq),
            at,
            rule: "evidence.after_end".into(),
            code: None,
        });
    }
    trace.phase = run.phase;
    trace.transitions = run.transitions;
    trace.events = run.events;
    trace.alerts = run.alerts;
    trace.last_observation_at = run.last_observation.map(format_instant);
    trace.geo = Some(geo);
    Ok(trace)
}
