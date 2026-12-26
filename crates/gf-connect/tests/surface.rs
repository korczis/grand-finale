//! What the CLI and the browser show of the contract (`surface`): the list with every
//! connector's state, one connector by id or alias, and a binding judged before any call.
mod support;

use gf_connect::surface::{check_binding, describe, list, unreadable, LIST_SCHEMA};
use gf_connect::CONTRACT_VERSION;
use serde_json::json;
use support::*;

#[test]
fn the_list_holds_every_connector_with_its_state() {
    let l = list();
    assert_eq!(l["schema"], LIST_SCHEMA);
    assert_eq!(l["contract"], CONTRACT_VERSION);
    let all = l["connectors"].as_array().unwrap();
    assert_eq!(
        (l["built"].as_u64(), l["total"].as_u64(), all.len()),
        (Some(31), Some(60), 60)
    );
    let built = all.iter().find(|c| c["id"] == "email-check-in").unwrap();
    assert_eq!(
        (built["state"].as_str(), built["verified"].as_str()),
        (Some("built"), Some("emulator"))
    );
    let pending = all.iter().find(|c| c["id"] == "passkey-webauthn").unwrap();
    assert_eq!(pending["issue"], "I0313");
    assert!(pending["blocker"].as_str().unwrap().contains("(I0301)"));
    // The owner declined two (ADR 0024): they are not work in progress.
    let declined: Vec<&str> = all
        .iter()
        .filter(|c| c["state"] == "declined")
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        declined,
        ["legal-document-verification", "death-record-evidence"]
    );
}

#[test]
fn a_connector_is_described_by_its_alias_too() {
    let d = describe("e-mailova-zprava").unwrap();
    assert_eq!(
        (d["id"].as_str(), d["state"].as_str()),
        (Some("email-message"), Some("built"))
    );
    assert_eq!(d["limits"]["attempts"], 3);
    assert_eq!(
        describe("nothing"),
        Err(gf_connect::ConnectorError::validation(
            "no connector nothing"
        ))
    );
}

#[test]
fn what_cannot_be_read_is_refused_in_the_same_shape() {
    let e = gf_connect::binding::Binding::parse("{}").unwrap_err();
    let v = unreadable("schema", "binding", e);
    assert_eq!((&v["ok"], &v["connector"]), (&json!(false), &json!(null)));
    assert_eq!(v["error"]["kind"], "validation");
    assert_eq!(v["problems"][0]["code"], "schema");
    assert_eq!(v["problems"][0]["field"], "binding");
    let why = v["problems"][0]["why"].as_str().unwrap();
    assert!(why.contains("missing field"), "{why}");
}

#[test]
fn a_binding_is_judged_as_the_gateway_would() {
    let plan = journalist();
    assert_eq!(
        check_binding(&plan, &inbound(&plan, &["ch.git"])),
        json!({"ok": true, "connector": "signed-webhook"})
    );
    let mut other = inbound(&plan, &["ch.git"]);
    other.connector = "nothing".into();
    assert_eq!(
        check_binding(&plan, &other)["error"]["why"],
        "no connector nothing"
    );
    // A binding that does not fit is refused with every reason, each at its field.
    let mut stale = inbound(&plan, &[]);
    stale.plan_digest = "sha256:other".into();
    let v = check_binding(&plan, &stale);
    let at: Vec<_> = v["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["code"].as_str().unwrap(), p["field"].as_str().unwrap()))
        .collect();
    assert_eq!(v["ok"], false);
    assert_eq!(
        at,
        [
            ("other_revision", "plan_digest"),
            ("channels_missing", "channels")
        ]
    );
    let mut broken = plan.clone();
    broken.nodes.clear();
    let v = check_binding(&broken, &inbound(&plan, &["ch.git"]));
    assert_eq!(
        (v["ok"].as_bool(), v["error"]["why"].as_str()),
        (Some(false), Some("the plan is not valid"))
    );
}
