//! A JSON value that is not a plan: the finding names the part that is not one, whichever it is.

use gf_model::validate::parse_and_validate;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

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

/// The plan without `field` of the object at `at`: its one finding when the plan no longer reads,
/// and `None` when the field may be left out.
fn without(plan: &Value, at: &str, field: &str) -> Option<(String, String)> {
    let mut p = plan.clone();
    p.pointer_mut(at)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove(field);
    let (read, report) = parse_and_validate(&p.to_string());
    if read.is_some() {
        return None;
    }
    assert!(!report.ok && report.digest.is_none() && report.errors.len() == 1);
    assert_eq!(report.errors[0].code, "schema");
    Some((
        report.errors[0].path.clone(),
        report.errors[0].message.clone(),
    ))
}

#[test]
fn a_missing_field_is_named_by_the_part_that_lacks_it() {
    let (mut parts, mut top) = (0, 0);
    let mut optional = BTreeSet::new();
    for id in ["away-for-a-while", "motorcycle-ride"] {
        let plan = plan(id);
        for (name, value) in plan.as_object().unwrap() {
            // A field the plan itself lacks lies in no part.
            if let Some(found) = without(&plan, "", name) {
                let reason = format!("missing field `{name}`");
                assert_eq!(found, (String::new(), reason), "{id}");
                top += 1;
            } else {
                optional.insert(name.clone());
            }
            // A field that a list entry, or a field holding an object, lacks: that part is named.
            let at: Vec<(String, String)> = match value {
                Value::Array(all) => (0..all.len())
                    .map(|i| (format!("{name}[{i}]"), format!("/{name}/{i}")))
                    .collect(),
                Value::Object(_) => vec![(name.clone(), format!("/{name}"))],
                _ => vec![],
            };
            for (part, pointer) in at {
                let mut needed = 0;
                for field in plan.pointer(&pointer).unwrap().as_object().unwrap().keys() {
                    if let Some(found) = without(&plan, &pointer, field) {
                        let reason = format!("missing field `{field}`");
                        assert_eq!(found, (part.clone(), reason), "{id}");
                        needed += 1;
                    } else {
                        optional.insert(format!("{name}.{field}"));
                    }
                }
                assert!(
                    needed > 0,
                    "{id}: {part} reads without any one of its fields"
                );
                parts += 1;
            }
        }
    }
    assert!(
        parts > 40 && top > 20,
        "only {parts} parts and {top} fields were read"
    );
    // Every other field is required: one that may suddenly be left out changes this list.
    let optional: Vec<_> = optional.iter().map(String::as_str).collect();
    assert_eq!(optional, ["authorization", "nodes.ui"]);
}
