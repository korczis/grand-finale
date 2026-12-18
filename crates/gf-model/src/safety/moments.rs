//! The moments of a replayed session (I0181): what happened, the phase it led to and who was told
//! what. One reading of a trace for every view, so the page, the browser and the command line tell
//! the same story. A position that arrived or a heartbeat that kept the rhythm is routine and is
//! left out; nothing else is.

use super::alert::{AlertEvent, Certainty};
use super::evaluate::SafetyTrace;
use super::lifecycle::Phase;
use super::session::Precision;
use serde::Serialize;

/// Events that only say the session goes on. One of them is a moment when it changed the phase.
const ROUTINE: [&str; 3] = ["geo.fix", "heartbeat.accepted", "geo.return"];

/// What one person was told, always simulated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Told {
    pub recipient: String,
    pub event: AlertEvent,
    pub certainty: Certainty,
    /// The precision of the position they were given; absent when they were given none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<Precision>,
}

/// One thing that happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moment {
    pub at: String,
    pub rule: String,
    /// The phase the session is in from this moment on.
    pub phase: Phase,
    pub told: Vec<Told>,
}

/// The rule whose event raises an alert.
pub fn raised_by(event: AlertEvent) -> &'static str {
    match event {
        AlertEvent::Reminder => "deadline.reminder",
        AlertEvent::Overdue => "deadline.escalation",
        AlertEvent::Sos => "sos.verified",
        AlertEvent::IncidentCandidate => "candidate.escalated",
        AlertEvent::ContactLost => "contact.lost",
        AlertEvent::Deviation => "geo.deviation",
    }
}

/// The moments of `trace`, in the order they happened.
pub fn moments(trace: &SafetyTrace) -> Vec<Moment> {
    let first = trace.transitions.first();
    let mut phase = first.map_or(trace.phase, |t| t.from);
    let mut out = Vec::new();
    for e in &trace.events {
        let moved = trace
            .transitions
            .iter()
            .rfind(|t| t.at == e.at && t.rule == e.rule);
        if let Some(t) = moved {
            phase = t.to;
        }
        let told: Vec<Told> = trace
            .alerts
            .iter()
            .filter(|a| a.raised_at == e.at && raised_by(a.event) == e.rule)
            .map(|a| Told {
                recipient: a.recipient.clone(),
                event: a.event,
                certainty: a.certainty,
                position: a.location.as_ref().map(|l| l.precision),
            })
            .collect();
        if moved.is_some() || !told.is_empty() || !ROUTINE.contains(&e.rule.as_str()) {
            out.push(Moment {
                at: e.at.clone(),
                rule: e.rule.clone(),
                phase,
                told,
            });
        }
    }
    out
}
