//! Every Safety Session fixture authorizes a real plan (I0114): the plan it names exists, its
//! digest is the one the session signed, and the plan can raise only class A notices.

use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::safety::session::SafetySession;
use gf_model::time::{parse_instant, parse_span};
use gf_model::validate::{parse_and_validate, plan_digest, AuthState};
use gf_model::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn plan(id: &str) -> Plan {
    let path = fixtures().join(format!("plans/{id}.plan.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (p, r) = parse_and_validate(&text);
    assert!(r.ok, "{id}: {:?}", r.errors);
    assert_eq!(r.authorization, AuthState::Valid, "{id}");
    p.unwrap()
}

fn sessions() -> Vec<SafetySession> {
    let v: Vec<SafetySession> = std::fs::read_dir(fixtures().join("safety"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".session.json"))
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect();
    assert!(!v.is_empty());
    v
}

#[test]
fn every_session_is_bound_to_a_fixture_plan() {
    for s in sessions() {
        let p = plan(&s.plan.id);
        assert_eq!(s.plan.digest, plan_digest(&p), "{}", s.id);
        assert_eq!(s.plan.revision, p.revision, "{}", s.id);
        // the same person, the same key, the same contacts
        assert_eq!(p.principal.verifier, s.subject, "{}", s.id);
        let key = |id: &str| p.verifiers.iter().find(|v| v.id == id).unwrap();
        assert_eq!(
            key(&s.subject).public_key,
            s.party(&s.subject).unwrap().public_key
        );
        let contacts: Vec<&str> = s.recipients.iter().map(|r| r.party.as_str()).collect();
        let told: Vec<&str> = p.recipients.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(told, contacts, "{}", s.id);
    }
}

#[test]
fn a_session_plan_holds_only_class_a_effects_and_spans_the_session() {
    for s in sessions() {
        let p = plan(&s.plan.id);
        let (mut notices, mut first, mut window) = (0, None, None);
        for n in &p.nodes {
            match &n.spec {
                NodeSpec::Action { effect, .. } => {
                    assert_eq!(effect.class(), EffectClass::SafetyNotice, "{}", n.id);
                    notices += 1;
                }
                NodeSpec::Schedule { first: f, .. } => first = Some(f.clone()),
                NodeSpec::Window { duration, .. } => window = parse_span(duration).ok(),
                _ => {}
            }
        }
        assert!(notices >= 1, "{}", s.id);
        assert!(p.documents.is_empty(), "{}", s.id);
        assert_eq!(first.as_deref(), Some(s.start.as_str()), "{}", s.id);
        let span = parse_instant(&s.expiry).unwrap() - parse_instant(&s.start).unwrap();
        assert_eq!(window, Some(span), "{}", s.id);
    }
}

fn replay(p: &Plan, events: Vec<Value>, expect: Value) -> SimResult {
    // the plan's acknowledgement window is the shortest allowed, an hour; its nodes answer at once
    let quick: BTreeMap<&str, Value> = p
        .verifiers
        .iter()
        .filter(|v| v.id.starts_with("coord."))
        .map(|v| (v.id.as_str(), json!({"delay": "1m"})))
        .collect();
    let s = json!({
        "schema": "grand-finale.scenario/v1", "id": "session-plan", "title": "Session plan",
        "summary": "A synthetic session plan case.", "plan": p.id, "until": "1d",
        "coordinators": quick,
        "events": events, "expect": expect,
    });
    let r = run(p, &parse_scenario(&s.to_string()).unwrap());
    assert_eq!(r.failures, Vec::<String>::new(), "{:#?}", r.trace.events);
    r
}

#[test]
fn a_session_plan_raises_one_notice_for_an_sos_or_for_silence() {
    for s in sessions() {
        let p = plan(&s.plan.id);
        let once = json!({"simulated_challenge": 1, "simulated_safety_notice": 1,
                          "simulated_release": 0, "simulated_notify": 0});
        replay(
            &p,
            vec![json!({"cycle": 0, "after": "10m", "do": "sos"})],
            json!({"state": "effected", "intents": once, "rules": ["window.sos"]}),
        );
        let span = parse_instant(&s.expiry).unwrap() - parse_instant(&s.start).unwrap();
        let health: Vec<Value> = p
            .channels
            .iter()
            .map(|c| {
                json!({"cycle": 0, "after": "0h", "do": "health", "channel": c.id,
                       "span": format!("{}m", span / 60), "status": "healthy", "complete": true})
            })
            .collect();
        replay(
            &p,
            health,
            json!({"state": "effected", "intents": once, "rules": ["window.elapsed_healthy"]}),
        );
        // with no proof that the channel worked, silence is unknown and nobody is told
        replay(
            &p,
            vec![],
            json!({"state": "paused", "intents": {"simulated_safety_notice": 0}}),
        );
    }
}
