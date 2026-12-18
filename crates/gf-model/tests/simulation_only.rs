//! The validator's simulation-only guards (I0057): this release names simulated carriers,
//! synthetic documents and declared recipients only. Each guard refuses one mutation of the
//! reference plan with its own code; without the guard the mutated plan would pass.

use gf_model::validate::parse_and_validate;
use serde_json::Value;
use std::path::PathBuf;

fn reference() -> Value {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans/journalist.plan.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn release(p: &mut Value) -> &mut Value {
    p["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["spec"]["type"] == "action")
        .map(|n| &mut n["spec"]["effect"])
        .expect("the reference plan has an action")
}

fn codes(p: &Value) -> Vec<String> {
    let (_, report) = parse_and_validate(&p.to_string());
    report.errors.into_iter().map(|e| e.code).collect()
}

const GUARDS: [&str; 4] = [
    "live_carrier",
    "real_document",
    "unknown_document",
    "unknown_recipient",
];

#[test]
fn the_reference_plan_passes_every_guard() {
    let c = codes(&reference());
    for code in GUARDS {
        assert!(
            !c.iter().any(|x| x == code),
            "{code} on the unmutated plan: {c:?}"
        );
    }
}

#[test]
fn each_simulation_only_guard_refuses_its_mutation() {
    type Mutation = fn(&mut Value);
    let cases: [(&str, Mutation); 4] = [
        ("live_carrier", |p| {
            p["channels"][0]["carrier"] = "smtp".into()
        }),
        ("real_document", |p| {
            p["documents"][0]["synthetic"] = false.into()
        }),
        ("unknown_document", |p| {
            release(p)["document"] = "doc.not-declared".into()
        }),
        ("unknown_recipient", |p| {
            release(p)["recipients"][0] = "rcpt.not-declared".into()
        }),
    ];
    assert_eq!(cases.map(|(c, _)| c), GUARDS);
    for (code, mutate) in cases {
        let mut p = reference();
        mutate(&mut p);
        let c = codes(&p);
        assert!(c.iter().any(|x| x == code), "{code} not refused: {c:?}");
    }
}
