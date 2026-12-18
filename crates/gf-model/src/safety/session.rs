//! The safety session contract `grand-finale.safety-session/v1` (ADR 0015 decision 1).
//!
//! One activated, time-bounded session that references a plan by its digest and revision. It is
//! not a permanent monitoring relationship: it starts, it expires, and every party it names is
//! declared in it. The authorizing principals sign its digest (GF-CJ1 over the session without
//! `authorization`), so the policy and permissions in force are pinned; any change to the content,
//! recipients and scope included, invalidates their signatures until they sign again.
//!
//! What the contract refuses by construction, beyond the field checks:
//! - a device heartbeat as confirmation that the person is safe (it is a separate signal);
//! - a session the subject cannot end (no covert or indefinite monitoring);
//! - an empty recipient list, a session longer than its own maximum, deadlines past expiry.

use super::fence::{check_fences, Geofence};
use super::grant::{check_grants, is_guardian, GuardianGrant};
use super::smooth::Smoothing;
use super::Problem;
use crate::canonical::{digest_value, unhex};
use crate::crypto::{sign_statement, verify_statement};
use crate::time::parse_instant;
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const SAFETY_SESSION_SCHEMA: &str = "grand-finale.safety-session/v1";

/// The plan a session runs, pinned by digest and revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlanRef {
    pub id: String,
    pub revision: u32,
    pub digest: String,
}

/// Anyone the session names: subject, organizer, principals, observers, recipients. One person may
/// hold several roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub id: String,
    pub label: String,
    /// Ed25519 public key, 32 bytes, lowercase hex.
    pub public_key: String,
}

/// What may count as confirmation. A device heartbeat is listed so the contract can refuse it
/// explicitly: it shows that a device is reachable, never that the person is safe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ConfirmationKind {
    /// The person confirms on purpose ("I am fine").
    DeliberateCheckin,
    /// The person ends the session on purpose ("I have arrived").
    SafeCompletion,
    /// The device is reachable. Never a confirmation of safety.
    DeviceHeartbeat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Checkin {
    /// Seconds between expected deliberate check-ins.
    pub cadence_s: u32,
    pub accepted: Vec<ConfirmationKind>,
    /// Seconds between device heartbeats, when the device sends any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heartbeat_s: Option<u32>,
}

/// Seconds after `expected_at` (overdue) when a reminder goes to the subject and when the
/// recipients are alerted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Deadlines {
    pub reminder_after_s: u32,
    pub escalate_after_s: u32,
}

/// How much of a position a recipient may receive. The default is none: an alert without a
/// location (alert-only disclosure).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Precision {
    #[default]
    None,
    Coarse,
    Exact,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Recipient {
    pub party: String,
    #[serde(default)]
    pub precision: Precision,
}

/// Bounds on position evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LocationPolicy {
    /// A fix older than this many seconds is stale.
    pub max_fix_age_s: u32,
    /// An implied speed above this many metres per second is an implausible jump.
    pub max_speed_mps: u32,
    /// How fixes are smoothed before a geofence decision (see [`super::smooth`]).
    #[serde(default)]
    pub smoothing: Smoothing,
}

/// Who may end the session, and how long an incident candidate waits for a cancellation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StopPolicy {
    /// Parties who may cancel the session; the subject always among them.
    pub cancel_by: Vec<String>,
    /// Seconds an incident candidate waits for a cancellation before anything is prepared.
    pub cancel_grace_s: u32,
    /// Parties who may stop all monitoring at once; the subject always among them.
    pub emergency_stop_by: Vec<String>,
}

/// One authorizing principal's signature over the session digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub by: String,
    pub digest: String,
    pub signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SafetySession {
    pub schema: String,
    pub id: String,
    pub plan: PlanRef,
    pub parties: Vec<Party>,
    /// The person the session protects.
    pub subject: String,
    /// The person who prepared it; may be the subject.
    pub organizer: String,
    /// The principals whose signatures make the session valid.
    pub authorizing: Vec<String>,
    /// Devices or independent participants whose observations count.
    pub observers: Vec<String>,
    pub start: String,
    /// When the subject is expected to arrive or return.
    pub expected_at: String,
    pub expiry: String,
    pub max_duration_s: u32,
    #[serde(default)]
    pub geofences: Vec<Geofence>,
    pub checkin: Checkin,
    pub deadlines: Deadlines,
    pub recipients: Vec<Recipient>,
    pub location: LocationPolicy,
    /// Seconds session evidence is kept after expiry.
    pub retention_s: u32,
    pub stop: StopPolicy,
    /// Guardians and the grants that bound what they may configure (see [`super::grant`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guardians: Vec<GuardianGrant>,
    #[serde(default)]
    pub authorization: Vec<Approval>,
}

impl SafetySession {
    /// The signed content: the session without `authorization`.
    pub fn signing_view(&self) -> Value {
        let mut v = serde_json::to_value(self).expect("sessions serialize");
        if let Value::Object(m) = &mut v {
            m.remove("authorization");
        }
        v
    }

    /// GF-CJ1 digest of [`Self::signing_view`].
    pub fn digest(&self) -> String {
        digest_value(&self.signing_view()).expect("sessions hold integers only")
    }

    pub fn party(&self, id: &str) -> Option<&Party> {
        self.parties.iter().find(|p| p.id == id)
    }

    /// Every problem of the session; empty when it is valid and fully authorized.
    pub fn validate(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        self.check_fields(&mut out);
        check_fences(&self.geofences, "geofences", &mut out);
        check_grants(self, &mut out);
        self.check_authorization(&mut out);
        out
    }

    fn check_fields(&self, out: &mut Vec<Problem>) {
        let mut add = |code: &str, path: &str, message: String| {
            out.push(Problem {
                code: code.into(),
                path: path.into(),
                message,
            })
        };
        if self.schema != SAFETY_SESSION_SCHEMA {
            add(
                "session_schema",
                "schema",
                format!("expected {SAFETY_SESSION_SCHEMA}, got '{}'", self.schema),
            );
        }
        if self.id.trim().is_empty() {
            add("session_id_empty", "id", "a session needs an id".into());
        }
        if !self.plan.digest.starts_with("sha256:") {
            add(
                "session_plan_digest",
                "plan.digest",
                "the plan is pinned by its sha256: digest".into(),
            );
        }
        let mut ids = BTreeSet::new();
        for (i, p) in self.parties.iter().enumerate() {
            if !ids.insert(p.id.as_str()) {
                add(
                    "party_duplicate",
                    &format!("parties[{i}]"),
                    format!("party '{}' repeats", p.id),
                );
            }
            if unhex(&p.public_key).map(|b| b.len()) != Some(32) {
                add(
                    "party_key",
                    &format!("parties[{i}].public_key"),
                    format!("party '{}' needs a 32-byte hex Ed25519 key", p.id),
                );
            }
        }
        let mut known = |path: &str, id: &str| {
            if !ids.contains(id) {
                add(
                    "party_unknown",
                    path,
                    format!("'{id}' is not a declared party"),
                );
            }
        };
        known("subject", &self.subject);
        known("organizer", &self.organizer);
        for (i, a) in self.authorizing.iter().enumerate() {
            known(&format!("authorizing[{i}]"), a);
        }
        for (i, o) in self.observers.iter().enumerate() {
            known(&format!("observers[{i}]"), o);
        }
        for (i, r) in self.recipients.iter().enumerate() {
            known(&format!("recipients[{i}].party"), &r.party);
        }
        for (i, c) in self.stop.cancel_by.iter().enumerate() {
            known(&format!("stop.cancel_by[{i}]"), c);
        }
        for (i, c) in self.stop.emergency_stop_by.iter().enumerate() {
            known(&format!("stop.emergency_stop_by[{i}]"), c);
        }
        let mut add = |code: &str, path: &str, message: String| {
            out.push(Problem {
                code: code.into(),
                path: path.into(),
                message,
            })
        };
        if self.authorizing.is_empty() {
            add(
                "session_unauthorized",
                "authorizing",
                "a session needs at least one authorizing principal".into(),
            );
        }
        if self.organizer != self.subject
            && !self.authorizing.contains(&self.organizer)
            && !is_guardian(self, &self.organizer)
        {
            add(
                "organizer_not_authorized",
                "organizer",
                format!(
                    "organizer '{}' is neither the subject, an authorizing principal nor a \
                     guardian with a grant",
                    self.organizer
                ),
            );
        }
        if self.observers.is_empty() {
            add(
                "session_no_observers",
                "observers",
                "a session needs at least one observer".into(),
            );
        }
        if self.recipients.is_empty() {
            add(
                "session_no_recipients",
                "recipients",
                "a session needs at least one recipient".into(),
            );
        }
        let mut seen = BTreeSet::new();
        for (i, r) in self.recipients.iter().enumerate() {
            if !seen.insert(r.party.as_str()) {
                add(
                    "recipient_duplicate",
                    &format!("recipients[{i}]"),
                    format!("recipient '{}' repeats", r.party),
                );
            }
        }
        let times = (
            parse_instant(&self.start),
            parse_instant(&self.expected_at),
            parse_instant(&self.expiry),
        );
        for (path, t) in [
            ("start", &times.0),
            ("expected_at", &times.1),
            ("expiry", &times.2),
        ] {
            if let Err(e) = t {
                add("session_instant", path, e.0.clone());
            }
        }
        if let (Ok(start), Ok(expected), Ok(expiry)) = times {
            if expiry <= start {
                add(
                    "session_expiry_before_start",
                    "expiry",
                    "the session must expire after it starts".into(),
                );
            } else if expiry - start > i64::from(self.max_duration_s) {
                add(
                    "session_too_long",
                    "expiry",
                    format!(
                        "the session lasts {} s, over its maximum of {} s",
                        expiry - start,
                        self.max_duration_s
                    ),
                );
            }
            if expected < start || expected > expiry {
                add(
                    "session_expected_outside",
                    "expected_at",
                    "the expected arrival must lie between start and expiry".into(),
                );
            }
            if expected + i64::from(self.deadlines.escalate_after_s) > expiry {
                add(
                    "deadlines_after_expiry",
                    "deadlines.escalate_after_s",
                    "the escalation deadline must fall before the session expires".into(),
                );
            }
        }
        if self.max_duration_s == 0 {
            add(
                "session_too_long",
                "max_duration_s",
                "a session needs a maximum duration above 0 s".into(),
            );
        }
        if self.deadlines.reminder_after_s >= self.deadlines.escalate_after_s {
            add(
                "deadlines_order",
                "deadlines",
                "the reminder must come before the escalation".into(),
            );
        }
        if self.checkin.cadence_s == 0 {
            add(
                "checkin_cadence",
                "checkin.cadence_s",
                "check-ins need a cadence above 0 s".into(),
            );
        }
        if self.checkin.accepted.is_empty() {
            add(
                "checkin_accepted",
                "checkin.accepted",
                "at least one kind of deliberate confirmation is needed".into(),
            );
        }
        if self
            .checkin
            .accepted
            .contains(&ConfirmationKind::DeviceHeartbeat)
        {
            add(
                "heartbeat_is_not_confirmation",
                "checkin.accepted",
                "a device heartbeat shows the device is reachable, never that the person is safe"
                    .into(),
            );
        }
        if !self.location.smoothing.is_valid() {
            add(
                "smoothing_bounds",
                "location.smoothing",
                "min_cutoff_mhz and d_cutoff_mhz must be above 0".into(),
            );
        }
        if self.location.max_fix_age_s == 0 || self.location.max_speed_mps == 0 {
            add(
                "location_bounds",
                "location",
                "max_fix_age_s and max_speed_mps must be above 0".into(),
            );
        }
        if self.retention_s == 0 {
            add(
                "retention_zero",
                "retention_s",
                "session evidence needs a retention above 0 s".into(),
            );
        }
        if !self.stop.cancel_by.contains(&self.subject) {
            add(
                "subject_cannot_stop",
                "stop.cancel_by",
                "the subject must be able to end their own session".into(),
            );
        }
        if !self.stop.emergency_stop_by.contains(&self.subject) {
            add(
                "subject_cannot_stop",
                "stop.emergency_stop_by",
                "the subject must be able to stop all monitoring".into(),
            );
        }
    }

    fn check_authorization(&self, out: &mut Vec<Problem>) {
        let digest = self.digest();
        for principal in &self.authorizing {
            let Some(party) = self.party(principal) else {
                continue;
            };
            let found = self.authorization.iter().find(|a| &a.by == principal);
            let problem = match found {
                None => Some((
                    "session_unauthorized",
                    format!("'{principal}' has not signed the session"),
                )),
                Some(a) if a.digest != digest => Some((
                    "authorization_stale",
                    format!(
                        "'{principal}' signed a different version of the session; a changed \
                         session needs a new signature"
                    ),
                )),
                Some(a) => verify_statement(
                    &party.public_key,
                    &approval_statement(&self.id, &digest, principal),
                    &a.signature,
                )
                .err()
                .map(|e| {
                    (
                        "authorization_invalid",
                        format!("'{principal}': {}", e.code()),
                    )
                }),
            };
            if let Some((code, message)) = problem {
                out.push(Problem {
                    code: code.into(),
                    path: "authorization".into(),
                    message,
                });
            }
        }
    }
}

/// The statement an authorizing principal signs.
pub fn approval_statement(session: &str, digest: &str, by: &str) -> Value {
    json!({"type": "gf.safety-session/v1", "session": session, "digest": digest, "by": by})
}

/// Sign the session as `by` with `key`, replacing that party's earlier approval.
pub fn approve(mut session: SafetySession, by: &str, key: &SigningKey) -> SafetySession {
    let digest = session.digest();
    let signature = sign_statement(key, &approval_statement(&session.id, &digest, by));
    session.authorization.retain(|a| a.by != by);
    session.authorization.push(Approval {
        by: by.into(),
        digest,
        signature,
    });
    session
}
