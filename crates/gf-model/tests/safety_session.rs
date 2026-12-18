//! The safety session contract and its validation (I0111): every invalid session is refused, a
//! changed session needs a new signature, and every plan/v1 fixture keeps its digest.

mod support;

use gf_model::safety::session::*;
use gf_model::validate::plan_digest;
use gf_model::Plan;
use support::{draft, party, signed};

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
    s.location.smoothing.min_cutoff_mhz = 0;
    refused(s, "smoothing_bounds");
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
