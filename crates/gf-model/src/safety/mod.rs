//! Safety Sessions (ADR 0015): time-bounded monitoring whose geography is evidence, decided in
//! Rust only.
//!
//! A missed check-in, a lost fix or an unhealthy channel is `unknown`, never an incident. Every
//! number a signed contract carries is an integer (GF-CJ1 refuses fractions): positions are
//! degrees times 10^7, distances whole metres, times whole seconds.
//!
//! - [`alert`]: what a recipient is told: event, certainty, last observation, location in scope,
//!   next step, and a delivery state that stands only on a receipt.
//! - [`evaluate`]: `safety_evaluate`, the lifecycle, alerts and observation status from one
//!   replay: deadlines, reminders, escalation, SOS, candidates, heartbeats, stop and expiry.
//! - [`lifecycle`]: the session's phases and their legal moves, apart from observation and
//!   delivery.
//! - [`moments`]: one reading of a trace for every view: what happened, the phase it led to and
//!   who was told what.
//! - [`smooth`]: fixes smoothed with AlgoGlyph's One Euro filter before a decision.
//! - [`track`]: geofence events from an observation log, and stale, unavailable, revoked or
//!   implausible fixes that stay unknown.
//! - [`trig`]: the engine's own trigonometry, so native code and WASM compute identical bits.
//! - [`point`]: integer positions and spherical distance.
//! - [`signal`]: check-in, completion, heartbeat, SOS and incident candidate, distinct and
//!   signed; only a deliberate check-in or completion confirms.
//! - [`scenario`]: fixture scenarios: timed steps as signed log entries, their expectations and
//!   the rules no case may break.
//! - [`session`]: the session contract `grand-finale.safety-session/v1` and its validation.
//! - [`geojson`]: geofences as GeoJSON Features for map editors, with an exact round trip.
//! - [`grant`]: the guardian grant `grand-finale.guardian-grant/v1` and material changes.
//! - [`observe`]: geo observations `grand-finale.geo-evidence/v1`, bound to one session.
//! - [`contain`]: inside, outside or unknown, given a fix's accuracy and the fence's hysteresis.
//! - [`fence`]: geofence shapes (circle, polygon with holes, corridor) and their validation.

pub mod alert;
pub mod contain;
pub mod evaluate;
pub mod fence;
pub mod geojson;
pub mod grant;
pub mod lifecycle;
pub mod moments;
pub mod observe;
pub mod point;
pub mod scenario;
pub mod session;
pub mod signal;
pub mod smooth;
pub mod track;
pub mod trig;

use serde::{Deserialize, Serialize};

/// One reason a safety contract is refused: a stable `code`, where (`path`) and why (`message`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Problem {
    pub code: String,
    pub path: String,
    pub message: String,
}
