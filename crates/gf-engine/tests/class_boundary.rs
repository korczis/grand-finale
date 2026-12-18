//! The class boundary (I0134, ADR 0015 decision 4): no route leads from a safety trigger to a
//! sensitive release (class C) or a public disclosure (class D), whatever Rhai proposes. A missed
//! heartbeat, an SOS and a guardian grant each fail to release a bundle or publish, refused by the
//! validator and again by the runtime when validation is bypassed.

use gf_engine::eval::{evaluate_with, Trace};
use gf_engine::sim::{parse_scenario, run};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::safety::grant::GrantScope;
use gf_model::safety::session::approval_statement;
use gf_model::time::{parse_instant, parse_span, DAY};
use gf_model::validate::{authorize, parse_and_validate, plan_digest, validate, AuthState, Report};
use gf_model::*;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn journalist() -> Plan {
    let text = std::fs::read_to_string(root().join("fixtures/plans/journalist.plan.json")).unwrap();
    let (p, r) = parse_and_validate(&text);
    assert!(r.ok, "{:?}", r.errors);
    p.unwrap()
}

/// The journalist plan with its release turned into a public disclosure (class D).
fn publishing() -> Plan {
    let mut p = journalist();
    for n in &mut p.nodes {
        if let NodeSpec::Action { effect, .. } = &mut n.spec {
            *effect = Effect::SimulatedPublish {
                document: "doc.dossier".into(),
            };
        }
    }
    p
}

/// Both guarded targets: the release (C) and the publication (D).
fn targets() -> [(Plan, &'static str); 2] {
    [
        (journalist(), "simulated_release"),
        (publishing(), "simulated_publish"),
    ]
}

fn edge(p: &mut Plan, from: &str, on: &str, to: &str) {
    p.edges.retain(|e| !(e.from == from && e.on == on));
    p.edges.push(Edge {
        from: from.into(),
        to: to.into(),
        on: on.into(),
    });
}

fn codes(p: &Plan) -> Vec<String> {
    validate(p).errors.into_iter().map(|e| e.code).collect()
}

/// The validator's report forced to pass: the runtime must hold the line alone.
fn bypassed(p: &Plan) -> Report {
    let mut r = validate(p);
    r.ok = true;
    r.errors.clear();
    r.authorization = AuthState::Valid;
    r
}

fn open() -> i64 {
    parse_instant("2027-01-04T09:00:00Z").unwrap()
}

fn entry(seq: u64, at: i64, evidence: Evidence) -> LogEntry {
    LogEntry {
        seq,
        at: gf_model::time::format_instant(at),
        source: "simulator".into(),
        evidence,
    }
}

fn sos(p: &Plan, seq: u64, at: i64) -> LogEntry {
    let st = sos_statement(&plan_digest(p), 0);
    entry(
        seq,
        at,
        Evidence::Sos {
            cycle: 0,
            signature: sign_statement(&test_signing_key("key.principal"), &st),
        },
    )
}

/// Every channel verified healthy and complete for the whole first window, when it has ended.
fn healthy_week() -> Vec<LogEntry> {
    ["ch.email", "ch.sms", "ch.git"]
        .iter()
        .enumerate()
        .map(|(i, c)| {
            entry(
                i as u64,
                open() + 7 * DAY,
                Evidence::ChannelHealth {
                    channel: c.to_string(),
                    from: "2027-01-04T09:00:00Z".into(),
                    to: "2027-01-11T09:00:00Z".into(),
                    status: HealthStatus::Healthy,
                    complete: true,
                },
            )
        })
        .collect()
}

fn rules(t: &Trace) -> Vec<&str> {
    t.events.iter().map(|e| e.rule.as_str()).collect()
}

fn never(t: &Trace) {
    for i in &t.intents {
        assert!(
            i.kind != "simulated_release" && i.kind != "simulated_publish",
            "{:?}",
            t.intents
        );
    }
}

#[test]
fn an_sos_never_releases_or_publishes() {
    for (mut p, _) in targets() {
        edge(&mut p, "window", "sos", "release");
        assert!(
            codes(&p).contains(&"class_boundary".to_string()),
            "{:?}",
            codes(&p)
        );
        // the same route behind a quorum is still refused: the SOS stays on the path
        let mut q = p.clone();
        edge(&mut q, "window", "sos", "friends");
        assert!(
            codes(&q).contains(&"class_boundary".to_string()),
            "{:?}",
            codes(&q)
        );
        let t = evaluate_with(
            &p,
            &bypassed(&p),
            &[sos(&p, 0, open() + 7200)],
            open() + 2 * DAY,
        );
        assert!(rules(&t).contains(&"window.sos"), "{:?}", rules(&t));
        assert!(
            rules(&t).contains(&"invariant.class_boundary"),
            "{:?}",
            rules(&t)
        );
        never(&t);
        assert_eq!(t.status.state, "paused");
    }
}

#[test]
fn whatever_rhai_proposes_after_an_sos_no_release_or_publication_follows() {
    for (mut p, _) in targets() {
        edge(&mut p, "window", "sos", "policy");
        for route in ["escalate", "recheck", "review", "unknown"] {
            edge(&mut p, "policy", route, "release");
        }
        assert!(
            codes(&p).contains(&"class_boundary".to_string()),
            "{:?}",
            codes(&p)
        );
        let t = evaluate_with(
            &p,
            &bypassed(&p),
            &[sos(&p, 0, open() + 7200)],
            open() + 2 * DAY,
        );
        assert!(
            rules(&t).contains(&"invariant.class_boundary"),
            "{:?}",
            rules(&t)
        );
        never(&t);
    }
}

#[test]
fn a_missed_heartbeat_never_releases_or_publishes() {
    for (mut p, _) in targets() {
        // a missed check-in straight to the effect, without the friends' quorum
        edge(&mut p, "window", "elapsed", "release");
        assert!(
            codes(&p).contains(&"unsafe_path".to_string()),
            "{:?}",
            codes(&p)
        );
        let t = evaluate_with(&p, &bypassed(&p), &healthy_week(), open() + 8 * DAY);
        assert!(
            rules(&t).contains(&"window.elapsed_healthy"),
            "{:?}",
            rules(&t)
        );
        assert!(rules(&t).contains(&"invariant.r1"), "{:?}", rules(&t));
        never(&t);
    }
}

fn silent_release() -> gf_engine::sim::Scenario {
    let text =
        std::fs::read_to_string(root().join("fixtures/scenarios/silent-release.scenario.json"))
            .unwrap();
    parse_scenario(&text).unwrap()
}

#[test]
fn a_guardian_grant_never_releases_or_publishes() {
    for (p, kind) in targets() {
        let digest = plan_digest(&p);
        let statement = plan_statement(&p.id, p.revision, &digest);
        let guardian = sign_statement(&test_signing_key("guardian.aunt"), &statement);
        // a session approval (gf.safety-session/v1) by the principal, replayed onto the plan
        let session_approval = sign_statement(
            &test_signing_key("key.principal"),
            &approval_statement("walk-home", &digest, "key.principal"),
        );
        let forged = [
            ("key.principal", guardian.clone()),
            ("guardian.aunt", guardian),
            ("key.principal", session_approval),
        ];
        for (verifier, signature) in forged {
            let mut q = p.clone();
            q.authorization = Some(Authorization {
                verifier: verifier.into(),
                digest: digest.clone(),
                signature,
            });
            assert!(
                matches!(validate(&q).authorization, AuthState::Invalid { .. }),
                "{verifier}"
            );
            let r = run(&q, &silent_release());
            never(&r.trace);
        }
        // the same scenario under the principal's own signature does act, so the test can fail
        let signed = authorize(p, &test_signing_key("key.principal"));
        let r = run(&signed, &silent_release());
        assert_eq!(
            r.trace.intents.iter().filter(|i| i.kind == kind).count(),
            1,
            "{kind}"
        );
    }
    // a grant's scope has no field that could name a document or an effect
    for extra in [
        r#""documents":["doc.dossier"]"#,
        r#""effects":["simulated_publish"]"#,
    ] {
        let json = format!(
            r#"{{"recipients":["parent"],"max_precision":"exact","max_duration_s":60,{extra}}}"#
        );
        assert!(
            serde_json::from_str::<GrantScope>(&json).is_err(),
            "{extra}"
        );
    }
}

#[test]
fn a_public_disclosure_is_class_d_and_guarded_like_a_release() {
    let p = authorize(publishing(), &test_signing_key("key.principal"));
    let report = validate(&p);
    assert!(report.ok, "{:?}", report.errors);
    assert!(report
        .inferred
        .capabilities
        .contains(&"effect.simulated_publish".to_string()));
    let effect = Effect::SimulatedPublish {
        document: "doc.dossier".into(),
    };
    assert_eq!(effect.class(), EffectClass::PublicDisclosure);
    assert!(effect.class().guarded());
    let r = run(&p, &silent_release());
    let i = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_publish")
        .unwrap();
    assert_eq!(
        (i.recipients.len(), i.document.as_deref()),
        (0, Some("doc.dossier"))
    );
    assert_eq!(r.trace.status.state, "effected");
    // an unknown document is refused
    let mut q = publishing();
    for n in &mut q.nodes {
        if let NodeSpec::Action { effect, .. } = &mut n.spec {
            *effect = Effect::SimulatedPublish {
                document: "doc.missing".into(),
            };
        }
    }
    assert!(codes(&q).contains(&"unknown_document".to_string()));
    assert_eq!(parse_span("1d").unwrap(), DAY);
}
