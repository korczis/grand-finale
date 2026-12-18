//! A JSON value that is not a plan: the finding names the part that is not one, whichever it is.

use gf_model::validate::parse_and_validate;
use serde_json::{json, Map, Value};

fn plan(id: &str) -> Value {
    let path = format!(
        "{}/../../fixtures/plans/{id}.plan.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The one finding about a plan with `change` made to it: its place and its reason.
fn refused(plan: &Value, change: impl FnOnce(&mut Map<String, Value>)) -> (String, String) {
    let mut p = plan.clone();
    change(p.as_object_mut().unwrap());
    let (read, report) = parse_and_validate(&p.to_string());
    assert!(read.is_none() && !report.ok && report.digest.is_none());
    assert_eq!(report.errors.len(), 1);
    assert_eq!(report.errors[0].code, "schema");
    (
        report.errors[0].path.clone(),
        report.errors[0].message.clone(),
    )
}

#[test]
fn an_unreadable_part_is_named_wherever_it_stands() {
    let mut read = 0;
    for id in ["away-for-a-while", "motorcycle-ride"] {
        let plan = plan(id);
        for (name, value) in plan.as_object().unwrap() {
            // A value of another kind.
            let (place, reason) = refused(&plan, |p| p[name] = json!(true));
            assert_eq!(
                (&place, true),
                (name, reason.contains("boolean")),
                "{reason}"
            );
            // Only the authorization of a draft may be empty.
            if name != "authorization" {
                assert_eq!(&refused(&plan, |p| p[name] = Value::Null).0, name);
            }
            for i in 0..value.as_array().map_or(0, Vec::len) {
                let part = format!("{name}[{i}]");
                // A field the part does not know, and an entry that is no such part at all.
                let (place, reason) = refused(&plan, |p| p[name][i]["surprise"] = json!(1));
                assert_eq!(
                    (&place, true),
                    (&part, reason.contains("surprise")),
                    "{reason}"
                );
                assert_eq!(refused(&plan, |p| p[name][i] = json!(true)).0, part);
                read += 1;
            }
        }
    }
    assert!(read > 20, "only {read} parts were read");
}

#[test]
fn a_step_is_named_for_a_mistake_in_its_setting() {
    let plan = plan("away-for-a-while");
    let steps = plan["nodes"].as_array().unwrap();
    let i = steps.iter().position(|n| n["id"] == "window").unwrap();
    let change = |p: &mut Map<String, Value>| p["nodes"][i]["spec"]["duration"] = json!(7);
    let (place, reason) = refused(&plan, change);
    assert_eq!(place, format!("nodes[{i}]"));
    assert!(reason.contains("integer `7`"), "{reason}");
}

#[test]
fn what_lies_in_no_part_has_no_place_and_still_its_reason() {
    let plan = plan("away-for-a-while");
    let (place, reason) = refused(&plan, |p| drop(p.remove("title")));
    assert_eq!((&*place, &*reason), ("", "missing field `title`"));
    let (place, reason) = refused(&plan, |p| drop(p.insert("surprise".into(), json!(1))));
    assert!(
        place.is_empty() && reason.contains("surprise"),
        "{place}: {reason}"
    );
}

#[test]
fn a_plan_of_another_version_is_told_where_the_rule_stands() {
    let mut p = plan("away-for-a-while");
    p["schema"] = json!("grand-finale.plan/v0");
    let (_, report) = parse_and_validate(&p.to_string());
    let found = report.errors.iter().find(|e| e.code == "schema_version");
    let message = &found.unwrap().message;
    let (_, rule) = message.split_once("; see ").unwrap();
    let (page, section) = rule.split_once(", ").unwrap();
    let text = std::fs::read_to_string(format!("{}/../../{page}", env!("CARGO_MANIFEST_DIR")));
    let heading = format!("## {}", section.trim_matches('\''));
    assert!(text.unwrap().lines().any(|l| l == heading), "{message}");
}
