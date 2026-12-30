//! How long the rules of every connector take to judge a configuration: `cargo bench -p gf-connect`.
//!
//! The budget and the number of samples stand in `gf_bench::RULES`. Every built connector is measured on every case
//! its `config.toml` states; none is named here. The median of a case over the budget fails the run; CI proves that with the
//! variable `GF_BENCH_NO_TIME`, which allows no time at all.

use gf_bench::{Row, Spread, RULES as METHOD};
use gf_connect::binding::Binding;
use gf_connect::generated::MODULES;
use gf_connect::registry;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::path::PathBuf;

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
    let class = METHOD.budgets[0].0;
    let budget = METHOD.budget(class, gf_bench::no_time());
    let (mut slow, mut rows) = (vec![], vec![]);
    println!("{:<32} {:>6} {:>10}", "connector", "cases", "slowest");
    for m in MODULES {
        let text = std::fs::read_to_string(dir.join(m.id).join("config.toml")).expect("config");
        let config: toml::Table = text.parse().expect("TOML");
        let d = registry::find(m.id).expect("registered").descriptor();
        let cases = config["case"].as_array().expect("cases");
        let mut worst = Spread::default();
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
            worst = worst.slower(METHOD.measure(|| m.judge(d, black_box(&binding))));
        }
        println!(
            "{:<32} {:>6} {:>8} µs",
            m.id,
            cases.len(),
            worst.median().as_micros()
        );
        if worst.median() > budget {
            slow.push(m.id);
        }
        rows.push(Row {
            name: m.id.into(),
            class: class.into(),
            inputs: cases.len(),
            budget_ms: budget.as_millis() as u64,
            spread: worst,
        });
    }
    gf_bench::finish(&METHOD, rows, gf_bench::asked().as_deref()).expect("the report");
    if !slow.is_empty() {
        eprintln!("over {} ms: {}", budget.as_millis(), slow.join(", "));
        std::process::exit(1);
    }
}
