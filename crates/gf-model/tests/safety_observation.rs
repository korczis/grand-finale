//! The geo observation contract (I0112): an observation is evaluated only in the session and plan
//! it names; a replay from another session or plan digest, an unknown observer, a malformed shape
//! and a forged signature are refused with their own codes.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::observe::*;
use gf_model::safety::point::Point;
use gf_model::safety::session::SafetySession;
use support::{draft, signed};

fn fix(session: &SafetySession, seq: u64) -> GeoObservation {
    GeoObservation {
        schema: GEO_EVIDENCE_SCHEMA.into(),
        session: session.id.clone(),
        plan_digest: session.plan.digest.clone(),
        observer: "phone".into(),
        nonce: format!("n-{seq}"),
        seq,
        kind: ObservationKind::Fix,
        position: Some(Point::new(1_000_100, 1_000_200)),
        accuracy_m: Some(12),
        provenance: Provenance::Synthetic,
        sensor_time: "2027-03-01T15:05:00Z".into(),
        signature: String::new(),
    }
    .signed(&test_signing_key("phone"))
}

fn code(session: &SafetySession, obs: &GeoObservation) -> String {
    check_observation(session, obs).unwrap_err().code
}

#[test]
fn a_signed_fix_of_this_session_is_accepted() {
    let s = signed(draft());
    assert_eq!(check_observation(&s, &fix(&s, 1)), Ok(()));
    let json = serde_json::to_string(&fix(&s, 1)).unwrap();
    let back: GeoObservation = serde_json::from_str(&json).unwrap();
    assert_eq!(back, fix(&s, 1));
    assert!(serde_json::from_str::<GeoObservation>(&json.replacen('{', r#"{"x":1,"#, 1)).is_err());
}

#[test]
fn a_replay_from_another_session_or_plan_is_refused() {
    let here = signed(draft());
    let mut other = draft();
    other.id = "walk-home-2027-03-02".into();
    let other = signed(other);
    // validly signed, but for the other session
    let replayed = fix(&other, 1);
    assert_eq!(check_observation(&other, &replayed), Ok(()));
    assert_eq!(code(&here, &replayed), "geo_replay_session");

    let mut revised = draft();
    revised.plan.digest =
        "sha256:1111111111111111111111111111111111111111111111111111111111111111".into();
    let revised = signed(revised);
    let mut from_revised = fix(&revised, 1);
    from_revised.session = here.id.clone();
    let from_revised = from_revised.signed(&test_signing_key("phone"));
    assert_eq!(code(&here, &from_revised), "geo_replay_plan");
}

#[test]
fn unknown_observers_malformed_shapes_and_forgeries_are_refused() {
    let s = signed(draft());
    let mut o = fix(&s, 1);
    o.observer = "parent".into();
    assert_eq!(
        code(&s, &o.signed(&test_signing_key("parent"))),
        "geo_unknown_observer"
    );

    let mut o = fix(&s, 1);
    o.accuracy_m = None;
    assert_eq!(code(&s, &o), "geo_malformed");
    let mut o = fix(&s, 1);
    o.kind = ObservationKind::Unavailable;
    assert_eq!(code(&s, &o), "geo_malformed");
    let mut o = fix(&s, 1);
    o.position = Some(Point::new(900_000_001, 0));
    assert_eq!(code(&s, &o), "geo_malformed");
    let mut o = fix(&s, 1);
    o.sensor_time = "soon".into();
    assert_eq!(code(&s, &o), "geo_malformed");

    let mut o = fix(&s, 1);
    o.schema = "grand-finale.evidence/v1".into();
    assert_eq!(code(&s, &o), "geo_schema");

    // a moved position under the old signature
    let mut o = fix(&s, 1);
    o.position = Some(Point::new(1_000_100, 1_000_300));
    assert_eq!(code(&s, &o), "geo_forged");
    // signed by someone else's key
    let mut o = fix(&s, 1);
    o.signature = String::new();
    let o = o.signed(&test_signing_key("aunt"));
    assert_eq!(code(&s, &o), "geo_forged");

    // an unavailable report carries no position and is accepted
    let mut o = fix(&s, 2);
    o.kind = ObservationKind::Unavailable;
    o.position = None;
    o.accuracy_m = None;
    let o = o.signed(&test_signing_key("phone"));
    assert_eq!(check_observation(&s, &o), Ok(()));
}
