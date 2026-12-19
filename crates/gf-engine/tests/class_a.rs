//! Class A safety notices (I0133): a verified SOS raises an authorized private notice without a
//! friend quorum, a missed check-in raises only an unable-to-establish-contact notice, and nothing
//! else happens in either case. The static rule S1a and its runtime twin hold the shape of both
//! paths.

use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::crypto::{test_signing_key, verify_statement};
use gf_model::validate::{authorize, parse_and_validate, validate, AuthState};
use gf_model::*;
use serde_json::{json, Value};
use std::path::PathBuf;

fn journalist() -> Plan {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans/journalist.plan.json");
    let (p, r) = parse_and_validate(&std::fs::read_to_string(path).unwrap());
    assert!(r.ok, "{:?}", r.errors);
    p.unwrap()
}

fn node(p: &Plan, id: &str) -> Node {
    p.node(id).unwrap().clone()
}

/// A notice node with the release's coordination and no hold.
fn notice(p: &Plan, id: &str, reason: NoticeReason) -> Node {
    let NodeSpec::Action { coordination, .. } = node(p, "release").spec else {
        unreachable!()
    };
    Node {
        id: id.into(),
        label: "Safety notice".into(),
        spec: NodeSpec::Action {
            effect: Effect::SafetyNotice {
                recipients: vec!["rcpt.editor".into()],
                reason,
            },
            coordination,
            hold: "0m".into(),
            stand_down: None,
            publication: None,
            fallback: None,
        },
        ui: None,
    }
}

fn edge(from: &str, on: &str, to: &str) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        on: on.into(),
    }
}

fn signed(p: Plan) -> Plan {
    let p = authorize(p, &test_signing_key("key.principal"));
    let r = validate(&p);
    assert!(r.ok, "{:?}", r.errors);
    assert_eq!(r.authorization, AuthState::Valid);
    p
}

/// The journalist plan with a window→sos edge to an SOS notice.
fn with_sos() -> Plan {
    let mut p = journalist();
    p.nodes.push(notice(&p, "notice", NoticeReason::Sos));
    p.edges.push(edge("window", "sos", "notice"));
    signed(p)
}

/// The journalist plan whose missed check-in goes straight to a lost-contact notice.
fn with_contact_lost() -> Plan {
    let mut p = journalist();
    p.nodes
        .push(notice(&p, "notice", NoticeReason::ContactLost));
    let e = p
        .edges
        .iter_mut()
        .find(|e| e.from == "window" && e.on == "elapsed")
        .unwrap();
    e.to = "notice".into();
    signed(p)
}

fn healthy_week() -> Vec<Value> {
    ["ch.email", "ch.sms", "ch.git"]
        .iter()
        .map(|c| {
            json!({"cycle": 0, "after": "0h", "do": "health", "channel": c, "span": "7d",
                   "status": "healthy", "complete": true})
        })
        .collect()
}

fn scenario(plan: &Plan, until: &str, events: Vec<Value>, expect: Value) -> SimResult {
    let s = json!({
        "schema": "grand-finale.scenario/v1", "id": "class-a", "title": "Class A",
        "summary": "A synthetic class A case.", "plan": "journalist", "until": until,
        "events": events, "expect": expect,
    });
    let r = run(plan, &parse_scenario(&s.to_string()).unwrap());
    assert_eq!(r.failures, Vec::<String>::new(), "{:#?}", r.trace.events);
    r
}

/// Exactly a challenge and one notice: no escalation to friends, no release, no notify.
fn only_a_notice() -> Value {
    json!({"simulated_challenge": 1, "simulated_safety_notice": 1,
           "simulated_escalation_notice": 0, "simulated_release": 0, "simulated_notify": 0})
}

#[test]
fn a_verified_sos_raises_a_notice_without_a_friend_quorum() {
    let r = scenario(
        &with_sos(),
        "3d",
        vec![json!({"cycle": 0, "after": "2h", "do": "sos"})],
        json!({"state": "effected", "cycles": ["effected"], "intents": only_a_notice(),
               "rules": ["sos.verified", "window.sos", "effect.simulated_safety_notice"],
               "absent_rules": ["quorum.met", "invariant.r1a", "invariant.class_boundary"]}),
    );
    let n = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_safety_notice")
        .unwrap();
    assert_eq!(n.recipients, vec!["rcpt.editor".to_string()]);
    assert_eq!(n.reason, NoticeReason::Sos.message());
    for word in ["SIMULATED", "candidate", "unknown"] {
        assert!(n.reason.contains(word), "{}", n.reason);
    }
    assert!(!n.reason.contains("accident"));
}

/// The statement a key outside the engine is given to sign for an SOS is the one the engine
/// verified here (I0097).
#[test]
fn an_sos_is_signed_over_the_statement_the_engine_verifies() {
    let p = with_sos();
    let digest = validate(&p).digest.unwrap();
    let sent = json!({"cycle": 0, "after": "2h", "do": "sos"});
    let expect = json!({"state": "effected", "rules": ["sos.verified"]});
    let r = scenario(&p, "3d", vec![sent], expect);
    let sos = r.log.iter().find(|e| e.evidence.kind() == "sos").unwrap();
    let Evidence::Sos { signature, .. } = &sos.evidence else {
        unreachable!()
    };
    let (signer, statement) = sos.evidence.statement(&p, &digest).unwrap();
    assert_eq!(signer, p.principal.verifier);
    let key = &p.verifier(&signer).unwrap().public_key;
    assert!(verify_statement(key, &statement, signature).is_ok());
}

/// I0196: an SOS sent before its cycle opens must not make the engine drop the same one in time.
#[test]
fn an_early_sos_does_not_swallow_the_same_one_in_time() {
    let p = with_sos();
    let mut events = healthy_week();
    events.push(json!({"cycle": 0, "after": "2d", "do": "sos"}));
    let expect = json!({"state": "effected", "intents": only_a_notice()});
    let r = scenario(&p, "5d", events, expect);
    let mut log = r.log.clone();
    let mut early = log
        .iter()
        .find(|e| matches!(e.evidence, Evidence::Sos { .. }))
        .unwrap()
        .clone();
    // Received long before the plan's first cycle.
    early.at = "2000-01-01T00:00:00Z".into();
    log.insert(0, early);
    for (i, e) in log.iter_mut().enumerate() {
        e.seq = i as u64;
    }
    let now = gf_model::time::parse_instant(&r.trace.now).unwrap();
    let t = gf_engine::eval::evaluate(&p, &log, now);
    let heard = |t: &gf_engine::eval::Trace| t.events.iter().any(|e| e.rule == "sos.verified");
    assert!(heard(&r.trace) && heard(&t));
    assert!(t.events.iter().all(|e| e.rule != "evidence.duplicate"));
}

/// A refused SOS delivered again is one refusal: a policy that reads how many entries a window
/// refused must not be steered by the same message arriving twice.
#[test]
fn a_refused_sos_counts_once_however_often_it_arrives() {
    let p = with_sos();
    let mut events = healthy_week();
    events.push(json!({"cycle": 0, "after": "2d", "do": "sos"}));
    let r = scenario(&p, "5d", events, json!({"state": "effected"}));
    let now = gf_model::time::parse_instant(&r.trace.now).unwrap();
    let at = r
        .log
        .iter()
        .position(|e| matches!(e.evidence, Evidence::Sos { .. }))
        .unwrap();
    for copies in 1..=5 {
        let mut log = r.log.clone();
        // The signature no longer matches the cycle it names.
        if let Evidence::Sos { cycle, .. } = &mut log[at].evidence {
            *cycle = 7;
        }
        let forged = log[at].clone();
        for _ in 1..copies {
            log.insert(at, forged.clone());
        }
        for (i, e) in log.iter_mut().enumerate() {
            e.seq = i as u64;
        }
        let t = gf_engine::eval::evaluate(&p, &log, now);
        let seen = |kind: &str, rule: &str| {
            let hit = |e: &&gf_engine::eval::Event| e.kind == kind && e.rule == rule;
            t.events.iter().filter(hit).count()
        };
        assert_eq!(seen("rejected", "evidence.rejected.wrong_cycle"), 1);
        assert_eq!(seen("ignored", "evidence.duplicate"), copies - 1);
        assert_eq!(seen("accepted", "sos.verified"), 0);
    }
}

#[test]
fn a_missed_check_in_raises_only_a_lost_contact_notice() {
    let r = scenario(
        &with_contact_lost(),
        "9d",
        healthy_week(),
        json!({"state": "effected", "cycles": ["effected"], "intents": only_a_notice(),
               "rules": ["window.elapsed_healthy", "effect.simulated_safety_notice"],
               "absent_rules": ["quorum.met", "sos.verified"]}),
    );
    let n = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_safety_notice")
        .unwrap();
    assert_eq!(n.reason, NoticeReason::ContactLost.message());
    assert!(n.reason.contains("unable to establish contact") && n.reason.contains("SIMULATED"));
}

#[test]
fn an_sos_the_plan_does_not_route_is_recorded_and_changes_nothing() {
    let p = signed(journalist());
    scenario(
        &p,
        "3d",
        vec![json!({"cycle": 0, "after": "2h", "do": "sos"})],
        json!({"state": "awaiting", "intents": {"simulated_safety_notice": 0},
               "rules": ["evidence.ignored.sos_not_routed"], "absent_rules": ["window.sos"]}),
    );
}

#[test]
fn a_forged_sos_is_rejected() {
    for tamper in ["wrong_key", "wrong_cycle"] {
        scenario(
            &with_sos(),
            "3d",
            vec![json!({"cycle": 0, "after": "2h", "do": "sos", "tamper": tamper})],
            json!({"state": "awaiting", "intents": {"simulated_safety_notice": 0},
                   "absent_rules": ["sos.verified", "window.sos"]}),
        );
    }
}

fn codes(p: &Plan) -> Vec<String> {
    validate(p).errors.into_iter().map(|e| e.code).collect()
}

#[test]
fn each_notice_needs_its_own_trigger_and_a_short_hold() {
    // an SOS notice reached by a missed check-in
    let mut p = journalist();
    p.nodes.push(notice(&p, "notice", NoticeReason::Sos));
    p.edges
        .iter_mut()
        .find(|e| e.from == "window" && e.on == "elapsed")
        .unwrap()
        .to = "notice".into();
    assert!(
        codes(&p).contains(&"unsafe_notice_path".to_string()),
        "{:?}",
        codes(&p)
    );
    // a lost-contact notice reached by an SOS
    let mut p = journalist();
    p.nodes
        .push(notice(&p, "notice", NoticeReason::ContactLost));
    p.edges.push(edge("window", "sos", "notice"));
    assert!(
        codes(&p).contains(&"unsafe_notice_path".to_string()),
        "{:?}",
        codes(&p)
    );
    // a notice behind an unknown edge
    let mut p = journalist();
    p.nodes
        .push(notice(&p, "notice", NoticeReason::ContactLost));
    p.edges
        .iter_mut()
        .find(|e| e.from == "window" && e.on == "unknown")
        .unwrap()
        .to = "notice".into();
    assert!(
        codes(&p).contains(&"unsafe_notice_path".to_string()),
        "{:?}",
        codes(&p)
    );
    // a class A hold is at most an hour
    let mut p = journalist();
    let mut n = notice(&p, "notice", NoticeReason::Sos);
    if let NodeSpec::Action { hold, .. } = &mut n.spec {
        *hold = "2h".into();
    }
    p.nodes.push(n);
    p.edges.push(edge("window", "sos", "notice"));
    assert!(
        codes(&p).contains(&"span_bounds".to_string()),
        "{:?}",
        codes(&p)
    );
    // and the class is derived, A
    assert_eq!(notice(&p, "n", NoticeReason::Sos).spec.kind(), "action");
    let NodeSpec::Action { effect, .. } = notice(&p, "n", NoticeReason::Sos).spec else {
        unreachable!()
    };
    assert_eq!(effect.class(), EffectClass::SafetyNotice);
    assert!(validate(&with_sos())
        .inferred
        .capabilities
        .contains(&"effect.simulated_safety_notice".to_string()));
}

#[test]
fn a_release_can_never_follow_an_sos() {
    let mut p = journalist();
    p.edges.push(edge("window", "sos", "friends"));
    assert!(
        codes(&p).contains(&"class_boundary".to_string()),
        "{:?}",
        codes(&p)
    );
}
