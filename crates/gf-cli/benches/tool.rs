//! How long one call of a public tool takes on the command line, the start of the program included:
//! `cargo bench -p gf-cli --bench tool`. A script may call it for every file it has, so a call has
//! to stay well under what a person notices. CI proves the budget holds something with
//! `GF_BENCH_NO_TIME`, which allows no time at all.

use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

const RUNS: usize = 21;
const BUDGET: Duration = Duration::from_millis(100);

fn fixture(path: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let text = std::fs::read_to_string(root.join(path)).expect(path);
    serde_json::from_str(&text).expect(path)
}

fn main() -> ExitCode {
    let budget = match std::env::var_os("GF_BENCH_NO_TIME") {
        Some(_) => Duration::ZERO,
        None => BUDGET,
    };
    let plan = fixture("plans/journalist.plan.json");
    let binding = fixture("bindings/journalist.email-check-in.binding.json");
    let calls = [
        ("validate_plan", json!({"plan": plan})),
        (
            "check_connector_binding",
            json!({"plan": plan, "binding": binding}),
        ),
    ];
    let mut over = false;
    for (tool, input) in calls {
        let input = input.to_string();
        let mut took: Vec<Duration> = (0..RUNS)
            .map(|_| {
                let start = Instant::now();
                let out = Command::new(env!("CARGO_BIN_EXE_grand-finale"))
                    .args(["tool", "call", tool, "--input", &input])
                    .output()
                    .expect("it starts");
                assert!(out.status.success(), "{tool}");
                start.elapsed()
            })
            .collect();
        took.sort();
        let median = took[RUNS / 2];
        println!("{tool:<26} {median:>10.1?} of {budget:?}");
        if median > budget {
            eprintln!("{tool}: {median:.1?} is over its budget of {budget:?}");
            over = true;
        }
    }
    ExitCode::from(u8::from(over))
}
