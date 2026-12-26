//! The ways through a safety session that no published case takes: a signal sent twice, a stop
//! that is malformed or too late, evidence before the start, and a case that expects the wrong end.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::alert::{AlertEvent, Certainty, DeliveryState};
use gf_model::safety::evaluate::*;
use gf_model::safety::lifecycle::Phase;
use gf_model::safety::observe::Provenance;
use gf_model::safety::point::Point;
use gf_model::safety::scenario::*;
use gf_model::safety::session::SafetySession;
use gf_model::safety::signal::*;
use gf_model::time::{format_instant, parse_instant};
use support::*;

fn at(s: &SafetySession, minutes: i64) -> String {
    format_instant(parse_instant(&s.start).unwrap() + minutes * 60)
}

fn signal(s: &SafetySession, seq: u64, own: u64, minutes: i64, kind: SignalKind) -> SafetyEntry {
    let device = matches!(kind, SignalKind::Heartbeat | SignalKind::IncidentCandidate);
    let from = if device { "phone" } else { "child" };
    let sent = SafetySignal {
        schema: SAFETY_SIGNAL_SCHEMA.into(),
        session: s.id.clone(),
        session_digest: s.digest(),
        kind,
        from: from.into(),
        seq: own,
        challenge: None,
        sensor: (kind == SignalKind::IncidentCandidate).then(|| Sensor {
            detector: "fall_detector".into(),
            provenance: Provenance::Synthetic,
        }),
        sensor_time: at(s, minutes),
        signature: String::new(),
    };
    SafetyEntry {
        seq,
        at: at(s, minutes),
        item: Item::Signal(sent.signed(&test_signing_key(from))),
    }
}

fn stop(s: &SafetySession, seq: u64, change: impl FnOnce(&mut StopRequest)) -> SafetyEntry {
    let mut r = StopRequest {
        session: s.id.clone(),
        session_digest: s.digest(),
        by: "parent".into(),
        kind: StopKind::Cancel,
        candidate: None,
        signature: String::new(),
    };
    change(&mut r);
    SafetyEntry {
        seq,
        at: at(s, 10),
        item: Item::Stop(r.signed(&test_signing_key("parent"))),
    }
}

/// A walk home that watches no place.
fn session() -> SafetySession {
    let mut s = draft();
    s.geofences.clear();
    signed(s)
}

/// The refusals and other events of a log, as `rule` or `rule: code`.
fn told(s: &SafetySession, log: &[SafetyEntry], minutes: i64) -> Vec<String> {
    let t = safety_evaluate(s, log, &at(s, minutes)).unwrap();
    let say = |e: &SessionEvent| match &e.code {
        Some(code) => format!("{}: {code}", e.rule),
        None => e.rule.clone(),
    };
    t.events.iter().map(say).collect()
}

#[test]
fn a_signal_or_an_entry_sent_twice_counts_once() {
    let s = session();
    let beat = |seq, own, minutes| signal(&s, seq, own, minutes, SignalKind::Heartbeat);
    let t = told(&s, &[beat(0, 5, 1), beat(1, 5, 2), beat(1, 6, 3)], 4);
    let has = |rule: &str| t.iter().filter(|x| *x == rule).count();
    assert_eq!(has("heartbeat.accepted"), 1, "{t:?}");
    assert_eq!(has("signal.refused: signal_replay"), 1, "{t:?}");
    assert_eq!(has("evidence.refused: seq_reused"), 1, "{t:?}");
}

#[test]
fn a_candidate_raised_again_does_not_start_its_grace_again() {
    let s = session();
    let raise = |seq| signal(&s, seq, seq, 5, SignalKind::IncidentCandidate);
    let t = told(&s, &[raise(0), raise(1)], 5);
    assert!(t.contains(&"candidate.raised".to_string()), "{t:?}");
    assert!(t.contains(&"candidate.repeated".to_string()), "{t:?}");
}

#[test]
fn what_comes_before_the_start_or_from_another_session_changes_nothing() {
    let s = session();
    let t = told(&s, &[signal(&s, 0, 0, -5, SignalKind::Sos)], 1);
    assert!(t.contains(&"evidence.before_start".to_string()), "{t:?}");
    assert!(!t.contains(&"sos.verified".to_string()), "{t:?}");

    type Change = fn(&mut StopRequest);
    let cases: [(&str, Change); 3] = [
        ("stop_replay_session", |r| r.session = "another-walk".into()),
        ("stop_malformed", |r| r.candidate = Some(0)),
        ("candidate_not_open", |r| {
            r.kind = StopKind::Dismiss;
            r.candidate = Some(3);
        }),
    ];
    for (code, change) in cases {
        let t = told(&s, &[stop(&s, 0, change)], 11);
        assert!(t.contains(&format!("stop.refused: {code}")), "{t:?}");
    }
}

fn case(name: &str, id: &str) -> (SafetySession, SafetyScenario) {
    let root = format!("{}/../../fixtures/safety", env!("CARGO_MANIFEST_DIR"));
    let text = |path: String| std::fs::read_to_string(path).unwrap();
    (
        serde_json::from_str(&text(format!("{root}/{name}.session.json"))).unwrap(),
        serde_json::from_str(&text(format!("{root}/{name}/{id}.scenario.json"))).unwrap(),
    )
}

#[test]
fn a_case_that_cannot_be_played_says_why() {
    let (mut s, mut sc) = case("walk-home", "arrives-and-confirms");
    let minute = clock(&s, "15:01").unwrap();
    assert_eq!(clock(&s, "15:01:00").unwrap(), minute);
    sc.now = "late".into();
    assert_eq!(run_scenario(&s, &sc).unwrap_err().code, "scenario_clock");
    s.observers.clear();
    assert_eq!(materialize(&s, &sc).unwrap_err().code, "scenario_observer");
}

#[test]
fn an_emergency_stop_in_a_case_ends_it() {
    let (s, mut sc) = case("walk-home", "arrives-and-confirms");
    sc.steps = vec![Step {
        at: "15:10".into(),
        act: Act::EmergencyStop {
            by: s.subject.clone(),
        },
    }];
    let (trace, _) = run_scenario(&s, &sc).unwrap();
    assert_eq!(trace.phase, Phase::Cancelled);
}

#[test]
fn a_trace_that_breaks_its_case_or_a_rule_is_reported() {
    let (s, mut sc) = case("walk-home", "arrives-and-confirms");
    let (mut trace, sound) = run_scenario(&s, &sc).unwrap();
    assert!(sound.is_empty(), "{sound:?}");
    let (late, overdue) = case("motorcycle-ride", "late-return");
    let mut alert = run_scenario(&late, &overdue).unwrap().0.alerts.remove(0);
    alert.event = AlertEvent::IncidentCandidate;
    alert.certainty = Certainty::Verified;
    alert.delivery = DeliveryState::Attempted;
    alert.raised_at = "2099-01-01T00:00:00Z".into();
    assert!(alert
        .render()
        .contains("attempted; not known to be received"));
    alert.next_step = "Report the accident.".into();

    sc.expect.phase = Phase::Expired;
    sc.expect.rules = vec!["no.such.rule".into()];
    sc.expect.absent_rules = vec!["completion.accepted".into()];
    sc.expect.located = Some(alert.location.is_none());
    trace.alerts = vec![alert];
    let f = failures(&sc, &trace);
    trace.events.clear();
    let bare = failures(&sc, &trace);
    for (found, what) in [
        (&f, "phase: expected Expired, got Resolved"),
        (&f, "alerts IncidentCandidate: expected 0, got 1"),
        (&f, "rule no.such.rule missing"),
        (&f, "rule completion.accepted present"),
        (&f, "located: expected"),
        (&f, "a verified alert without a verified SOS"),
        (&f, "a candidate alert without a candidate"),
        (&f, "alert text: SIMULATED"),
        (&f, "an alert claims a delivery"),
        (&f, "an alert raised after the session ended"),
        (&bare, "resolved without the subject's completion"),
    ] {
        assert!(
            found.iter().any(|x| x.starts_with(what)),
            "{what}: {found:?}"
        );
    }
}

#[test]
fn a_position_before_the_start_or_too_far_away_is_not_the_last_known_one() {
    let s = signed(draft());
    let home = Point::new(1_000_000, 1_000_000);
    let entry = |seq, seconds, p| {
        let e = fix_entry(&s, "phone", seq, seconds, p, 10);
        SafetyEntry {
            seq,
            at: e.at,
            item: Item::Geo(e.observation),
        }
    };
    let t = told(&s, &[entry(0, -300, home)], 1);
    assert!(!t.contains(&"geo.fix".to_string()), "{t:?}");
    // A whole degree further ten seconds later: nobody walks 111 km that fast.
    let far = Point::new(11_000_000, 1_000_000);
    let t = told(&s, &[entry(0, 60, home), entry(1, 70, far)], 2);
    assert!(t.contains(&"geo.fix".to_string()), "{t:?}");
    assert!(
        t.contains(&"geo.refused: implausible_jump".to_string()),
        "{t:?}"
    );
}

#[test]
fn a_check_in_of_a_case_answers_the_challenge_it_names() {
    let (s, mut sc) = case("walk-home", "arrives-and-confirms");
    sc.steps = vec![Step {
        at: "15:10".into(),
        act: Act::Checkin { n: 0 },
    }];
    let log = materialize(&s, &sc).unwrap();
    let Item::Signal(sent) = &log[0].item else {
        panic!("{:?}", log[0]);
    };
    assert_eq!(sent.kind, SignalKind::Checkin);
    assert_eq!(sent.challenge.as_ref(), Some(&challenge(&s, 0)));
}

#[test]
fn a_session_without_a_length_or_with_an_unknown_authority_is_refused() {
    let mut s = draft();
    s.max_duration_s = 0;
    s.authorizing.push("nobody".into());
    let said = s.validate();
    let at = |code: &str, path: &str| said.iter().any(|p| p.code == code && p.path == path);
    assert!(at("session_too_long", "max_duration_s"), "{said:?}");
    assert!(
        said.iter().any(|p| p.message.contains("nobody")),
        "{said:?}"
    );
}
