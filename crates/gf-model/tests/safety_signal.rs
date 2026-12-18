//! I0136: check-in, completion, heartbeat, SOS and incident candidate are distinct evidence.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::observe::Provenance;
use gf_model::safety::session::{ConfirmationKind, SafetySession};
use gf_model::safety::signal::*;
use support::*;

fn session() -> SafetySession {
    let mut s = draft();
    s.checkin.accepted = vec![
        ConfirmationKind::DeliberateCheckin,
        ConfirmationKind::SafeCompletion,
    ];
    s.checkin.heartbeat_s = Some(300);
    signed(s)
}

fn sig(s: &SafetySession, kind: SignalKind, from: &str) -> SafetySignal {
    SafetySignal {
        schema: SAFETY_SIGNAL_SCHEMA.into(),
        session: s.id.clone(),
        session_digest: s.digest(),
        kind,
        from: from.into(),
        seq: 1,
        challenge: (kind == SignalKind::Checkin).then(|| challenge(s, 0)),
        sensor: (kind == SignalKind::IncidentCandidate).then(|| Sensor {
            detector: "fall_detector".into(),
            provenance: Provenance::Synthetic,
        }),
        sensor_time: s.start.clone(),
        signature: String::new(),
    }
    .signed(&test_signing_key(from))
}

fn from_of(kind: SignalKind) -> &'static str {
    if kind.sent_by_subject() {
        "child"
    } else {
        "phone"
    }
}

fn code<T: std::fmt::Debug>(r: Result<T, gf_model::safety::Problem>) -> String {
    r.unwrap_err().code
}

#[test]
fn each_kind_means_one_thing() {
    let s = session();
    let open = challenge(&s, 0);
    let meanings: Vec<Meaning> = SignalKind::ALL
        .iter()
        .map(|&k| check_signal(&s, &sig(&s, k, from_of(k)), Some(&open)).unwrap())
        .collect();
    assert_eq!(
        meanings,
        vec![
            Meaning::Confirmation(ConfirmationKind::DeliberateCheckin),
            Meaning::Confirmation(ConfirmationKind::SafeCompletion),
            Meaning::Reachable,
            Meaning::Sos,
            Meaning::Candidate,
        ]
    );
}

#[test]
fn only_a_deliberate_check_in_or_a_completion_confirms() {
    let s = session();
    let open = challenge(&s, 0);
    for k in [
        SignalKind::Heartbeat,
        SignalKind::Sos,
        SignalKind::IncidentCandidate,
    ] {
        assert_eq!(
            code(confirmation(&s, &sig(&s, k, from_of(k)), Some(&open))),
            "not_a_confirmation",
            "{k:?}"
        );
    }
    assert_eq!(
        confirmation(&s, &sig(&s, SignalKind::Completion, "child"), None).unwrap(),
        ConfirmationKind::SafeCompletion
    );
}

#[test]
fn a_heartbeat_or_a_gps_update_is_never_a_check_in() {
    let s = session();
    // a device cannot send a check-in, even signed with its own key
    let mut forged = sig(&s, SignalKind::Checkin, "child");
    forged.from = "phone".into();
    let forged = forged.signed(&test_signing_key("phone"));
    assert_eq!(
        code(check_signal(&s, &forged, Some(&challenge(&s, 0)))),
        "signal_sender"
    );
    // a heartbeat relabelled as a check-in breaks its signature
    let mut hb = sig(&s, SignalKind::Heartbeat, "phone");
    hb.kind = SignalKind::Checkin;
    hb.from = "child".into();
    hb.challenge = Some(challenge(&s, 0));
    assert_eq!(
        code(check_signal(&s, &hb, Some(&challenge(&s, 0)))),
        "signal_forged"
    );
    // a geo fix does not parse as a signal at all
    let fix = fix_entry(
        &s,
        "phone",
        0,
        60,
        gf_model::safety::point::Point::new(0, 0),
        10,
    );
    let json = serde_json::to_string(&fix.observation).unwrap();
    assert!(serde_json::from_str::<SafetySignal>(&json).is_err());
}

#[test]
fn a_check_in_answers_exactly_the_open_challenge() {
    let s = session();
    let c = sig(&s, SignalKind::Checkin, "child");
    assert!(check_signal(&s, &c, Some(&challenge(&s, 0))).is_ok());
    // a later challenge, no open challenge, or a wrong nonce
    assert_eq!(
        code(check_signal(&s, &c, Some(&challenge(&s, 1)))),
        "signal_wrong_challenge"
    );
    assert_eq!(code(check_signal(&s, &c, None)), "signal_wrong_challenge");
    let mut wrong = sig(&s, SignalKind::Checkin, "child");
    wrong.challenge = Some(Challenge {
        n: 0,
        nonce: "sha256:00".into(),
    });
    let wrong = wrong.signed(&test_signing_key("child"));
    assert_eq!(
        code(check_signal(&s, &wrong, Some(&challenge(&s, 0)))),
        "signal_wrong_challenge"
    );
    // challenges differ by number and by session revision
    assert_ne!(challenge(&s, 0), challenge(&s, 1));
    let mut other = draft();
    other.expected_at = "2027-03-01T15:45:00Z".into();
    assert_ne!(challenge(&signed(other), 0).nonce, challenge(&s, 0).nonce);
}

#[test]
fn a_signal_is_bound_to_one_session_revision() {
    let s = session();
    let mut other = draft();
    other.id = "walk-home-2027-03-02".into();
    let other = signed(other);
    for k in SignalKind::ALL {
        let foreign = sig(&other, k, from_of(k));
        assert_eq!(
            code(check_signal(&s, &foreign, Some(&challenge(&other, 0)))),
            "signal_replay_session",
            "{k:?}"
        );
    }
    let mut stale = sig(&s, SignalKind::Sos, "child");
    stale.session_digest = "sha256:00".into();
    assert_eq!(
        code(check_signal(&s, &stale, None)),
        "signal_replay_session"
    );
}

#[test]
fn an_sos_comes_from_the_subject_and_a_candidate_from_a_device() {
    let s = session();
    assert_eq!(
        code(check_signal(&s, &sig(&s, SignalKind::Sos, "parent"), None)),
        "signal_sender"
    );
    assert_eq!(
        code(check_signal(
            &s,
            &sig(&s, SignalKind::IncidentCandidate, "child"),
            None
        )),
        "signal_sender"
    );
    assert_eq!(
        code(check_signal(
            &s,
            &sig(&s, SignalKind::Heartbeat, "aunt"),
            None
        )),
        "signal_sender"
    );
}

#[test]
fn an_incident_candidate_carries_its_sensor_and_is_never_confirmed() {
    let s = session();
    let mut bare = sig(&s, SignalKind::IncidentCandidate, "phone");
    bare.sensor = None;
    let bare = bare.signed(&test_signing_key("phone"));
    assert_eq!(code(check_signal(&s, &bare, None)), "signal_malformed");
    let mut unnamed = sig(&s, SignalKind::IncidentCandidate, "phone");
    unnamed.sensor.as_mut().unwrap().detector.clear();
    assert_eq!(code(check_signal(&s, &unnamed, None)), "signal_malformed");
    // a heartbeat cannot carry a sensor, an SOS cannot carry a challenge
    let mut hb = sig(&s, SignalKind::Heartbeat, "phone");
    hb.sensor = Some(Sensor {
        detector: "fall_detector".into(),
        provenance: Provenance::Synthetic,
    });
    assert_eq!(code(check_signal(&s, &hb, None)), "signal_malformed");
    let mut sos = sig(&s, SignalKind::Sos, "child");
    sos.challenge = Some(challenge(&s, 0));
    assert_eq!(code(check_signal(&s, &sos, None)), "signal_malformed");
    // there is no field that could confirm it
    let mut v = serde_json::to_value(sig(&s, SignalKind::IncidentCandidate, "phone")).unwrap();
    v["confirmed"] = true.into();
    assert!(serde_json::from_value::<SafetySignal>(v).is_err());
    assert_eq!(
        check_signal(&s, &sig(&s, SignalKind::IncidentCandidate, "phone"), None).unwrap(),
        Meaning::Candidate
    );
}

#[test]
fn a_kind_the_session_does_not_accept_is_refused() {
    let s = signed(draft()); // accepts a safe completion only
    assert_eq!(
        code(check_signal(
            &s,
            &sig(&s, SignalKind::Checkin, "child"),
            Some(&challenge(&s, 0))
        )),
        "signal_not_accepted"
    );
    let mut bad = sig(&s, SignalKind::Sos, "child");
    bad.schema = "grand-finale.safety-signal/v0".into();
    assert_eq!(code(check_signal(&s, &bad, None)), "signal_schema");
    let mut time = sig(&s, SignalKind::Sos, "child");
    time.sensor_time = "yesterday".into();
    assert_eq!(code(check_signal(&s, &time, None)), "signal_malformed");
    let mut forged = sig(&s, SignalKind::Sos, "child");
    forged.seq = 2;
    assert_eq!(code(check_signal(&s, &forged, None)), "signal_forged");
}
