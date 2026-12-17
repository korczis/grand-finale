//! The browser entry point: `gf_call(json) -> json` over a raw C ABI (the AlgoGlyph pattern: no
//! wasm-bindgen, no generated glue). The same [`call`] runs natively in tests, so the browser and
//! the CLI share one evaluator and one set of fixtures.
//!
//! ABI v1: `gf_alloc(len) -> ptr`, write UTF-8 JSON there, `gf_call(ptr, len) -> u64` returns
//! `(out_ptr << 32) | out_len`; read the response, then `gf_free(out_ptr, out_len)` and
//! `gf_free(ptr, len)`.
//!
//! Requests: `{"op": "version"}`, `{"op": "validate", "plan": {...}}`,
//! `{"op": "sign_test", "plan": {...}}`, `{"op": "simulate", "plan": {...}, "scenario": {...},
//! "until"?: "20d"}`, `{"op": "registry"}`, `{"op": "test_public_key", "verifier": "id"}`.
//! Every response is `{"ok": true, "result": ...}` or `{"ok": false, "error": "..."}`.

use gf_engine::adapters::REGISTRY;
use gf_engine::policy::LIMITS;
use gf_engine::sim::{parse_scenario, run, run_until};
use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::time::{parse_instant, parse_span};
use gf_model::validate::{authorize, parse_and_validate};
use gf_model::{NodeSpec, Plan, NODE_KINDS};
use serde_json::{json, Value};

pub const ABI_VERSION: u32 = 1;

fn plan_of(req: &Value) -> Result<(Plan, gf_model::validate::Report), String> {
    let text = match req.get("plan") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => return Err("missing plan".into()),
    };
    match parse_and_validate(&text) {
        (Some(p), r) => Ok((p, r)),
        (None, r) => Err(r
            .errors
            .iter()
            .map(|e| format!("{}: {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join("; ")),
    }
}

fn dispatch(req: &Value) -> Result<Value, String> {
    match req.get("op").and_then(Value::as_str) {
        Some("version") => Ok(json!({"abi": ABI_VERSION, "engine": env!("CARGO_PKG_VERSION")})),
        Some("validate") => {
            let (_, r) = plan_of(req)?;
            Ok(serde_json::to_value(r).unwrap())
        }
        Some("sign_test") => {
            let (p, _) = plan_of(req)?;
            let key = test_signing_key(&p.principal.verifier);
            Ok(serde_json::to_value(authorize(p, &key)).unwrap())
        }
        Some("simulate") => {
            let (p, r) = plan_of(req)?;
            if !r.ok {
                return Err(format!(
                    "invalid plan: {}",
                    r.errors
                        .iter()
                        .map(|e| e.code.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            let s = match req.get("scenario") {
                Some(Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
                None => return Err("missing scenario".into()),
            };
            let s = parse_scenario(&s)?;
            let result = match req.get("until").and_then(Value::as_str) {
                Some(u) => {
                    let first = match &p.schedule().ok_or("no schedule")?.spec {
                        NodeSpec::Schedule { first, .. } => {
                            parse_instant(first).map_err(|e| e.0)?
                        }
                        _ => unreachable!(),
                    };
                    run_until(&p, &s, first + parse_span(u).map_err(|e| e.0)?)
                }
                None => run(&p, &s),
            };
            Ok(serde_json::to_value(result).unwrap())
        }
        Some("registry") => {
            Ok(json!({"node_kinds": NODE_KINDS, "adapters": REGISTRY, "limits": LIMITS}))
        }
        Some("test_public_key") => {
            let v = req
                .get("verifier")
                .and_then(Value::as_str)
                .ok_or("missing verifier")?;
            Ok(json!(test_public_key(v)))
        }
        Some(op) => Err(format!("unknown op '{op}'")),
        None => Err("missing op".into()),
    }
}

/// The one entry point, native or wasm.
pub fn call(request: &str) -> String {
    let out = match serde_json::from_str::<Value>(request) {
        Ok(req) => match dispatch(&req) {
            Ok(v) => json!({"ok": true, "result": v}),
            Err(e) => json!({"ok": false, "error": e}),
        },
        Err(e) => json!({"ok": false, "error": format!("request is not JSON: {e}")}),
    };
    out.to_string()
}

#[no_mangle]
pub extern "C" fn gf_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `len` must come from `gf_alloc` or `gf_call` and be freed once.
#[no_mangle]
pub unsafe extern "C" fn gf_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

/// # Safety
/// `ptr..ptr+len` must be a live allocation from `gf_alloc` holding UTF-8.
#[no_mangle]
pub unsafe extern "C" fn gf_call(ptr: *const u8, len: usize) -> u64 {
    let input = std::slice::from_raw_parts(ptr, len);
    let text = String::from_utf8_lossy(input);
    let mut out = call(&text).into_bytes();
    out.shrink_to_fit();
    let (p, l) = (out.as_mut_ptr(), out.len());
    std::mem::forget(out);
    ((p as u64) << 32) | (l as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ops() {
        let v: Value = serde_json::from_str(&call(r#"{"op":"version"}"#)).unwrap();
        assert_eq!(v["result"]["abi"], 1);
        let v: Value = serde_json::from_str(&call("nope")).unwrap();
        assert_eq!(v["ok"], false);
        let v: Value = serde_json::from_str(&call(r#"{"op":"what"}"#)).unwrap();
        assert!(v["error"].as_str().unwrap().contains("unknown op"));
        let v: Value = serde_json::from_str(&call(r#"{"op":"registry"}"#)).unwrap();
        assert!(v["result"]["node_kinds"].as_array().unwrap().len() >= 9);
    }

    #[test]
    fn simulate_matches_the_native_engine() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plan =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        let scen = std::fs::read_to_string(
            root.join("fixtures/scenarios/partition-recovery.scenario.json"),
        )
        .unwrap();
        let req = json!({"op": "simulate", "plan": plan, "scenario": scen});
        let v: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        let p: Plan = serde_json::from_str(&plan).unwrap();
        let native = run(&p, &parse_scenario(&scen).unwrap());
        assert_eq!(
            v["result"]["trace"]["trace_digest"],
            json!(native.trace.trace_digest)
        );
        // Editing the plan in the "editor" changes the result: threshold 3 of 3 friends.
        let mut edited: Value = serde_json::from_str(&plan).unwrap();
        for n in edited["nodes"].as_array_mut().unwrap() {
            if n["id"] == "quorum" {
                n["spec"]["threshold"] = json!(3);
            }
        }
        let signed: Value = serde_json::from_str(&call(
            &json!({"op": "sign_test", "plan": edited}).to_string(),
        ))
        .unwrap();
        let req = json!({"op": "simulate", "plan": signed["result"], "scenario": scen});
        let v: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        assert_eq!(v["result"]["trace"]["status"]["state"], "paused");
    }
}
