//! Direct calls of `evaluate` (I0231): a caller without the editor meets the same refusal. A plan
//! the validator refuses plans nothing, signed or not, and neither does one changed after it was
//! signed. `evaluate_with` with a report its caller made up is not judged here: given a plan
//! without its schedule it stops on its own check, which fails closed without saying why.

use gf_engine::eval::evaluate;
use gf_engine::sim::{parse_scenario, run};
use gf_model::crypto::test_signing_key;
use gf_model::time::parse_instant;
use gf_model::validate::{authorize, parse_and_validate, validate};
use gf_model::Plan;
use serde_json::{json, Value};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

/// `plan` with `change` made to its JSON.
fn changed(plan: &Value, change: impl FnOnce(&mut Value)) -> Plan {
    let mut v = plan.clone();
    change(&mut v);
    serde_json::from_value(v).unwrap()
}

/// The outcomes a plan may leave without an edge: an unknown outcome then pauses, and an SOS that
/// no edge routes is recorded as not routed. Every other step and edge is required.
const OPTIONAL: [&str; 2] = ["unknown", "sos"];

/// `plan` broken in each way: without each step and each edge, with each time unreadable, with no
/// revision and of another version. Each comes with what was broken and whether the plan stays
/// valid, which only a plan without an edge of an `OPTIONAL` outcome does.
fn broken(plan: &Value) -> Vec<(String, Plan, bool)> {
    let mut all = Vec::new();
    for (field, value) in [
        ("revision", json!(0)),
        ("schema", json!("grand-finale.plan/v0")),
    ] {
        all.push((
            field.to_string(),
            changed(plan, |p| p[field] = value),
            false,
        ));
    }
    for list in ["nodes", "edges"] {
        for (i, part) in plan[list].as_array().unwrap().iter().enumerate() {
            let without = changed(plan, |p| {
                p[list].as_array_mut().unwrap().remove(i);
            });
            let optional = list == "edges" && OPTIONAL.contains(&part["on"].as_str().unwrap());
            all.push((format!("without {list}[{i}]"), without, optional));
        }
    }
    for (i, node) in plan["nodes"].as_array().unwrap().iter().enumerate() {
        for time in ["duration", "hold"] {
            if node["spec"].get(time).is_some() {
                let soon = changed(plan, |p| p["nodes"][i]["spec"][time] = json!("soon"));
                all.push((format!("nodes[{i}].{time}"), soon, false));
            }
        }
    }
    all
}

#[test]
fn a_refused_plan_plans_nothing_when_evaluate_is_called_directly() {
    let (mut planned, mut calls, mut valid) = (0, 0, 0);
    for entry in std::fs::read_dir(format!("{FIXTURES}/scenarios")).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_str().unwrap().ends_with(".scenario.json") {
            continue;
        }
        let s = parse_scenario(&std::fs::read_to_string(path).unwrap()).unwrap();
        let text = std::fs::read_to_string(format!("{FIXTURES}/plans/{}.plan.json", s.plan));
        let mut plan = parse_and_validate(&text.unwrap()).0.unwrap();
        let whole = run(&plan, &s);
        let now = parse_instant(&whole.trace.now).unwrap();
        planned += whole.trace.intents.len();
        let key = test_signing_key(&plan.principal.verifier);
        for (what, p, optional) in broken(&serde_json::to_value(&plan).unwrap()) {
            // No variant is passed over unsaid: one stays valid exactly when it may.
            assert_eq!(validate(&p).ok, optional, "{}, {what}", s.id);
            if optional {
                valid += 1;
                continue;
            }
            for p in [p.clone(), authorize(p, &key)] {
                let t = evaluate(&p, &whole.log, now);
                let got = (t.status.state.as_str(), t.intents.len());
                assert_eq!(got, ("invalid", 0), "{}, {what}", s.id);
                calls += 1;
            }
        }
        plan.title.push('!');
        let t = evaluate(&plan, &whole.log, now);
        let got = (t.status.state.as_str(), t.intents.len());
        assert_eq!(got, ("paused", 0), "{}, changed after it was signed", s.id);
    }
    assert!(planned > 0, "the whole plans planned nothing either");
    assert!(calls > 500, "only {calls} calls with a refused plan");
    assert!(valid > 0, "no plan routes an optional outcome");
}
