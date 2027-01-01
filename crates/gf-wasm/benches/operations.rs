//! How long every operation of the engine takes: `cargo bench -p gf-wasm`.
//!
//! The editor asks for a verdict, a drawing and a description on every edit, so an operation that
//! reads or signs has to fit well inside a frame of the screen (16 ms), WASM being a few times
//! slower than this. A run of a scenario answers one click and may take longer. Every operation of
//! `gf_wasm::OPERATIONS` is measured on every fixture it applies to; one without a request here
//! fails the run, and so does a median over its budget. CI proves the latter with the variable
//! `GF_BENCH_NO_TIME`, which allows no time at all.

use gf_connect::trial;
use gf_model::crypto::{sign_statement, test_public_key, test_signing_key};
use gf_model::safety::evaluate::Item;
use gf_model::safety::scenario::{materialize, SafetyScenario};
use gf_model::safety::session::SafetySession;
use gf_wasm::{call, OpClass, OPERATIONS};
use serde_json::{json, Value};
use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const RUNS: usize = 31;

fn budget(class: OpClass) -> Duration {
    Duration::from_millis(match class {
        OpClass::Read | OpClass::TestSign => 4,
        OpClass::Simulate => 60,
    })
}

fn fixture(path: &str) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join(path)).expect(path);
    serde_json::from_str(&text).expect(path)
}

/// Every file of a fixture folder with this ending, by name.
fn fixtures(dir: &str, ending: &str) -> Vec<Value> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut names: Vec<String> = std::fs::read_dir(root.join(dir))
        .expect(dir)
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .into_string()
                .expect("a name")
        })
        .filter(|n| n.ends_with(ending))
        .collect();
    names.sort();
    let read = |n: &String| fixture(&format!("fixtures/{dir}/{n}"));
    names.iter().map(read).collect()
}

fn answer(req: &Value) -> Value {
    let mut v: Value = serde_json::from_str(&call(&req.to_string())).expect("an answer");
    assert_eq!(v["ok"], true, "{}: {}", req["op"], v["error"]);
    v["result"].take()
}

/// Whose test key stands for the one a browser makes.
const BROWSER: &str = "a browser";

/// What the page does with a trial by a signature: it authorizes the plan and signs the answer.
fn sign(t: &mut Value, now: &Value) {
    let text = |of: &Value| answer(of)["text"].as_str().expect("a text").to_string();
    let signature = |text: String| {
        let statement = serde_json::from_str(&text).expect("a statement");
        sign_statement(&test_signing_key(BROWSER), &statement)
    };
    // A friend's attestation comes ready to be signed, in a plan the person authorized before.
    let mut reply = t["reply"].clone();
    let mut evidence = reply.clone();
    if reply.is_null() {
        let own = json!({"op": "statement", "plan": t["plan"]});
        let signer = answer(&own);
        t["plan"]["authorization"] = json!({"verifier": signer["signer"], "digest": signer["digest"],
            "signature": signature(text(&own))});
        let asked = answer(&json!({"op": "evaluate", "plan": t["plan"], "log": [], "now": now}))
            ["requests"][0]
            .take();
        reply = json!({"cycle": asked["cycle"], "nonce": asked["nonce"],
            "purpose": asked["purpose"], "verifier": signer["signer"], "expires_at": asked["expires_at"]});
        evidence = reply.clone();
        evidence["type"] = "response".into();
        evidence["channel"] = t["channel"].clone();
        evidence["proof"] = "".into();
    } else {
        evidence["type"] = "attestation".into();
        evidence["signature"] = "".into();
    }
    reply["signature"] = signature(text(
        &json!({"op": "statement", "plan": t["plan"], "evidence": evidence}),
    ))
    .into();
    let carries = t["carries"].as_str().expect("what carries it");
    t["code"] = carries.replace("{answer}", &reply.to_string()).into();
}

/// The requests an operation is measured on; none means nobody wrote its benchmark.
fn requests(op: &str) -> Vec<Value> {
    let plans = || fixtures("plans", ".plan.json");
    let sessions = || fixtures("safety", ".session.json");
    let of_plan = |more: Value| -> Vec<Value> {
        let with = |plan| {
            let mut r = more.clone();
            r["plan"] = plan;
            r
        };
        plans().into_iter().map(with).collect()
    };
    let runs = || -> Vec<Value> {
        let all = fixtures("scenarios", ".scenario.json").into_iter();
        all.map(|s| {
            let id = s["plan"].as_str().expect("a plan");
            json!({"plan": fixture(&format!("fixtures/plans/{id}.plan.json")), "scenario": s})
        })
        .collect()
    };
    let cases = || -> Vec<Value> {
        let of = |s: Value| {
            // A session's cases lie in the folder its id starts with, before the date.
            let id = s["id"].as_str().expect("an id");
            let dir = format!("safety/{}", &id[..id.len() - "-2027-01-01".len()]);
            let cases = fixtures(&dir, ".scenario.json").into_iter();
            cases
                .map(move |c| json!({"session": s, "scenario": c}))
                .collect::<Vec<_>>()
        };
        sessions().into_iter().flat_map(of).collect()
    };
    let words = || fixture("site/static/gen/words.en.json");
    match op {
        "version" | "registry" | "connectors" => vec![json!({})],
        "validate" | "plan_report" | "sign_test" | "statement" => of_plan(json!({})),
        "project" | "describe" => of_plan(json!({"words": words()})),
        // Every tool's own example against its own schema, as the command line carries them.
        "tool_input" => {
            let tools = fixture("crates/gf-cli/src/tools.en.json");
            let all = tools["tools"].as_array().expect("a list").iter();
            all.map(|t| json!({"schema": t["inputSchema"], "args": t["example"]}))
                .collect()
        }
        "test_public_key" => vec![json!({"verifier": "key.principal"})],
        "connector" => {
            let all = answer(&json!({"op": "connectors"}));
            let all = all["connectors"].as_array().expect("a list").iter();
            all.map(|c| json!({"id": c["id"]})).collect()
        }
        "binding_check" => {
            let plan = fixture("fixtures/plans/journalist.plan.json");
            let all = fixtures("bindings", ".binding.json").into_iter();
            all.map(|b| json!({"plan": plan, "binding": b})).collect()
        }
        "trial_open" | "trial_judge" => {
            let of = |c: &Value| {
                let id = c["id"].as_str().expect("an id");
                let signed = trial::of(id)?.means == "signature";
                let mut ask = json!({"op": "trial_open", "id": id, "channel": "ch.email", "random": "0".repeat(trial::RANDOM),
                    "plan": fixture("fixtures/plans/journalist.plan.json"), "now": "2027-01-04T09:00:00Z"});
                if signed {
                    ask["channel"] = "ch.git".into();
                    ask["public_key"] = test_public_key(BROWSER).into();
                }
                if op == "trial_open" {
                    return Some(ask);
                }
                let mut t = answer(&ask);
                if signed {
                    sign(&mut t, &ask["now"]);
                }
                let judged = json!({"op": "trial_judge", "id": id, "channel": ask["channel"],
                    "plan": t["plan"], "answer": t["code"], "now": ask["now"]});
                assert_eq!(answer(&judged)["outcome"], "confirmed", "{id}");
                Some(judged)
            };
            let all = answer(&json!({"op": "connectors"}));
            all["connectors"]
                .as_array()
                .expect("a list")
                .iter()
                .filter_map(of)
                .collect()
        }
        "notice_open" | "notice_judge" | "file_open" => {
            let of = |c: &Value| {
                let id = c["id"].as_str().expect("an id");
                let file = gf_connect::notice::of(id)?.means == "file";
                if file != (op == "file_open") {
                    return None;
                }
                let ask = json!({"op": if file { op } else { "notice_open" }, "id": id, "message": "A trial.", "random": "0".repeat(trial::RANDOM),
                    "plan": fixture("fixtures/plans/journalist.plan.json"), "now": "2027-01-04T09:00:00Z"});
                if op != "notice_judge" {
                    return Some(ask);
                }
                let sent = answer(&ask)["text"].take();
                Some(json!({"sent": sent, "answer": sent}))
            };
            let all = answer(&json!({"op": "connectors"}));
            let all = all["connectors"].as_array().expect("a list").iter();
            all.filter_map(of).collect()
        }
        "simulate" => runs(),
        "evaluate" => {
            let log = |mut r: Value| {
                r["op"] = "simulate".into();
                let done = answer(&r);
                json!({"plan": r["plan"], "log": done["log"], "now": done["trace"]["now"]})
            };
            runs().into_iter().map(log).collect()
        }
        "safety_validate" => sessions()
            .into_iter()
            .map(|s| json!({"session": s}))
            .collect(),
        "safety_sign_test" => {
            let by = |s: Value| json!({"by": s["authorizing"][0], "session": s});
            sessions().into_iter().map(by).collect()
        }
        "safety_simulate" => cases(),
        "geo_evaluate" | "geo_sign_test" => {
            let track = |c: Value| {
                let session: SafetySession = from(&c["session"]);
                let case: SafetyScenario = from(&c["scenario"]);
                let log = materialize(&session, &case).expect("a case");
                let entries: Vec<Value> = log
                    .iter()
                    .filter_map(|e| match &e.item {
                        Item::Geo(o) => Some(json!({"seq": e.seq, "at": e.at, "observation": o})),
                        _ => None,
                    })
                    .collect();
                json!({"session": c["session"], "entries": entries, "now": session.expiry})
            };
            let tracks = cases().into_iter().map(track);
            if op == "geo_evaluate" {
                return tracks.collect();
            }
            let first = |t: Value| t["entries"][0].get("observation").cloned();
            tracks
                .filter_map(first)
                .map(|o| json!({"observation": o}))
                .collect()
        }
        "geo_to_geojson" => {
            let fences = |s: Value| json!({"geofences": s["geofences"]});
            sessions().into_iter().map(fences).collect()
        }
        "geo_from_geojson" => {
            let drawn = |s: Value| {
                let r = json!({"op": "geo_to_geojson", "geofences": s["geofences"]});
                json!({"geojson": answer(&r)})
            };
            sessions().into_iter().map(drawn).collect()
        }
        _ => vec![],
    }
}

fn from<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).expect("a fixture")
}

fn main() {
    let mut found = vec![];
    println!(
        "{:<18} {:>6} {:>12} {:>8}",
        "operation", "inputs", "slowest", "budget"
    );
    for op in OPERATIONS {
        let all = requests(op.name);
        if all.is_empty() {
            found.push(format!("{}: no request measures it", op.name));
        }
        let mut worst = Duration::ZERO;
        for mut req in all.iter().cloned() {
            req["op"] = op.name.into();
            answer(&req);
            let text = req.to_string();
            let mut took: Vec<Duration> = (0..RUNS)
                .map(|_| {
                    let start = Instant::now();
                    black_box(call(black_box(&text)));
                    start.elapsed()
                })
                .collect();
            took.sort();
            worst = worst.max(took[RUNS / 2]);
        }
        let none = std::env::var_os("GF_BENCH_NO_TIME").is_some();
        let budget = if none {
            Duration::ZERO
        } else {
            budget(op.class)
        };
        let (n, us, ms) = (all.len(), worst.as_micros(), budget.as_millis());
        println!("{:<18} {n:>6} {us:>9} µs {ms:>5} ms", op.name);
        if worst > budget {
            found.push(format!("{}: {us} µs, over its {ms} ms", op.name));
        }
    }
    if !found.is_empty() {
        eprintln!("{}", found.join("\n"));
        std::process::exit(1);
    }
}
