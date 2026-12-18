//! Shared fixtures of the Safety Sessions tests: a fictional, signed walk-home session.
#![allow(dead_code)]

use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::safety::fence::{FenceKind, FenceRole, Geofence};
use gf_model::safety::point::Point;
use gf_model::safety::session::*;
use gf_model::safety::smooth::Smoothing;

pub fn party(id: &str, label: &str) -> Party {
    Party {
        id: id.into(),
        label: label.into(),
        public_key: test_public_key(id),
    }
}

/// A fictional walk home: start 15:00, expected 15:40, expiry 16:30 (synthetic coordinates near
/// 0° N 0° E, open sea, no address).
pub fn draft() -> SafetySession {
    SafetySession {
        schema: SAFETY_SESSION_SCHEMA.into(),
        id: "walk-home-2027-03-01".into(),
        plan: PlanRef {
            id: "walk-home".into(),
            revision: 1,
            digest: "sha256:0000000000000000000000000000000000000000000000000000000000000000"
                .into(),
        },
        parties: vec![
            party("child", "Ema"),
            party("parent", "Parent"),
            party("phone", "Ema's phone"),
            party("aunt", "Second contact"),
        ],
        subject: "child".into(),
        organizer: "parent".into(),
        authorizing: vec!["parent".into()],
        observers: vec!["phone".into()],
        start: "2027-03-01T15:00:00Z".into(),
        expected_at: "2027-03-01T15:40:00Z".into(),
        expiry: "2027-03-01T16:30:00Z".into(),
        max_duration_s: 2 * 3600,
        geofences: vec![Geofence {
            id: "home".into(),
            kind: FenceKind::Circle,
            role: FenceRole::Destination,
            label: "Home".into(),
            node: None,
            hysteresis_m: 15,
            min_dwell_s: 60,
            center: Some(Point::new(1_000_000, 1_000_000)),
            radius_m: Some(60),
            rings: None,
            path: None,
            half_width_m: None,
        }],
        checkin: Checkin {
            cadence_s: 40 * 60,
            accepted: vec![ConfirmationKind::SafeCompletion],
            heartbeat_s: None,
        },
        deadlines: Deadlines {
            reminder_after_s: 5 * 60,
            escalate_after_s: 10 * 60,
        },
        recipients: vec![
            Recipient {
                party: "parent".into(),
                precision: Precision::Exact,
            },
            Recipient {
                party: "aunt".into(),
                precision: Precision::None,
            },
        ],
        location: LocationPolicy {
            max_fix_age_s: 180,
            max_speed_mps: 15,
            smoothing: Smoothing::default(),
        },
        retention_s: 7 * 86_400,
        stop: StopPolicy {
            cancel_by: vec!["child".into(), "parent".into()],
            cancel_grace_s: 60,
            emergency_stop_by: vec!["child".into(), "parent".into()],
        },
        guardians: vec![],
        authorization: vec![],
    }
}

pub fn signed(s: SafetySession) -> SafetySession {
    approve(s, "parent", &test_signing_key("parent"))
}
