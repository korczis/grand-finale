//! `signed-webhook` through the gateway: what reaches the log, and what the evaluator then decides.
mod support;

use gf_connect::descriptor::Runtime;
use gf_connect::gateway::{Gateway, Received};
use gf_connect::journal::{Journal, Memory};
use gf_connect::ConnectorError;
use gf_engine::eval::evaluate;
use gf_model::plan::NodeSpec;
use gf_model::time::{parse_instant, Instant, HOUR};
use gf_model::{Evidence, LogEntry};
use support::*;

fn first(plan: &gf_model::plan::Plan) -> Instant {
    match &plan.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap(),
        _ => unreachable!("schedule() returns the schedule"),
    }
}

/// The challenge open an hour after the first cycle began.
fn open(plan: &gf_model::plan::Plan) -> (Instant, (u32, String, String, String)) {
    let t = first(plan) + HOUR;
    let trace = evaluate(plan, &[], t);
    let r = gf_engine::sim::SimResult {
        scenario: String::new(),
        log: vec![],
        trace,
        ending: String::new(),
        unmaterialized: vec![],
        failures: vec![],
    };
    (t, challenge(&r))
}

fn entry(r: Result<Received, ConnectorError>) -> LogEntry {
    match r.unwrap() {
        Received::Entry(e) => *e,
        Received::Duplicate => panic!("a duplicate"),
    }
}

fn verdict(plan: &gf_model::plan::Plan, log: &[LogEntry], at: Instant, seq: u64) -> String {
    let trace = evaluate(plan, log, at);
    trace
        .events
        .iter()
        .find(|e| e.evidence == Some(seq))
        .map(|e| format!("{} {}", e.kind, e.rule))
        .unwrap_or_default()
}

#[test]
fn a_signed_answer_is_read_and_the_evaluator_accepts_it() {
    let plan = journalist();
    let (t, c) = open(&plan);
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Simulator, Journal::default(), &mut sink);
    let b = inbound(&plan, &["ch.git"]);
    let e = entry(g.receive(
        &b,
        Some("ch.git"),
        &event(
            "evt-1",
            t + HOUR,
            answer(&plan, "ch.git", "key.principal", "key.principal", &c),
        ),
        &[],
    ));
    assert_eq!((e.seq, e.source.as_str()), (0, "connector:signed-webhook"));
    assert!(matches!(e.evidence, Evidence::Response { ref channel, .. } if channel == "ch.git"));
    assert!(
        verdict(&plan, &[e], t + 2 * HOUR, 0).starts_with("accepted"),
        "{}",
        verdict(&plan, &[], t, 0)
    );
    assert_eq!(sink.0.len(), 1, "the event is in the journal");
}

#[test]
fn a_forged_answer_reaches_the_log_and_the_evaluator_refuses_it() {
    let plan = journalist();
    let (t, c) = open(&plan);
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let e = entry(g.receive(
        &inbound(&plan, &["ch.git"]),
        Some("ch.git"),
        &event(
            "evt-1",
            t,
            answer(&plan, "ch.git", "key.principal", "friend.ana", &c),
        ),
        &[],
    ));
    assert!(verdict(&plan, &[e], t + HOUR, 0).starts_with("rejected"));
}

#[test]
fn an_answer_to_another_cycle_or_purpose_never_confirms() {
    let plan = journalist();
    let (t, c) = open(&plan);
    for (n, other) in [
        (c.0 + 1, c.1.clone(), c.2.clone(), c.3.clone()),
        (c.0, c.1.clone(), "escalation".to_string(), c.3.clone()),
    ]
    .iter()
    .enumerate()
    {
        let mut sink = Memory::default();
        let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
        let e = entry(g.receive(
            &inbound(&plan, &["ch.git"]),
            Some("ch.git"),
            &event(
                &format!("evt-{n}"),
                t,
                answer(&plan, "ch.git", "key.principal", "key.principal", other),
            ),
            &[],
        ));
        assert!(!verdict(&plan, &[e], t + HOUR, 0).starts_with("accepted"));
    }
}

#[test]
fn a_late_answer_does_not_confirm_the_cycle() {
    let plan = journalist();
    let (_, c) = open(&plan);
    let late = parse_instant(&c.3).unwrap() + HOUR;
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let e = entry(g.receive(
        &inbound(&plan, &["ch.git"]),
        Some("ch.git"),
        &event(
            "late",
            late,
            answer(&plan, "ch.git", "key.principal", "key.principal", &c),
        ),
        &[],
    ));
    assert!(!verdict(&plan, &[e], late + HOUR, 0).starts_with("accepted"));
}

#[test]
fn a_second_delivery_is_dropped_and_a_reused_id_is_refused() {
    let plan = journalist();
    let (t, c) = open(&plan);
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let b = inbound(&plan, &["ch.git"]);
    let body = answer(&plan, "ch.git", "key.principal", "key.principal", &c);
    let e = entry(g.receive(&b, Some("ch.git"), &event("evt-1", t, body.clone()), &[]));
    assert_eq!(
        g.receive(
            &b,
            Some("ch.git"),
            &event("evt-1", t, body),
            std::slice::from_ref(&e)
        ),
        Ok(Received::Duplicate)
    );
    let other = g
        .receive(&b, Some("ch.git"), &event("evt-1", t, b"{}".to_vec()), &[e])
        .unwrap_err();
    assert!(
        other
            .to_string()
            .contains("delivered before with other content"),
        "{other}"
    );
}

#[test]
fn a_body_that_is_not_an_answer_is_recorded_as_malformed() {
    let plan = journalist();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let e = entry(g.receive(
        &inbound(&plan, &["ch.git"]),
        Some("ch.git"),
        &event(
            "evt-1",
            first(&plan),
            br#"{"cycle": 0, "sent_at": "now"}"#.to_vec(),
        ),
        &[],
    ));
    assert!(
        matches!(e.evidence, Evidence::Malformed { ref reason } if reason.starts_with("signed webhook:"))
    );
}

#[test]
fn the_gateway_refuses_what_is_not_an_answer_before_reading_it() {
    let plan = journalist();
    let t = first(&plan);
    let b = inbound(&plan, &["ch.git"]);
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let mut text = event("evt-1", t, b"{}".to_vec());
    text.headers
        .insert("content-type".into(), "text/plain".into());
    let mut bare = event("evt-2", t, b"{}".to_vec());
    bare.headers.clear();
    let earlier = LogEntry {
        seq: 0,
        at: gf_model::time::format_instant(t + HOUR),
        source: "simulator".into(),
        evidence: Evidence::Activity { source: "x".into() },
    };
    let broken = LogEntry {
        at: "yesterday".into(),
        ..earlier.clone()
    };
    let cases: Vec<(Result<Received, ConnectorError>, &str)> = vec![
        (
            g.receive(&b, Some("ch.git"), &text, &[]),
            "application/json",
        ),
        (
            g.receive(&b, Some("ch.git"), &bare, &[]),
            "application/json",
        ),
        (
            g.receive(
                &b,
                Some("ch.git"),
                &event("big", t, vec![b' '; 8 * 1024 + 1]),
                &[],
            ),
            "larger than 8192",
        ),
        (
            g.receive(&b, Some("ch.git"), &event("", t, b"{}".to_vec()), &[]),
            "no id",
        ),
        (
            g.receive(
                &b,
                Some("ch.git"),
                &event("evt-3", t, b"{}".to_vec()),
                &[earlier],
            ),
            "before the last entry",
        ),
        (
            g.receive(
                &b,
                Some("ch.git"),
                &event("evt-4", t, b"{}".to_vec()),
                &[broken],
            ),
            "yesterday",
        ),
        (
            g.receive(
                &b,
                Some("ch.email"),
                &event("evt-5", t, b"{}".to_vec()),
                &[],
            ),
            "not bound to channel ch.email",
        ),
    ];
    for (got, says) in cases {
        let e = got.unwrap_err();
        assert!(e.to_string().contains(says), "{e} should say {says}");
    }
    assert!(sink.0.is_empty(), "nothing refused is journaled");
}

#[test]
fn one_connector_flooded_leaves_the_others_their_share() {
    let plan = notifying();
    let t = first(&plan);
    let b = inbound(&plan, &["ch.git"]);
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    for n in 0..60 {
        g.receive(
            &b,
            Some("ch.git"),
            &event(&format!("evt-{n}"), t + n / 2, b"{}".to_vec()),
            &[],
        )
        .unwrap();
    }
    assert_eq!(
        g.receive(
            &b,
            Some("ch.git"),
            &event("evt-60", t + 30, b"{}".to_vec()),
            &[]
        ),
        Err(ConnectorError::RateLimited {
            retry_after: Some(30)
        })
    );
    // A minute after the first, the window has room again.
    assert!(g
        .receive(
            &b,
            Some("ch.git"),
            &event("evt-61", t + 60, b"{}".to_vec()),
            &[]
        )
        .is_ok());
    // The flood of signed-webhook did not touch team-notification's share.
    let run = scenario(&plan, "silent-release");
    let mut emulator = gf_connect::emulator::Emulator::default();
    let intent = run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap();
    let out = g
        .execute(
            &outbound(&plan),
            &run.log,
            now(&run),
            &intent.effect_id,
            "w1",
            60,
            &mut emulator,
        )
        .unwrap();
    assert!(out.parts.iter().all(|p| p.refused.is_none()), "{out:?}");
}

#[test]
fn a_connector_reads_through_its_alias_and_never_sends() {
    let plan = notifying();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let mut b = inbound(&plan, &["ch.git"]);
    b.connector = "podepsany-webhook".into();
    assert!(g
        .receive(
            &b,
            Some("ch.git"),
            &event("evt-1", first(&plan), b"{}".to_vec()),
            &[]
        )
        .is_ok());
    let run = scenario(&plan, "silent-release");
    let id = &run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap()
        .effect_id;
    let e = g
        .execute(
            &b,
            &run.log,
            now(&run),
            id,
            "w1",
            60,
            &mut gf_connect::emulator::Emulator::default(),
        )
        .unwrap_err();
    assert_eq!(
        e,
        ConnectorError::denied("signed-webhook reads; it sends nothing")
    );
}
