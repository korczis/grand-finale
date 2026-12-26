//! How long the rules of every connector take to judge a configuration: `cargo bench -p gf-connect`.
//!
//! The form judges on every keystroke, so one judgement has to fit well inside a frame of the screen
//! (16 ms), WASM being a few times slower than this. Every built connector is measured on every case
//! its `config.toml` states; none is named here. The median of a case over the budget fails the run; CI proves that with the
//! variable `GF_BENCH_NO_TIME`, which allows no time at all.

use gf_connect::binding::Binding;
use gf_connect::generated::MODULES;
use gf_connect::registry;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const BUDGET: Duration = Duration::from_millis(2);
const RUNS: usize = 101;

fn texts(v: Option<&toml::Value>) -> Vec<String> {
    let list = v.and_then(|v| v.as_array()).cloned().unwrap_or_default();
    list.iter()
        .map(|s| s.as_str().expect("a text").into())
        .collect()
}

fn map(v: Option<&toml::Value>) -> BTreeMap<String, String> {
    let table = v.and_then(|v| v.as_table()).cloned().unwrap_or_default();
    let text = |(k, v): (String, toml::Value)| (k, v.as_str().expect("a text").to_string());
    table.into_iter().map(text).collect()
}

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules/connectors");
    let none = std::env::var_os("GF_BENCH_NO_TIME").is_some();
    let budget = if none { Duration::ZERO } else { BUDGET };
    let mut slow = vec![];
    println!("{:<32} {:>6} {:>10}", "connector", "cases", "slowest");
    for m in MODULES {
        let text = std::fs::read_to_string(dir.join(m.id).join("config.toml")).expect("config");
        let config: toml::Table = text.parse().expect("TOML");
        let d = registry::find(m.id).expect("registered").descriptor();
        let cases = config["case"].as_array().expect("cases");
        let mut worst = Duration::ZERO;
        for case in cases {
            let binding = Binding {
                schema: String::new(),
                connector: m.id.into(),
                config_version: d.config_version,
                plan_digest: String::new(),
                channels: texts(case.get("channels")),
                recipients: map(case.get("recipients")),
                settings: map(case.get("settings")),
            };
            let mut took: Vec<Duration> = (0..RUNS)
                .map(|_| {
                    let start = Instant::now();
                    black_box(m.judge(d, black_box(&binding)));
                    start.elapsed()
                })
                .collect();
            took.sort();
            worst = worst.max(took[RUNS / 2]);
        }
        println!(
            "{:<32} {:>6} {:>8} µs",
            m.id,
            cases.len(),
            worst.as_micros()
        );
        if worst > budget {
            slow.push(m.id);
        }
    }
    if !slow.is_empty() {
        eprintln!("over {} ms: {}", budget.as_millis(), slow.join(", "));
        std::process::exit(1);
    }
}
