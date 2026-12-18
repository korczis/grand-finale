//! Safety signals `grand-finale.safety-signal/v1` (I0136): a deliberate check-in, a safe
//! completion, a device heartbeat, an SOS and an incident candidate are distinct evidence, each
//! signed by the party who may send it and bound to one authorized session.
//!
//! - A **check-in** is the subject's deliberate answer to one challenge: it carries that
//!   challenge's number and nonce, so it cannot be replayed onto another.
//! - A **completion** is the subject ending the session on purpose ("I have arrived").
//! - A **heartbeat** shows only that a device is reachable. It is never a confirmation of safety,
//!   whatever the session accepts.
//! - An **SOS** is the subject asking for help, bound to the session.
//! - An **incident candidate** is a device's detector reporting something that might be an
//!   incident. It carries its sensor provenance and is always unconfirmed: the contract has no
//!   field that could confirm it, and nothing here turns it into one.
//!
//! A geo fix is not a signal at all (it is [`super::observe::GeoObservation`]), so a position
//! update can never be read as a check-in.

use super::observe::Provenance;
use super::session::{ConfirmationKind, SafetySession};
use super::Problem;
use crate::canonical::digest_value;
use crate::crypto::{sign_statement, verify_statement};
use crate::time::parse_instant;
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const SAFETY_SIGNAL_SCHEMA: &str = "grand-finale.safety-signal/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SignalKind {
    Checkin,
    Completion,
    Heartbeat,
    Sos,
    IncidentCandidate,
}

impl SignalKind {
    pub const ALL: [SignalKind; 5] = [
        SignalKind::Checkin,
        SignalKind::Completion,
        SignalKind::Heartbeat,
        SignalKind::Sos,
        SignalKind::IncidentCandidate,
    ];

    /// Who may send it: the subject for what only a person can mean, an observer device for what
    /// a device measures.
    pub fn sent_by_subject(self) -> bool {
        matches!(
            self,
            SignalKind::Checkin | SignalKind::Completion | SignalKind::Sos
        )
    }
}

/// What a detector on the device saw. Informative: a candidate is never confirmed by it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Sensor {
    /// The detector's name, e.g. `fall_detector`.
    pub detector: String,
    pub provenance: Provenance,
}

/// One check-in request: its number within the session and its nonce.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub n: u32,
    pub nonce: String,
}

/// Challenge `n` of `session`. The simulator derives the nonce from the authorized session, so a
/// trace replays; a host draws it at random.
pub fn challenge(session: &SafetySession, n: u32) -> Challenge {
    let v = json!({"type": "gf.safety-challenge/v1", "session": session.id,
                   "session_digest": session.digest(), "n": n});
    Challenge {
        n,
        nonce: digest_value(&v).expect("integers only"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SafetySignal {
    pub schema: String,
    pub session: String,
    /// The digest of the authorized session contract it belongs to.
    pub session_digest: String,
    pub kind: SignalKind,
    pub from: String,
    /// The sender's own counter, increasing within a session.
    pub seq: u64,
    /// A check-in's challenge; nothing else carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<Challenge>,
    /// An incident candidate's detector; nothing else carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor: Option<Sensor>,
    /// The device's claimed time; informative only.
    pub sensor_time: String,
    pub signature: String,
}

impl SafetySignal {
    /// The signed statement: every field but the signature, typed `gf.safety-signal/v1`.
    pub fn statement(&self) -> Value {
        let mut v = serde_json::to_value(self).expect("signals serialize");
        if let Value::Object(m) = &mut v {
            m.remove("signature");
            m.insert("type".into(), Value::String("gf.safety-signal/v1".into()));
        }
        v
    }

    pub fn signed(mut self, key: &SigningKey) -> Self {
        self.signature = sign_statement(key, &self.statement());
        self
    }
}

/// What an accepted signal means to the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", tag = "meaning", content = "kind")]
pub enum Meaning {
    /// The person confirmed on purpose.
    Confirmation(ConfirmationKind),
    /// A device is reachable; says nothing about the person.
    Reachable,
    /// The person asked for help.
    Sos,
    /// A detector saw something. Unconfirmed, always.
    Candidate,
}

fn refuse(code: &str, message: impl Into<String>) -> Problem {
    Problem {
        code: code.into(),
        path: "signal".into(),
        message: message.into(),
    }
}

/// Whether `sig` belongs to `session` and what it means. `open` is the challenge the session is
/// waiting on, if any; a check-in must answer exactly that one. Checked in this order: schema,
/// session binding, sender, shape, acceptance, challenge, signature.
pub fn check_signal(
    session: &SafetySession,
    sig: &SafetySignal,
    open: Option<&Challenge>,
) -> Result<Meaning, Problem> {
    if sig.schema != SAFETY_SIGNAL_SCHEMA {
        return Err(refuse(
            "signal_schema",
            format!("expected {SAFETY_SIGNAL_SCHEMA}, got '{}'", sig.schema),
        ));
    }
    if sig.session != session.id || sig.session_digest != session.digest() {
        return Err(refuse(
            "signal_replay_session",
            "the signal is bound to another session or another revision of it",
        ));
    }
    let allowed = if sig.kind.sent_by_subject() {
        sig.from == session.subject
    } else {
        session.observers.contains(&sig.from)
    };
    if !allowed {
        return Err(refuse(
            "signal_sender",
            format!(
                "'{}' may not send a {:?} signal: the subject sends check-ins, completions and \
                 SOS, an observer device heartbeats and incident candidates",
                sig.from, sig.kind
            ),
        ));
    }
    let detector_named = match &sig.sensor {
        Some(s) => !s.detector.is_empty(),
        None => true,
    };
    let shape_ok = (sig.challenge.is_some() == (sig.kind == SignalKind::Checkin))
        && (sig.sensor.is_some() == (sig.kind == SignalKind::IncidentCandidate))
        && detector_named
        && parse_instant(&sig.sensor_time).is_ok();
    if !shape_ok {
        return Err(refuse(
            "signal_malformed",
            "a check-in carries its challenge, an incident candidate its sensor, nothing else \
             carries either, and sensor_time is an instant",
        ));
    }
    let meaning = match sig.kind {
        SignalKind::Checkin => Meaning::Confirmation(ConfirmationKind::DeliberateCheckin),
        SignalKind::Completion => Meaning::Confirmation(ConfirmationKind::SafeCompletion),
        SignalKind::Heartbeat => Meaning::Reachable,
        SignalKind::Sos => Meaning::Sos,
        SignalKind::IncidentCandidate => Meaning::Candidate,
    };
    if let Meaning::Confirmation(k) = meaning {
        if !session.checkin.accepted.contains(&k) {
            return Err(refuse(
                "signal_not_accepted",
                format!("the session does not accept {k:?} as confirmation"),
            ));
        }
    }
    if let Some(c) = &sig.challenge {
        if open != Some(c) {
            return Err(refuse(
                "signal_wrong_challenge",
                "the check-in answers no challenge, or one the session is not waiting on",
            ));
        }
    }
    let key = session
        .party(&sig.from)
        .map(|p| p.public_key.as_str())
        .unwrap_or_default();
    verify_statement(key, &sig.statement(), &sig.signature)
        .map_err(|e| refuse("signal_forged", format!("signature: {}", e.code())))?;
    Ok(meaning)
}

/// The confirmation `sig` carries, or why it is none: a heartbeat, an SOS and an incident
/// candidate are refused as confirmation even when their signatures are valid.
pub fn confirmation(
    session: &SafetySession,
    sig: &SafetySignal,
    open: Option<&Challenge>,
) -> Result<ConfirmationKind, Problem> {
    match check_signal(session, sig, open)? {
        Meaning::Confirmation(k) => Ok(k),
        other => Err(refuse(
            "not_a_confirmation",
            format!("{other:?} is not a confirmation that the person is safe"),
        )),
    }
}
