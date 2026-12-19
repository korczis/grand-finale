//! The connectors that carry signatures, observations and attestations through the gateway: a
//! signed commit, events and heartbeats (activity), channel health over a window, coordinators'
//! acknowledgments, and friends', emergency contacts' and witnesses' attestations.
mod support;

use gf_connect::adapters::formats::hmac_hex;
use gf_connect::descriptor::Runtime;
use gf_connect::gateway::{Gateway, Received};
use gf_connect::journal::{Journal, Memory};
use gf_connect::{Binding, ConnectorError as E, RawEvent};
use gf_engine::eval::{evaluate, Request};
use gf_engine::sim::{parse_scenario, run_until};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::evidence::{attestation_statement, HealthStatus};
use gf_model::plan::{NodeSpec, Plan};
use gf_model::time::{format_instant, parse_instant, Instant, DAY, HOUR};
use gf_model::{Evidence, LogEntry};
use serde_json::json;
use support::*;

fn first(plan: &Plan) -> Instant {
    match &plan.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap(),
        _ => unreachable!("schedule() returns the schedule"),
    }
}

fn receive(
    plan: &Plan,
    b: &Binding,
    channel: Option<&str>,
    e: &RawEvent,
    log: &[LogEntry],
) -> Result<Evidence, E> {
    let mut sink = Memory::default();
    let vault = vault(&[("secret:key", "provider-key")]);
    let mut g =
        Gateway::new(plan, Runtime::Host, Journal::default(), &mut sink).with_secrets(&vault);
    match g.receive(b, channel, e, log)? {
        Received::Entry(entry) => Ok(entry.evidence),
        Received::Duplicate => unreachable!("every test event is new"),
    }
}

fn signed(id: &str, at: Instant, header: &str, prefix: &str, body: serde_json::Value) -> RawEvent {
    let body = serde_json::to_vec(&body).unwrap();
    let sig = format!("{prefix}{}", hmac_hex(b"provider-key", &[&body]));
    with(event(id, at, body), &[(header, &sig)])
}

fn hook(id: &str, at: Instant, body: serde_json::Value) -> RawEvent {
    signed(id, at, "x-signature", "sha256=", body)
}

fn malformed(e: Evidence, starts: &str) {
    assert!(
        matches!(&e, Evidence::Malformed { reason } if reason.starts_with(starts)),
        "{e:?} should start {starts}"
    );
}

#[test]
fn a_commit_answers_only_by_its_signed_trailer() {
    let plan = journalist();
    let t = first(&plan) + HOUR;
    let trace = evaluate(&plan, &[], t);
    let r = gf_engine::sim::SimResult {
        scenario: String::new(),
        log: vec![],
        trace,
        ending: String::new(),
        unmaterialized: vec![],
        failures: vec![],
    };
    let c = challenge(&r);
    let b = bind(
        &plan,
        "signed-git-commit",
        &["ch.git"],
        &[("signing_secret", "secret:key")],
    );
    let reply = String::from_utf8(answer(
        &plan,
        "ch.git",
        "key.principal",
        "key.principal",
        &c,
    ))
    .unwrap();
    let push = |id: &str, message: String| {
        signed(
            id,
            t,
            "x-hub-signature-256",
            "sha256=",
            json!({"commit": {"id": id, "message": message}}),
        )
    };
    let ok = receive(
        &plan,
        &b,
        Some("ch.git"),
        &push(
            "a1",
            format!("check-in\n\nGrand-Finale-Response: {reply}\n"),
        ),
        &[],
    )
    .unwrap();
    let log = vec![LogEntry {
        seq: 0,
        at: format_instant(t),
        source: "test".into(),
        evidence: ok,
    }];
    let accepted = evaluate(&plan, &log, t + HOUR)
        .events
        .iter()
        .any(|e| e.evidence == Some(0) && e.kind == "accepted");
    assert!(accepted, "the signed trailer confirms");
    let routine = receive(
        &plan,
        &b,
        Some("ch.git"),
        &push("a2", "fix: typo".into()),
        &[],
    )
    .unwrap();
    assert_eq!(
        routine,
        Evidence::Activity {
            source: "a commit without a response".into()
        }
    );
    malformed(
        receive(
            &plan,
            &b,
            Some("ch.git"),
            &push("a3", "x\nGrand-Finale-Response: {}".into()),
            &[],
        )
        .unwrap(),
        "response trailer: missing field",
    );
    malformed(
        receive(
            &plan,
            &b,
            Some("ch.git"),
            &signed(
                "a4",
                t,
                "x-hub-signature-256",
                "sha256=",
                json!({"ref": "main"}),
            ),
            &[],
        )
        .unwrap(),
        "forge push: missing field `commit`",
    );
    let forged = receive(
        &plan,
        &b,
        Some("ch.git"),
        &signed("a5", t, "x-hub-signature-256", "", json!({})),
        &[],
    );
    assert_eq!(
        forged.unwrap_err(),
        E::denied("x-hub-signature-256 is not sha256=<hex>")
    );
}

#[test]
fn an_event_or_a_heartbeat_is_activity_from_a_known_source_only() {
    let plan = journalist();
    let t = first(&plan);
    let events = bind(
        &plan,
        "event-webhook",
        &[],
        &[("signing_secret", "secret:key")],
    );
    let ok = receive(
        &plan,
        &events,
        None,
        &hook("e1", t, json!({"type": "deploy", "at": "2000-01-01"})),
        &[],
    )
    .unwrap();
    assert_eq!(
        ok,
        Evidence::Activity {
            source: "event deploy".into()
        }
    );
    malformed(
        receive(
            &plan,
            &events,
            None,
            &hook("e2", t, json!({"type": ""})),
            &[],
        )
        .unwrap(),
        "event: its type is empty",
    );
    malformed(
        receive(
            &plan,
            &events,
            None,
            &hook("e3", t, json!({"type": "x".repeat(65)})),
            &[],
        )
        .unwrap(),
        "event: its type is empty or longer",
    );
    malformed(
        receive(&plan, &events, None, &hook("e4", t, json!([1])), &[]).unwrap(),
        "event: invalid type",
    );
    let beats = bind(
        &plan,
        "pravidelny-heartbeat",
        &[],
        &[("signing_secret", "secret:key"), ("source", "nas")],
    );
    let ok = receive(
        &plan,
        &beats,
        None,
        &hook("h1", t, json!({"source": "nas"})),
        &[],
    )
    .unwrap();
    assert_eq!(
        ok,
        Evidence::Activity {
            source: "heartbeat nas".into()
        }
    );
    let other = receive(
        &plan,
        &beats,
        None,
        &hook("h2", t, json!({"source": "laptop"})),
        &[],
    );
    assert_eq!(
        other.unwrap_err(),
        E::denied("laptop is not the registered source")
    );
    malformed(
        receive(&plan, &beats, None, &hook("h3", t, json!({})), &[]).unwrap(),
        "heartbeat: missing field `source`",
    );
    // Inside an open window, a heartbeat still is no answer.
    let log = vec![LogEntry {
        seq: 0,
        at: format_instant(t + HOUR),
        source: "test".into(),
        evidence: ok,
    }];
    let trace = evaluate(&plan, &log, t + 2 * HOUR);
    assert!(!trace
        .events
        .iter()
        .any(|e| e.evidence == Some(0) && e.kind == "accepted"));
}

#[test]
fn test_messages_say_how_healthy_a_channel_was_over_time_that_has_passed() {
    let plan = journalist();
    let t = first(&plan) + 7 * DAY;
    let b = bind(
        &plan,
        "provider-health-observer",
        &["ch.sms"],
        &[("signing_secret", "secret:key")],
    );
    let (from, to) = (format_instant(t - 7 * DAY), format_instant(t));
    let probe = |id: &str, sent: u32, delivered: u32, gaps: bool| {
        receive(&plan, &b, Some("ch.sms"), &hook(id, t, json!({"kind": "test_messages", "from": from, "to": to, "sent": sent, "delivered": delivered, "gaps": gaps})), &[]).unwrap()
    };
    let health = |status, complete| Evidence::ChannelHealth {
        channel: "ch.sms".into(),
        from: from.clone(),
        to: to.clone(),
        status,
        complete,
    };
    assert_eq!(
        probe("p1", 7, 7, false),
        health(HealthStatus::Healthy, true)
    );
    assert_eq!(
        probe("p2", 7, 5, false),
        health(HealthStatus::Degraded, true)
    );
    assert_eq!(probe("p3", 7, 0, false), health(HealthStatus::Down, true));
    assert_eq!(probe("p4", 0, 0, false), health(HealthStatus::Down, false));
    assert_eq!(
        probe("p5", 7, 7, true),
        health(HealthStatus::Healthy, false)
    );
    malformed(
        probe("p6", 3, 4, false),
        "health probe: 4 delivered of 3 sent",
    );
    let span = |id: &str, from: &str, to: &str| {
        receive(&plan, &b, Some("ch.sms"), &hook(id, t, json!({"kind": "test_messages", "from": from, "to": to, "sent": 1, "delivered": 1, "gaps": false})), &[]).unwrap()
    };
    malformed(span("p7", &to, &to), "test messages: the span");
    malformed(
        span("p8", &from, &format_instant(t + 1)),
        "test messages: it reports on",
    );
    malformed(span("p9", "monday", &to), "test messages: ");
    malformed(span("p10", &from, "sunday"), "test messages: ");
    let page = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &hook(
            "p11",
            t,
            json!({"kind": "status_page", "state": "operational"}),
        ),
        &[],
    )
    .unwrap();
    assert_eq!(
        page,
        Evidence::Activity {
            source: "the provider's status page says operational (a hint)".into()
        }
    );
    malformed(
        receive(
            &plan,
            &b,
            Some("ch.sms"),
            &hook("p12", t, json!({"kind": "rumour"})),
            &[],
        )
        .unwrap(),
        "health probe: unknown variant",
    );
}

#[test]
fn a_monitor_report_is_complete_only_without_missed_checks() {
    let plan = journalist();
    let t = first(&plan) + 7 * DAY;
    let b = bind(
        &plan,
        "check-in-window-observer",
        &["ch.email"],
        &[("signing_secret", "secret:key")],
    );
    let (from, to) = (format_instant(t - 7 * DAY), format_instant(t));
    let report = |id: &str, up: u32, down: u32, missed: u32| {
        receive(
            &plan,
            &b,
            Some("ch.email"),
            &hook(
                id,
                t,
                json!({"from": from, "to": to, "up": up, "down": down, "missed": missed}),
            ),
            &[],
        )
        .unwrap()
    };
    let health = |status, complete| Evidence::ChannelHealth {
        channel: "ch.email".into(),
        from: from.clone(),
        to: to.clone(),
        status,
        complete,
    };
    assert_eq!(report("w1", 168, 0, 0), health(HealthStatus::Healthy, true));
    assert_eq!(
        report("w2", 160, 8, 0),
        health(HealthStatus::Degraded, true)
    );
    assert_eq!(report("w3", 0, 168, 0), health(HealthStatus::Down, true));
    assert_eq!(
        report("w4", 160, 0, 8),
        health(HealthStatus::Healthy, false)
    );
    malformed(
        receive(
            &plan,
            &b,
            Some("ch.email"),
            &hook("w5", t, json!({"from": from})),
            &[],
        )
        .unwrap(),
        "monitor report: missing field",
    );
}

#[test]
fn a_coordinator_acknowledgment_is_carried_for_the_evaluator_to_judge() {
    let plan = journalist();
    let t = first(&plan);
    let b = bind(&plan, "shoda-nezavislych-uzlu", &[], &[]);
    let ack = json!({"coordinator": "coord.a", "cycle": 0, "action": "release", "round": 1, "evidence_position": 4,
                     "deadline": "2027-01-20T00:00:00Z", "vote": "proceed", "signature": "00"});
    let ev = receive(
        &plan,
        &b,
        None,
        &event("k1", t, serde_json::to_vec(&ack).unwrap()),
        &[],
    )
    .unwrap();
    assert!(
        matches!(ev, Evidence::Ack { ref coordinator, round: 1, .. } if coordinator == "coord.a")
    );
    malformed(
        receive(
            &plan,
            &b,
            None,
            &event("k2", t, b"{\"vote\": \"maybe\"}".to_vec()),
            &[],
        )
        .unwrap(),
        "acknowledgment: unknown variant",
    );
}

/// The friend-confirms-contact scenario up to the moment its friend would answer, and the
/// escalation then open: (log, instant, cycle, nonce, expires_at).
fn escalation() -> (Plan, Vec<LogEntry>, Instant, u32, String, String) {
    let plan = journalist();
    let s = parse_scenario(&fixture(
        "fixtures/scenarios/friend-confirms-contact.scenario.json",
    ))
    .unwrap();
    let at = first(&plan) + 8 * DAY - HOUR;
    let run = run_until(&plan, &s, at);
    let (cycle, nonce, expires_at) = run
        .trace
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Escalation {
                cycle,
                nonce,
                expires_at,
                ..
            } => Some((*cycle, nonce.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap();
    // The log holds the scenario's own attestation too; keep only what came before `at`.
    let log = run
        .log
        .into_iter()
        .take_while(|e| parse_instant(&e.at).unwrap() <= at)
        .collect();
    (plan, log, at, cycle, nonce, expires_at)
}

fn attest(
    plan: &Plan,
    signer: &str,
    friend: &str,
    cycle: u32,
    nonce: &str,
    expires_at: &str,
) -> Vec<u8> {
    let basis = sha256_tagged(b"we spoke on the phone");
    let st = attestation_statement(
        &digest(plan),
        cycle,
        nonce,
        friend,
        gf_model::evidence::Observation::Contact,
        &basis,
        expires_at,
    );
    let signature = sign_statement(&test_signing_key(signer), &st);
    serde_json::to_vec(&json!({"friend": friend, "cycle": cycle, "nonce": nonce, "observation": "contact",
                               "basis_digest": basis, "expires_at": expires_at, "signature": signature}))
    .unwrap()
}

fn sha256_tagged(bytes: &[u8]) -> String {
    gf_model::canonical::sha256_tagged(bytes)
}

#[test]
fn a_friends_attestation_is_judged_by_the_evaluator_and_limited_to_the_listed_people() {
    let (plan, log, at, cycle, nonce, expires_at) = escalation();
    let b = bind(&plan, "trusted-friend-attestation", &[], &[]);
    let ev = receive(
        &plan,
        &b,
        None,
        &event(
            "f1",
            at,
            attest(
                &plan,
                "friend.ana",
                "friend.ana",
                cycle,
                &nonce,
                &expires_at,
            ),
        ),
        &log,
    )
    .unwrap();
    let mut all = log.clone();
    let seq = all.len() as u64;
    all.push(LogEntry {
        seq,
        at: format_instant(at),
        source: "connector".into(),
        evidence: ev,
    });
    let judged = evaluate(&plan, &all, at + HOUR);
    let judged_one = judged
        .events
        .iter()
        .find(|e| e.evidence == Some(seq))
        .unwrap();
    assert_eq!(judged_one.kind, "accepted", "{}", judged_one.rule);
    // Signed by someone else under the friend's name: the evaluator refuses it.
    let forged = receive(
        &plan,
        &b,
        None,
        &event(
            "f2",
            at,
            attest(
                &plan,
                "key.attacker",
                "friend.ana",
                cycle,
                &nonce,
                &expires_at,
            ),
        ),
        &log,
    )
    .unwrap();
    let mut all = log.clone();
    all.push(LogEntry {
        seq,
        at: format_instant(at),
        source: "connector".into(),
        evidence: forged,
    });
    let judged = evaluate(&plan, &all, at + HOUR);
    assert_eq!(
        judged
            .events
            .iter()
            .find(|e| e.evidence == Some(seq))
            .unwrap()
            .kind,
        "rejected"
    );
    // An emergency contact's connector carries only the listed contacts.
    let contact = bind(
        &plan,
        "nouzovy-kontakt",
        &[],
        &[("attesters", "friend.ben, friend.cyril")],
    );
    let e = receive(
        &plan,
        &contact,
        None,
        &event(
            "f3",
            at,
            attest(
                &plan,
                "friend.ana",
                "friend.ana",
                cycle,
                &nonce,
                &expires_at,
            ),
        ),
        &log,
    );
    assert_eq!(
        e.unwrap_err(),
        E::denied("friend.ana is not one this binding takes attestations from")
    );
    let ok = receive(
        &plan,
        &contact,
        None,
        &event(
            "f4",
            at,
            attest(
                &plan,
                "friend.ben",
                "friend.ben",
                cycle,
                &nonce,
                &expires_at,
            ),
        ),
        &log,
    )
    .unwrap();
    assert!(matches!(ok, Evidence::Attestation { ref friend, .. } if friend == "friend.ben"));
    // A witness's connector needs its list.
    let witness = bind(&plan, "independent-witness", &[], &[]);
    let e = receive(
        &plan,
        &witness,
        None,
        &event("f5", at, b"{}".to_vec()),
        &log,
    )
    .unwrap_err();
    assert_eq!(e, E::validation("settings.attesters is required"));
    let witness = bind(
        &plan,
        "independent-witness",
        &[],
        &[("attesters", "friend.cyril")],
    );
    malformed(
        receive(
            &plan,
            &witness,
            None,
            &event("f6", at, b"{}".to_vec()),
            &log,
        )
        .unwrap(),
        "an independent witness's attestation: missing field",
    );
}
