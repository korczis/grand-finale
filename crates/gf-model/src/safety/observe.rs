//! Geo observations `grand-finale.geo-evidence/v1` (ADR 0015 decision 8), bound to one session.
//!
//! An observation is `{session, plan_digest, observer, nonce, seq, kind, position?, accuracy_m?,
//! provenance, sensor_time}`, integers only, signed by its observer like every statement. The host
//! wraps it in a [`GeoEntry`] with its own log position and receive time; `sensor_time` is the
//! device's claim and never places an observation in a window.
//!
//! A sensor coordinate is evidence, not physical truth: it carries its accuracy and provenance, and
//! an observation that names another session or plan digest is refused as a replay.

use super::point::Point;
use super::session::SafetySession;
use super::Problem;
use crate::crypto::{sign_statement, verify_statement};
use crate::time::parse_instant;
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GEO_EVIDENCE_SCHEMA: &str = "grand-finale.geo-evidence/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ObservationKind {
    /// A position with its accuracy.
    Fix,
    /// The device reports that it has no position (no signal, no fix).
    Unavailable,
    /// The subject withdrew location permission on the device.
    PermissionRevoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Gnss,
    Network,
    Manual,
    /// Produced by the simulator or a fixture; never a real device.
    Synthetic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GeoObservation {
    pub schema: String,
    pub session: String,
    pub plan_digest: String,
    pub observer: String,
    pub nonce: String,
    /// The observer's own counter, increasing within a session.
    pub seq: u64,
    pub kind: ObservationKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Point>,
    /// Radius of the 68 % confidence circle in whole metres, as the device reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accuracy_m: Option<u32>,
    pub provenance: Provenance,
    /// The device's claimed time; informative only.
    pub sensor_time: String,
    pub signature: String,
}

/// An observation as the host logged it: position in the log and receive time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GeoEntry {
    pub seq: u64,
    pub at: String,
    pub observation: GeoObservation,
}

impl GeoObservation {
    /// The signed statement: every field but the signature, typed `gf.geo/v1`.
    pub fn statement(&self) -> Value {
        let mut v = serde_json::to_value(self).expect("observations serialize");
        if let Value::Object(m) = &mut v {
            m.remove("signature");
            m.insert("type".into(), Value::String("gf.geo/v1".into()));
        }
        v
    }

    /// Sign as the observer with `key`.
    pub fn signed(mut self, key: &SigningKey) -> Self {
        self.signature = sign_statement(key, &self.statement());
        self
    }
}

fn refuse(code: &str, message: String) -> Problem {
    Problem {
        code: code.into(),
        path: "observation".into(),
        message,
    }
}

/// Whether `obs` may be evaluated in `session`. Checked in this order, so a replay is named as a
/// replay even though its signature is valid for the session it came from: schema, session and
/// plan binding, observer, shape, signature.
pub fn check_observation(session: &SafetySession, obs: &GeoObservation) -> Result<(), Problem> {
    if obs.schema != GEO_EVIDENCE_SCHEMA {
        return Err(refuse(
            "geo_schema",
            format!("expected {GEO_EVIDENCE_SCHEMA}, got '{}'", obs.schema),
        ));
    }
    if obs.session != session.id {
        return Err(refuse(
            "geo_replay_session",
            format!(
                "the observation belongs to session '{}', not '{}'",
                obs.session, session.id
            ),
        ));
    }
    if obs.plan_digest != session.plan.digest {
        return Err(refuse(
            "geo_replay_plan",
            "the observation names another plan digest".into(),
        ));
    }
    if !session.observers.contains(&obs.observer) {
        return Err(refuse(
            "geo_unknown_observer",
            format!("'{}' is not an observer of this session", obs.observer),
        ));
    }
    let shape_ok = match obs.kind {
        ObservationKind::Fix => {
            obs.position.is_some_and(|p| p.in_range()) && obs.accuracy_m.is_some()
        }
        _ => obs.position.is_none() && obs.accuracy_m.is_none(),
    };
    if !shape_ok {
        return Err(refuse(
            "geo_malformed",
            "a fix carries an in-range position and its accuracy; other kinds carry neither".into(),
        ));
    }
    if let Err(e) = parse_instant(&obs.sensor_time) {
        return Err(refuse("geo_malformed", format!("sensor_time: {}", e.0)));
    }
    let key = session
        .party(&obs.observer)
        .map(|p| p.public_key.as_str())
        .unwrap_or_default();
    verify_statement(key, &obs.statement(), &obs.signature)
        .map_err(|e| refuse("geo_forged", format!("signature: {}", e.code())))
}
