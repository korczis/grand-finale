//! Safety scenarios `grand-finale.safety-scenario/v1` (I0114, I0139): a fixture session, a list
//! of timed steps, and what the replay must show. Each step becomes a signed log entry with the
//! fixture parties' test keys, so a scenario replays to the same trace on every machine; the
//! recorded trace beside it is generated (`cargo xtask gen`) and checked in CI.
//!
//! Besides its own expectations, every scenario is held to the rules no case may break:
//!
//! - a session resolves only on the subject's accepted completion, never on an arrival;
//! - a verified alert needs a verified SOS, a candidate alert an accepted incident candidate;
//! - every alert is SIMULATED and no text says "accident";
//! - once the session ends, nothing is raised after its end.

use super::alert::{AlertEvent, Certainty, DeliveryState};
use super::evaluate::{safety_evaluate, Item, SafetyEntry, SafetyTrace, StopKind, StopRequest};
use super::lifecycle::Phase;
use super::moments::{moments, Moment};
use super::observe::{GeoObservation, ObservationKind, Provenance, GEO_EVIDENCE_SCHEMA};
use super::point::Point;
use super::session::{approve, Party, Precision, Recipient, SafetySession};
use super::signal::{challenge, SafetySignal, Sensor, SignalKind, SAFETY_SIGNAL_SCHEMA};
use super::Problem;
use crate::crypto::{test_public_key, test_signing_key};
use crate::time::{format_instant, parse_instant, Instant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SAFETY_SCENARIO_SCHEMA: &str = "grand-finale.safety-scenario/v1";

/// What happens at one step. Signals come from the subject (check-in, completion, SOS) or from
/// the session's first observer device (heartbeat, candidate, position).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Act {
    Fix {
        lat_e7: i64,
        lon_e7: i64,
        accuracy_m: u32,
    },
    Unavailable,
    PermissionRevoked,
    Checkin {
        n: u32,
    },
    Completion,
    Heartbeat,
    Sos,
    Candidate {
        detector: String,
    },
    Cancel {
        by: String,
    },
    EmergencyStop {
        by: String,
    },
    /// Dismiss the candidate raised at step `candidate`.
    Dismiss {
        by: String,
        candidate: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Host receive time on the session's day, `HH:MM` or `HH:MM:SS`.
    pub at: String,
    pub act: Act,
}

/// A change made to the signed session without a new authorization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Amend {
    AddRecipient {
        party: String,
        label: String,
        precision: Precision,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub phase: Phase,
    /// Exact alert counts per event; an event not listed must not occur.
    #[serde(default)]
    pub alerts: BTreeMap<AlertEvent, u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent_rules: Vec<String>,
    /// Whether the recipients' alerts carry a location (at their precision).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub located: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SafetyScenario {
    pub schema: String,
    pub id: String,
    pub title: String,
    pub summary: String,
    /// The fixture session's id.
    pub session: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amend: Vec<Amend>,
    pub steps: Vec<Step>,
    /// When the replay is read, `HH:MM` on the session's day.
    pub now: String,
    pub expect: Expect,
}

fn problem(code: &str, message: impl Into<String>) -> Problem {
    Problem {
        code: code.into(),
        path: "scenario".into(),
        message: message.into(),
    }
}

/// `HH:MM` or `HH:MM:SS` on the day the session starts.
pub fn clock(session: &SafetySession, hhmm: &str) -> Result<Instant, Problem> {
    let full = if hhmm.len() == 5 {
        format!("{hhmm}:00")
    } else {
        hhmm.to_string()
    };
    let day = session.start.get(..10).unwrap_or_default();
    parse_instant(&format!("{day}T{full}Z")).map_err(|_| {
        problem(
            "scenario_clock",
            format!("'{hhmm}' is not HH:MM or HH:MM:SS"),
        )
    })
}

/// The session as the scenario runs it: the signed fixture with any unsigned amendment.
pub fn amended(session: &SafetySession, sc: &SafetyScenario) -> SafetySession {
    let mut s = session.clone();
    for a in &sc.amend {
        match a {
            Amend::AddRecipient {
                party,
                label,
                precision,
            } => {
                s.parties.push(Party {
                    id: party.clone(),
                    label: label.clone(),
                    public_key: test_public_key(party),
                });
                s.recipients.push(Recipient {
                    party: party.clone(),
                    precision: *precision,
                });
            }
        }
    }
    s
}

/// The fixture session with every party's published test key, signed by every authorizing party.
pub fn signed_fixture(mut session: SafetySession) -> SafetySession {
    for p in &mut session.parties {
        p.public_key = test_public_key(&p.id);
    }
    session.authorization.clear();
    for by in session.authorizing.clone() {
        session = approve(session, &by, &test_signing_key(&by));
    }
    session
}

/// The scenario's steps as signed log entries; log position and every sender's own counter are
/// the step's index.
pub fn materialize(s: &SafetySession, sc: &SafetyScenario) -> Result<Vec<SafetyEntry>, Problem> {
    let device = s
        .observers
        .first()
        .cloned()
        .ok_or_else(|| problem("scenario_observer", "the session has no observer device"))?;
    let mut log = vec![];
    for (i, step) in sc.steps.iter().enumerate() {
        let seq = i as u64;
        let at = format_instant(clock(s, &step.at)?);
        let signal = |kind: SignalKind, from: &str, n: Option<u32>, sensor: Option<Sensor>| {
            Item::Signal(
                SafetySignal {
                    schema: SAFETY_SIGNAL_SCHEMA.into(),
                    session: s.id.clone(),
                    session_digest: s.digest(),
                    kind,
                    from: from.into(),
                    seq,
                    challenge: n.map(|n| challenge(s, n)),
                    sensor,
                    sensor_time: at.clone(),
                    signature: String::new(),
                }
                .signed(&test_signing_key(from)),
            )
        };
        let geo = |kind: ObservationKind, fix: Option<(Point, u32)>| {
            Item::Geo(
                GeoObservation {
                    schema: GEO_EVIDENCE_SCHEMA.into(),
                    session: s.id.clone(),
                    plan_digest: s.plan.digest.clone(),
                    observer: device.clone(),
                    nonce: format!("{device}-{seq}"),
                    seq,
                    kind,
                    position: fix.map(|f| f.0),
                    accuracy_m: fix.map(|f| f.1),
                    provenance: Provenance::Synthetic,
                    sensor_time: at.clone(),
                    signature: String::new(),
                }
                .signed(&test_signing_key(&device)),
            )
        };
        let stop = |by: &str, kind: StopKind, candidate: Option<u64>| {
            Item::Stop(
                StopRequest {
                    session: s.id.clone(),
                    session_digest: s.digest(),
                    by: by.into(),
                    kind,
                    candidate,
                    signature: String::new(),
                }
                .signed(&test_signing_key(by)),
            )
        };
        let item = match &step.act {
            Act::Fix {
                lat_e7,
                lon_e7,
                accuracy_m,
            } => geo(
                ObservationKind::Fix,
                Some((Point::new(*lat_e7, *lon_e7), *accuracy_m)),
            ),
            Act::Unavailable => geo(ObservationKind::Unavailable, None),
            Act::PermissionRevoked => geo(ObservationKind::PermissionRevoked, None),
            Act::Checkin { n } => signal(SignalKind::Checkin, &s.subject, Some(*n), None),
            Act::Completion => signal(SignalKind::Completion, &s.subject, None, None),
            Act::Heartbeat => signal(SignalKind::Heartbeat, &device, None, None),
            Act::Sos => signal(SignalKind::Sos, &s.subject, None, None),
            Act::Candidate { detector } => signal(
                SignalKind::IncidentCandidate,
                &device,
                None,
                Some(Sensor {
                    detector: detector.clone(),
                    provenance: Provenance::Synthetic,
                }),
            ),
            Act::Cancel { by } => stop(by, StopKind::Cancel, None),
            Act::EmergencyStop { by } => stop(by, StopKind::EmergencyStop, None),
            Act::Dismiss { by, candidate } => stop(by, StopKind::Dismiss, Some(*candidate)),
        };
        log.push(SafetyEntry { seq, at, item });
    }
    Ok(log)
}

/// Every way `trace` breaks the scenario's expectations or the rules no case may break.
pub fn failures(sc: &SafetyScenario, trace: &SafetyTrace) -> Vec<String> {
    let mut f = vec![];
    let x = &sc.expect;
    let has = |rule: &str| trace.events.iter().any(|e| e.rule == rule);
    if trace.phase != x.phase {
        f.push(format!(
            "phase: expected {:?}, got {:?}",
            x.phase, trace.phase
        ));
    }
    for event in AlertEvent::ALL {
        let want = x.alerts.get(&event).copied().unwrap_or(0) as usize;
        let got = trace.alerts.iter().filter(|a| a.event == event).count();
        if want != got {
            f.push(format!("alerts {event:?}: expected {want}, got {got}"));
        }
    }
    for r in &x.rules {
        if !has(r) {
            f.push(format!("rule {r} missing"));
        }
    }
    for r in &x.absent_rules {
        if has(r) {
            f.push(format!("rule {r} present"));
        }
    }
    if let Some(located) = x.located {
        let any = trace.alerts.iter().any(|a| a.location.is_some());
        if any != located {
            f.push(format!("located: expected {located}, got {any}"));
        }
    }
    // the rules no case may break
    if trace.phase == Phase::Resolved && !has("completion.accepted") {
        f.push("resolved without the subject's completion".into());
    }
    for a in &trace.alerts {
        if a.certainty == Certainty::Verified && !has("sos.verified") {
            f.push("a verified alert without a verified SOS".into());
        }
        if a.event == AlertEvent::IncidentCandidate && !has("candidate.raised") {
            f.push("a candidate alert without a candidate".into());
        }
        let text = a.render();
        if !text.starts_with("SIMULATED") || text.to_lowercase().contains("accident") {
            f.push(format!("alert text: {text}"));
        }
        if a.delivery != DeliveryState::Simulated {
            f.push("an alert claims a delivery".into());
        }
    }
    if trace.phase.terminal() {
        if let Some(end) = trace.transitions.last() {
            if trace.alerts.iter().any(|a| a.raised_at > end.at) {
                f.push("an alert raised after the session ended".into());
            }
        }
    }
    f
}

/// Run `sc` against the signed fixture `session`: its trace and its failures.
pub fn run_scenario(
    session: &SafetySession,
    sc: &SafetyScenario,
) -> Result<(SafetyTrace, Vec<String>), Problem> {
    if sc.schema != SAFETY_SCENARIO_SCHEMA || sc.session != session.id {
        return Err(problem(
            "scenario_session",
            format!("'{}' names another schema or session", sc.id),
        ));
    }
    let s = amended(session, sc);
    let log = materialize(&s, sc)?;
    let now = format_instant(clock(&s, &sc.now)?);
    let trace = safety_evaluate(&s, &log, &now)?;
    let f = failures(sc, &trace);
    Ok((trace, f))
}

/// A replay as the command line and the browser hand it over: one shape, so equal JSON means the
/// same run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SafetyRun {
    pub trace: SafetyTrace,
    pub trace_digest: String,
    /// The trace read for people: what happened, the phase and who was told what.
    pub moments: Vec<Moment>,
    pub failures: Vec<String>,
}

/// [`run_scenario`] with the digest of its trace.
pub fn simulate(session: &SafetySession, sc: &SafetyScenario) -> Result<SafetyRun, Problem> {
    let (trace, failures) = run_scenario(session, sc)?;
    Ok(SafetyRun {
        trace_digest: trace.digest(),
        moments: moments(&trace),
        trace,
        failures,
    })
}
