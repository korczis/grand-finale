//! Safety alerts `grand-finale.safety-alert/v1` (I0137): what a recipient is told, saying what is
//! known and what is unknown.
//!
//! An alert names its event, the certainty of that event, the time of the last observation (or
//! that it is unknown), a location only when the recipient is allowed one and at the recipient's
//! precision, the next step, and its delivery state. Every alert is SIMULATED in this
//! application. A delivery state other than `simulated` stands only on a receipt: an attempt or a
//! failure names the adapter's record, an acknowledgement carries the recipient's own signature.
//! Nothing here ever claims that an alert reached anyone without that evidence.

use super::point::Point;
use super::session::{Precision, SafetySession};
use super::Problem;
use crate::canonical::digest_value;
use crate::crypto::{sign_statement, verify_statement};
use crate::time::{format_instant, parse_instant, Instant};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const SAFETY_ALERT_SCHEMA: &str = "grand-finale.safety-alert/v1";

/// A coarse location is rounded to this grid (0.01°, about 1.1 km of latitude).
pub const COARSE_GRID_E7: i64 = 100_000;
/// The furthest a point lies from its coarse grid point: half the cell's diagonal, rounded up.
pub const COARSE_ERROR_M: u32 = 788;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AlertEvent {
    /// The subject is overdue; a reminder to the subject.
    Reminder,
    /// The subject is overdue past the escalation deadline and has not confirmed.
    Overdue,
    /// The subject sent a verified SOS.
    Sos,
    /// A device detector reported an incident candidate.
    IncidentCandidate,
    /// No signal and no position for longer than the session tolerates.
    ContactLost,
    /// A position outside the corridor or allowed area.
    Deviation,
}

impl AlertEvent {
    pub const ALL: [AlertEvent; 6] = [
        AlertEvent::Reminder,
        AlertEvent::Overdue,
        AlertEvent::Sos,
        AlertEvent::IncidentCandidate,
        AlertEvent::ContactLost,
        AlertEvent::Deviation,
    ];

    /// How certain the event itself is. Only a signed SOS is verified; a detector's report is
    /// unconfirmed; silence and a missed deadline are unknown.
    pub fn certainty(self) -> Certainty {
        match self {
            AlertEvent::Sos => Certainty::Verified,
            AlertEvent::IncidentCandidate | AlertEvent::Deviation => Certainty::Unconfirmed,
            AlertEvent::Reminder | AlertEvent::Overdue | AlertEvent::ContactLost => {
                Certainty::Unknown
            }
        }
    }

    /// What happened, in words that claim no more than the evidence.
    pub fn headline(self) -> &'static str {
        match self {
            AlertEvent::Reminder => "The session is overdue. Please confirm you are fine.",
            AlertEvent::Overdue => {
                "No confirmation by the escalation deadline. The cause is unknown."
            }
            AlertEvent::Sos => {
                "The subject sent a verified SOS. This is an incident candidate; \
                 the cause is unknown."
            }
            AlertEvent::IncidentCandidate => {
                "A device detector reported an incident candidate. It is unconfirmed; \
                 the cause is unknown."
            }
            AlertEvent::ContactLost => "Unable to establish contact. The cause is unknown.",
            AlertEvent::Deviation => {
                "The last validated position is outside the agreed area. The cause is unknown."
            }
        }
    }

    /// The next step the recipient is asked to take.
    pub fn next_step(self) -> &'static str {
        match self {
            AlertEvent::Reminder => "Confirm in the app, or end the session if you have arrived.",
            AlertEvent::Sos | AlertEvent::IncidentCandidate => {
                "Try to reach the subject now; contact emergency services if you believe \
                 there is danger."
            }
            AlertEvent::Overdue | AlertEvent::ContactLost | AlertEvent::Deviation => {
                "Try to reach the subject; the session stays open until it is resolved or expires."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Certainty {
    Verified,
    Unconfirmed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    /// Written to the local outbox only. Nothing was sent.
    Simulated,
    Attempted,
    Acknowledged,
    Failed,
}

/// A location as disclosed to one recipient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AlertLocation {
    pub point: Point,
    pub precision: Precision,
    /// Radius in whole metres the subject was in, as far as the fix and the precision tell: the
    /// fix's accuracy, plus [`COARSE_ERROR_M`] for a coarse location.
    pub accuracy_m: u32,
    /// When the device took the fix this location comes from.
    pub at: String,
}

/// Evidence for a delivery state other than `simulated`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub state: DeliveryState,
    pub at: String,
    /// The adapter's record of an attempt or failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
    /// The recipient's signature over the alert's acknowledgement statement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SafetyAlert {
    pub schema: String,
    pub session: String,
    pub session_digest: String,
    pub recipient: String,
    pub event: AlertEvent,
    pub certainty: Certainty,
    pub raised_at: String,
    /// The time of the last accepted observation; absent means unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_observation_at: Option<String>,
    /// Absent when the recipient may not receive one or no validated position exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<AlertLocation>,
    pub next_step: String,
    pub delivery: DeliveryState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub receipts: Vec<Receipt>,
}

/// `p` on the coarse grid, rounded to the nearest cell centre line.
pub fn coarsen(p: Point) -> Point {
    let g = COARSE_GRID_E7;
    let snap = |v: i64| (v + g / 2).div_euclid(g) * g;
    Point::new(snap(p.lat_e7), snap(p.lon_e7))
}

fn refuse(code: &str, path: &str, message: impl Into<String>) -> Problem {
    Problem {
        code: code.into(),
        path: path.into(),
        message: message.into(),
    }
}

/// The precision `party` may receive for `event`, or `None` when it may not be told at all. The
/// session's recipients are told everything at their own precision; the subject only gets a
/// reminder, without a location.
fn allowed_precision(session: &SafetySession, party: &str, event: AlertEvent) -> Option<Precision> {
    session
        .recipients
        .iter()
        .find(|r| r.party == party)
        .map(|r| r.precision)
        .or_else(|| {
            (event == AlertEvent::Reminder && party == session.subject).then_some(Precision::None)
        })
}

/// The last validated fix: where and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastFix {
    pub point: Point,
    pub accuracy_m: u32,
    pub at: Instant,
}

/// Whether a position of `fixed` may be in an alert of `raised`: both lie within the session, and
/// the position is not from after the alert. Whether the permission still stands only the log says:
/// [`super::evaluate`], the one caller of [`compose`], holds no fix once it was withdrawn.
fn disclosable(session: &SafetySession, fixed: Instant, raised: Instant) -> bool {
    parse_instant(&session.start).is_ok_and(|start| start <= fixed)
        && fixed <= raised
        && parse_instant(&session.expiry).is_ok_and(|end| raised <= end)
}

/// The alert `event` raises for `recipient` at `now`. A recipient the session does not list is
/// refused; a location goes only to a recipient allowed one, at that recipient's precision, and to
/// nobody once the session has expired.
pub fn compose(
    session: &SafetySession,
    recipient: &str,
    event: AlertEvent,
    now: Instant,
    last_observation: Option<Instant>,
    last_fix: Option<LastFix>,
) -> Result<SafetyAlert, Problem> {
    let precision = allowed_precision(session, recipient, event).ok_or_else(|| {
        refuse(
            "alert_unauthorized_recipient",
            "recipient",
            format!("'{recipient}' is not a recipient of this session"),
        )
    })?;
    let location = match (
        precision,
        last_fix.filter(|f| disclosable(session, f.at, now)),
    ) {
        (Precision::None, _) | (_, None) => None,
        (p, Some(f)) => {
            let (point, accuracy_m) = if p == Precision::Coarse {
                (
                    coarsen(f.point),
                    f.accuracy_m.saturating_add(COARSE_ERROR_M),
                )
            } else {
                (f.point, f.accuracy_m)
            };
            Some(AlertLocation {
                point,
                precision: p,
                accuracy_m,
                at: format_instant(f.at),
            })
        }
    };
    Ok(SafetyAlert {
        schema: SAFETY_ALERT_SCHEMA.into(),
        session: session.id.clone(),
        session_digest: session.digest(),
        recipient: recipient.into(),
        event,
        certainty: event.certainty(),
        raised_at: format_instant(now),
        last_observation_at: last_observation.map(format_instant),
        location,
        next_step: event.next_step().into(),
        delivery: DeliveryState::Simulated,
        receipts: vec![],
    })
}

impl SafetyAlert {
    /// The digest of the alert's content, receipts and delivery state left out.
    pub fn digest(&self) -> String {
        let mut v = serde_json::to_value(self).expect("alerts serialize");
        if let Value::Object(m) = &mut v {
            m.remove("receipts");
            m.remove("delivery");
        }
        digest_value(&v).expect("integers only")
    }

    /// The statement a recipient signs to acknowledge the alert.
    pub fn ack_statement(&self) -> Value {
        json!({"type": "gf.safety-alert-ack/v1", "alert": self.digest(),
               "recipient": self.recipient})
    }

    /// The recipient's acknowledgement receipt, signed with `key`.
    pub fn acknowledge(&self, key: &SigningKey, at: Instant) -> Receipt {
        Receipt {
            state: DeliveryState::Acknowledged,
            at: format_instant(at),
            record: None,
            signature: Some(sign_statement(key, &self.ack_statement())),
        }
    }

    /// The alert as text. SIMULATED leads, each unknown is said, and each known time carries its
    /// age in whole minutes when the alert was raised.
    pub fn render(&self) -> String {
        let certainty = match self.certainty {
            Certainty::Verified => "verified signal",
            Certainty::Unconfirmed => "unconfirmed",
            Certainty::Unknown => "unknown",
        };
        let age = |at: &str| match (parse_instant(&self.raised_at), parse_instant(at)) {
            (Ok(now), Ok(then)) if now >= then => format!("{} min old", (now - then) / 60),
            _ => "age unknown".into(),
        };
        let last = match &self.last_observation_at {
            None => "unknown".to_string(),
            Some(at) => format!("{at} ({})", age(at)),
        };
        let location = match &self.location {
            None => "not shared with you, or unknown".to_string(),
            Some(l) => format!(
                "{} {}, {} (lat_e7, lon_e7), within {} m, fix at {} ({})",
                format!("{:?}", l.precision).to_lowercase(),
                l.point.lat_e7,
                l.point.lon_e7,
                l.accuracy_m,
                l.at,
                age(&l.at)
            ),
        };
        let delivery = match self.delivery {
            DeliveryState::Simulated => "simulated: nothing was sent",
            DeliveryState::Attempted => "attempted; not known to be received",
            DeliveryState::Acknowledged => "acknowledged by the recipient",
            DeliveryState::Failed => "failed",
        };
        format!(
            "SIMULATED safety alert\n{}\nCertainty: {certainty}\nLast observation: {last}\n\
             Location: {location}\nNext step: {}\nDelivery: {delivery}",
            self.event.headline(),
            self.next_step
        )
    }
}

/// Whether `alert` is consistent with `session`: its recipient, location precision, derived
/// fields and every delivery claim. A state other than `simulated` needs a receipt of that state;
/// an acknowledgement needs the recipient's valid signature.
pub fn check_alert(session: &SafetySession, alert: &SafetyAlert) -> Result<(), Problem> {
    if alert.schema != SAFETY_ALERT_SCHEMA
        || alert.session != session.id
        || alert.session_digest != session.digest()
    {
        return Err(refuse(
            "alert_session",
            "session",
            "the alert names another schema, session or revision",
        ));
    }
    let Some(allowed) = allowed_precision(session, &alert.recipient, alert.event) else {
        return Err(refuse(
            "alert_unauthorized_recipient",
            "recipient",
            format!("'{}' is not a recipient of this session", alert.recipient),
        ));
    };
    if let Some(l) = &alert.location {
        let in_time = parse_instant(&l.at)
            .and_then(|f| Ok(disclosable(session, f, parse_instant(&alert.raised_at)?)))
            .unwrap_or(false);
        if !in_time {
            return Err(refuse(
                "alert_location_scope",
                "location",
                "a location is from the session, goes out within it and is never from after the alert",
            ));
        }
        let coarse_ok = l.precision != Precision::Coarse || coarsen(l.point) == l.point;
        if l.precision > allowed || l.precision == Precision::None || !coarse_ok {
            return Err(refuse(
                "alert_location_scope",
                "location",
                "the location is finer than the recipient may receive",
            ));
        }
        if l.precision == Precision::Coarse && l.accuracy_m < COARSE_ERROR_M {
            return Err(refuse(
                "alert_location_accuracy",
                "location.accuracy_m",
                format!("a coarse location is at best {COARSE_ERROR_M} m accurate"),
            ));
        }
    }
    if alert.certainty != alert.event.certainty() || alert.next_step != alert.event.next_step() {
        return Err(refuse(
            "alert_derived",
            "certainty",
            "certainty and next step are derived from the event, never written",
        ));
    }
    for t in [Some(&alert.raised_at), alert.last_observation_at.as_ref()]
        .into_iter()
        .flatten()
    {
        if parse_instant(t).is_err() {
            return Err(refuse("alert_malformed", "raised_at", "an instant"));
        }
    }
    for r in &alert.receipts {
        let ok = match r.state {
            DeliveryState::Simulated => false,
            DeliveryState::Attempted | DeliveryState::Failed => {
                r.record.as_deref().is_some_and(|s| !s.is_empty()) && r.signature.is_none()
            }
            DeliveryState::Acknowledged => {
                let key = session
                    .party(&alert.recipient)
                    .map(|p| p.public_key.as_str())
                    .unwrap_or_default();
                r.signature
                    .as_deref()
                    .is_some_and(|s| verify_statement(key, &alert.ack_statement(), s).is_ok())
            }
        };
        if !ok {
            return Err(refuse(
                "alert_receipt",
                "receipts",
                format!("a {:?} receipt without its evidence", r.state),
            ));
        }
    }
    let proven = alert.delivery == DeliveryState::Simulated
        || alert.receipts.iter().any(|r| r.state == alert.delivery);
    if !proven {
        return Err(refuse(
            "alert_delivery_unproven",
            "delivery",
            format!(
                "the alert claims {:?} with no receipt of it",
                alert.delivery
            ),
        ));
    }
    Ok(())
}
