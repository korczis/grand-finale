//! The session lifecycle (I0138): where a session stands, kept apart from what the geography
//! shows ([`super::track`]) and from what happened to an alert ([`super::alert::DeliveryState`]).
//!
//! `draft → authorized → scheduled → active`, then among the live phases (`active`,
//! `checkin_pending`, `attention`, `escalating`, `paused_unknown`) as the evidence and the clock
//! decide, until one of the terminal phases: `resolved`, `expired` or `cancelled`. Nothing leaves
//! a terminal phase, nothing returns to `draft`, `authorized` or `scheduled` once the session is
//! live, and a session is never resolved before it starts.

use super::Problem;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Written, not yet signed by every authorizing party.
    Draft,
    /// Signed; not yet handed to an observer.
    Authorized,
    /// Handed to an observer, before its start.
    Scheduled,
    /// Running; nothing is due.
    Active,
    /// A check-in or the completion is due.
    CheckinPending,
    /// A reminder went to the subject, or the geography shows a deviation.
    Attention,
    /// The recipients were alerted.
    Escalating,
    /// What the session watches is unknown: no position, or no device heartbeat. Never danger.
    PausedUnknown,
    /// The subject completed the session on purpose.
    Resolved,
    /// The session reached its expiry.
    Expired,
    /// A party allowed to stop it did.
    Cancelled,
}

impl Phase {
    pub const ALL: [Phase; 11] = [
        Phase::Draft,
        Phase::Authorized,
        Phase::Scheduled,
        Phase::Active,
        Phase::CheckinPending,
        Phase::Attention,
        Phase::Escalating,
        Phase::PausedUnknown,
        Phase::Resolved,
        Phase::Expired,
        Phase::Cancelled,
    ];

    pub fn terminal(self) -> bool {
        matches!(self, Phase::Resolved | Phase::Expired | Phase::Cancelled)
    }

    pub fn live(self) -> bool {
        matches!(
            self,
            Phase::Active
                | Phase::CheckinPending
                | Phase::Attention
                | Phase::Escalating
                | Phase::PausedUnknown
        )
    }

    /// Whether `self → to` is a legal move.
    pub fn can_move_to(self, to: Phase) -> bool {
        match self {
            Phase::Draft => to == Phase::Authorized,
            Phase::Authorized => matches!(to, Phase::Scheduled | Phase::Cancelled),
            Phase::Scheduled => matches!(to, Phase::Active | Phase::Cancelled | Phase::Expired),
            p if p.live() => to != p && (to.live() || to.terminal()),
            _ => false,
        }
    }
}

/// `Ok` for a legal move, `illegal_transition` otherwise.
pub fn check_transition(from: Phase, to: Phase) -> Result<(), Problem> {
    if from.can_move_to(to) {
        Ok(())
    } else {
        Err(Problem {
            code: "illegal_transition".into(),
            path: "phase".into(),
            message: format!("a session cannot move from {from:?} to {to:?}"),
        })
    }
}
