//! The browser's entry as a caller meets it: the raw memory interface, a simulation stopped at a
//! moment, and the reason each request is refused.

use gf_wasm::{call, gf_alloc, gf_call, gf_free};
use serde_json::{json, Value};

fn fixture(path: &str) -> Value {
    let path = format!("{}/../../fixtures/{path}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn plan() -> Value {
    fixture("plans/journalist.plan.json")
}

fn ask(req: Value) -> Value {
    serde_json::from_str(&call(&req.to_string())).unwrap()
}

fn refused(req: Value, why: &str) {
    let v = ask(req);
    assert_eq!(v["ok"], false, "{v}");
    assert!(v["error"].as_str().unwrap().contains(why), "{v}");
}

#[test]
fn a_request_written_into_memory_is_answered_with_its_length() {
    let text = r#"{"op":"version"}"#;
    // SAFETY: the request is written into the allocation `gf_alloc` gave for its length, read
    // once by `gf_call` and freed once.
    let packed = unsafe {
        let p = gf_alloc(text.len());
        std::ptr::copy_nonoverlapping(text.as_ptr(), p, text.len());
        let packed = gf_call(p, text.len());
        gf_free(p, text.len());
        gf_free(std::ptr::null_mut(), 0);
        packed
    };
    // A pointer has 32 bits in the browser and 64 here, so only the length can be read back; the
    // browser tests read the answer itself.
    assert_eq!(packed as u32 as usize, call(text).len());
    // SAFETY: an empty request still has an allocation of its own to free.
    unsafe { gf_free(gf_alloc(0), 0) };
}

#[test]
fn a_simulation_stops_at_the_moment_asked_for() {
    let scenario = fixture("scenarios/silent-release.scenario.json");
    let run = |until: Value, scenario: Value| {
        ask(json!({"op": "simulate", "plan": plan(), "scenario": scenario, "until": until}))
    };
    let whole = run(Value::Null, scenario.clone());
    let early = run("1d".into(), scenario.clone());
    assert_eq!(whole["result"]["trace"]["status"]["state"], "effected");
    assert_eq!(early["result"]["trace"]["status"]["state"], "awaiting");
    // A plan and a scenario may come as text, as an editor holds them.
    let text = ask(json!({"op": "simulate", "plan": plan().to_string(),
        "scenario": scenario.to_string()}));
    let digest = |v: &Value| v["result"]["trace"]["trace_digest"].clone();
    assert_eq!(digest(&text), digest(&whole));
    assert_eq!(run("soon".into(), scenario)["ok"], false);
}

#[test]
fn a_request_that_cannot_be_served_says_why() {
    refused(
        json!({"op": "simulate", "plan": plan()}),
        "missing scenario",
    );
    refused(json!({"op": "sign_test"}), "missing plan");
    refused(json!({"op": "sign_test", "plan": {"id": "x"}}), "schema: ");
    let mut broken = plan();
    broken["principal"]["verifier"] = "nobody".into();
    let scenario = fixture("scenarios/silent-release.scenario.json");
    refused(
        json!({"op": "simulate", "plan": broken, "scenario": scenario}),
        "invalid plan: bad_principal",
    );
}

#[test]
fn a_test_key_is_the_one_the_fixtures_register() {
    let key = ask(json!({"op": "test_public_key", "verifier": "key.principal"}));
    assert_eq!(key["result"], plan()["verifiers"][0]["public_key"]);
    refused(json!({"op": "test_public_key"}), "missing verifier");
}
