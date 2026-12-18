//! The safety session contract and its validation (I0111): every invalid session is refused, a
//! changed session needs a new signature, and every plan/v1 fixture keeps its digest.

use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::safety::fence::{FenceKind, FenceRole, Geofence};
use gf_model::safety::point::Point;
use gf_model::safety::session::*;
use gf_model::validate::plan_digest;
use gf_model::Plan;

fn party(id: &str, label: &str) -> Party {
    Party {
        id: id.into(),
        label: label.into(),
        public_key: test_public_key(id),
    }
}

/// A fictional walk home: start 15:00, expected 15:40, expiry 16:30 (synthetic coordinates near
/// 0° N 0° E, open sea, no address).
fn draft() -> SafetySession {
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
        },
        retention_s: 7 * 86_400,
        stop: StopPolicy {
            cancel_by: vec!["child".into(), "parent".into()],
            cancel_grace_s: 60,
            emergency_stop_by: vec!["child".into(), "parent".into()],
        },
        authorization: vec![],
    }
}

fn signed(s: SafetySession) -> SafetySession {
    approve(s, "parent", &test_signing_key("parent"))
}

fn codes(s: &SafetySession) -> Vec<String> {
    s.validate().into_iter().map(|p| p.code).collect()
}

fn refused(s: SafetySession, code: &str) {
    let c = codes(&signed(s));
    assert!(c.iter().any(|x| x == code), "expected {code}, got {c:?}");
}

#[test]
fn a_signed_session_is_valid() {
    let s = signed(draft());
    assert_eq!(s.validate(), vec![]);
}

#[test]
fn json_round_trips_and_refuses_unknown_fields() {
    let s = signed(draft());
    let json = serde_json::to_string(&s).unwrap();
    let back: SafetySession = serde_json::from_str(&json).unwrap();
    assert_eq!(back, s);
    let extra = json.replacen('{', r#"{"covert":true,"#, 1);
    assert!(serde_json::from_str::<SafetySession>(&extra).is_err());
    // the default precision is none (alert-only disclosure)
    let r: Recipient = serde_json::from_str(r#"{"party":"aunt"}"#).unwrap();
    assert_eq!(r.precision, Precision::None);
}

#[test]
fn an_unsigned_or_changed_session_is_refused() {
    assert!(codes(&draft()).contains(&"session_unauthorized".to_string()));
    // a material change after signing: a new recipient
    let mut s = signed(draft());
    s.recipients.push(Recipient {
        party: "phone".into(),
        precision: Precision::Exact,
    });
    assert!(codes(&s).contains(&"authorization_stale".to_string()));
    // a forged signature
    let mut s = signed(draft());
    s.authorization[0].signature = "00".repeat(64);
    assert!(codes(&s).contains(&"authorization_invalid".to_string()));
    // the digest ignores the authorization itself
    assert_eq!(draft().digest(), signed(draft()).digest());
}

#[test]
fn refuses_times_out_of_order() {
    let mut s = draft();
    s.expiry = s.start.clone();
    refused(s, "session_expiry_before_start");
    let mut s = draft();
    s.max_duration_s = 3600;
    refused(s, "session_too_long");
    let mut s = draft();
    s.expected_at = "2027-03-01T17:00:00Z".into();
    refused(s, "session_expected_outside");
    let mut s = draft();
    s.deadlines.escalate_after_s = 3600;
    refused(s, "deadlines_after_expiry");
    let mut s = draft();
    s.deadlines.reminder_after_s = s.deadlines.escalate_after_s;
    refused(s, "deadlines_order");
    let mut s = draft();
    s.start = "yesterday".into();
    refused(s, "session_instant");
}

#[test]
fn refuses_missing_people() {
    let mut s = draft();
    s.recipients.clear();
    refused(s, "session_no_recipients");
    let mut s = draft();
    s.observers.clear();
    refused(s, "session_no_observers");
    let mut s = draft();
    s.recipients.push(s.recipients[0].clone());
    refused(s, "recipient_duplicate");
    let mut s = draft();
    s.recipients[1].party = "stranger".into();
    refused(s, "party_unknown");
    let mut s = draft();
    s.parties.push(party("child", "Again"));
    refused(s, "party_duplicate");
    let mut s = draft();
    s.parties[3].public_key = "abc".into();
    refused(s, "party_key");
    let mut s = draft();
    s.organizer = "aunt".into();
    refused(s, "organizer_not_authorized");
    let mut s = draft();
    s.authorizing.clear();
    refused(s, "session_unauthorized");
}

#[test]
fn refuses_heartbeat_as_confirmation_and_a_session_the_subject_cannot_end() {
    let mut s = draft();
    s.checkin.accepted.push(ConfirmationKind::DeviceHeartbeat);
    refused(s, "heartbeat_is_not_confirmation");
    let mut s = draft();
    s.checkin.accepted.clear();
    refused(s, "checkin_accepted");
    let mut s = draft();
    s.checkin.cadence_s = 0;
    refused(s, "checkin_cadence");
    let mut s = draft();
    s.stop.cancel_by.retain(|p| p != "child");
    refused(s, "subject_cannot_stop");
    let mut s = draft();
    s.stop.emergency_stop_by = vec!["parent".into()];
    refused(s, "subject_cannot_stop");
}

#[test]
fn refuses_bad_bounds_schema_and_fences() {
    let mut s = draft();
    s.retention_s = 0;
    refused(s, "retention_zero");
    let mut s = draft();
    s.location.max_fix_age_s = 0;
    refused(s, "location_bounds");
    let mut s = draft();
    s.schema = "grand-finale.plan/v1".into();
    refused(s, "session_schema");
    let mut s = draft();
    s.id = String::new();
    refused(s, "session_id_empty");
    let mut s = draft();
    s.plan.digest = "md5:x".into();
    refused(s, "session_plan_digest");
    let mut s = draft();
    s.geofences[0].radius_m = Some(0);
    refused(s, "fence_radius_zero");
}

#[test]
fn every_plan_fixture_keeps_its_digest() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let plan: Plan = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let signed = plan.authorization.as_ref().expect("fixtures are signed");
        assert_eq!(plan_digest(&plan), signed.digest, "{}", path.display());
        checked += 1;
    }
    assert!(checked >= 3, "{checked} plan fixtures");
}
