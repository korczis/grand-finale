//! `cargo xtask benchmarks <commit>`: the reports a bench run wrote (`gf_bench::Report`), judged and
//! made into the tables of the page that explains the benchmarks.
//!
//! A report belongs to the commit the site is built from, to files that were those of the commit, and
//! to the last hours (`bench_max_age_hours` of registry/documentation.toml); it measures all there is
//! to measure and states the budgets of `gf_bench::METHODS`. Anything else is refused: none of its
//! figures reaches the page, which gives the reason instead. Neither a refused report nor a missing
//! one stops the build, because the rest of the site does not depend on it.

use super::{Registry, LANGS};
use crate::table::{Cell, Kind as Column, Table};
use crate::util::json_pretty;
use gf_bench::{Method, Report, Row, METHODS, OPERATIONS as ENGINE, SCHEMA};
use gf_connect::generated::MODULES;
use gf_model::time::{parse_instant, HOUR, MINUTE};
use gf_wasm::OPERATIONS;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Where the runs write when `GF_BENCH_REPORT` names no other folder.
const REPORTS: &str = "target/bench";
/// What the page reads; build output, not tracked.
const DATA: &str = "site/static/data/benchmarks.json";

/// What a benchmark has to measure, by name.
fn expected(m: &Method) -> Vec<&'static str> {
    if m.id == ENGINE.id {
        OPERATIONS.iter().map(|o| o.name).collect()
    } else {
        MODULES.iter().map(|m| m.id).collect()
    }
}

/// Why a report is refused: the words `bench_refused_<why>` of registry/site.toml, and what was found.
#[derive(Debug, PartialEq, Serialize)]
struct Refusal {
    why: &'static str,
    found: String,
}

/// Why a report of `m` is refused for a site built from `commit` at `now`; empty when it is not.
fn refusals(r: &Report, m: &Method, commit: &str, now: i64, max_hours: usize) -> Vec<Refusal> {
    let mut out = Vec::new();
    let mut refuse = |wrong: bool, why: &'static str, found: String| {
        if wrong {
            out.push(Refusal { why, found });
        }
    };
    refuse(r.schema != SCHEMA, "schema", r.schema.clone());
    refuse(r.id != m.id, "id", r.id.clone());
    refuse(r.commit != commit, "commit", r.commit.clone());
    refuse(!r.clean, "changed", String::new());
    refuse(r.target != "native", "target", r.target.clone());
    refuse(r.runs != m.runs, "runs", r.runs.to_string());
    let age = parse_instant(&r.measured_at).map(|at| now - at);
    let fresh = -5 * MINUTE..=max_hours as i64 * HOUR;
    let fresh = age.is_ok_and(|age| fresh.contains(&age));
    refuse(!fresh, "time", r.measured_at.clone());
    let names: Vec<&str> = r.rows.iter().map(|x| x.name.as_str()).collect();
    refuse(names != expected(m), "rows", names.len().to_string());
    for x in &r.rows {
        let own = (x.class.as_str(), x.budget_ms);
        let budget = format!("{}: {} {} ms", x.name, x.class, x.budget_ms);
        refuse(!m.budgets.contains(&own), "budget", budget);
        let spread = x.spread.ordered() && x.inputs > 0;
        refuse(!spread, "spread", x.name.clone());
    }
    out
}

/// Microseconds with one decimal, as the language writes them.
fn micros(ns: u64, lang: &str) -> String {
    let text = format!("{:.1}", ns as f64 / 1000.0);
    if lang == "cs" {
        text.replace('.', ",")
    } else {
        text
    }
}

/// The rows of a report as the one table of the site.
fn table(reg: &Registry, r: &Report, lang: &str) -> Value {
    let ui = |k: &str| reg.ui(lang, k);
    // An operation is an identifier, the same in every language; a connector leads to its page.
    let named = if r.id == ENGINE.id {
        Column::Code
    } else {
        Column::Link
    };
    let mut t = Table::new(&format!("bench-{}", r.id), ui(&format!("bench_{}", r.id)))
        .column("name", ui("bench_name"), named)
        .column("class", ui("bench_class"), Column::Code)
        .column("inputs", ui("bench_inputs"), Column::Number)
        .column("median", ui("bench_median"), Column::Number)
        .column("half", ui("bench_half"), Column::Code)
        .column("range", ui("bench_range"), Column::Code)
        .column("budget", ui("bench_budget"), Column::Number)
        .column("share", ui("bench_share"), Column::Number);
    for x in &r.rows {
        let s = &x.spread;
        let of = |a: u64, b: u64| Cell {
            number: Some(b as f64),
            ..Cell::text(format!("{} – {}", micros(a, lang), micros(b, lang)))
        };
        let number = |n: f64, text: String| Cell {
            number: Some(n),
            ..Cell::text(text)
        };
        let share = s.median_ns as f64 / (x.budget_ms * 10_000) as f64;
        t.row(
            vec![
                name(reg, x, lang),
                Cell::text(&x.class),
                Cell::number(x.inputs, None),
                number(s.median_ns as f64, micros(s.median_ns, lang)),
                of(s.q1_ns, s.q3_ns),
                of(s.min_ns, s.max_ns),
                Cell::number(x.budget_ms as usize, None),
                number(
                    share,
                    format!("{} %", micros((share * 1000.0) as u64, lang)),
                ),
            ],
            Some(("bench-row", x.name.clone())),
        );
    }
    t.json()
}

/// A connector leads to its page; an operation has none.
fn name(reg: &Registry, x: &Row, lang: &str) -> Cell {
    match reg.connectors.iter().find(|c| c.id == x.name) {
        Some(c) => Cell::link(&c.get(lang).name, c.path(lang)),
        None => Cell::text(&x.name),
    }
}

/// The reports found in `dir`: what each came to, and the text of the page's data file, if any.
fn data(reg: &Registry, dir: &Path, commit: &str, now: i64) -> (Vec<String>, Option<String>) {
    let (mut said, mut benches) = (Vec::new(), Map::new());
    for m in METHODS {
        let Ok(text) = std::fs::read_to_string(dir.join(format!("{}.json", m.id))) else {
            continue;
        };
        let read = serde_json::from_str::<Report>(&text).map_err(|e| Refusal {
            why: "unreadable",
            found: e.to_string(),
        });
        let refused = match &read {
            Ok(r) => refusals(r, m, commit, now, reg.docs.bench_max_age_hours),
            Err(_) => Vec::new(),
        };
        let of = match read {
            Ok(r) if refused.is_empty() => {
                said.push(format!("{} accepted", m.id));
                let tables = LANGS.map(|l| (l.to_string(), table(reg, &r, l)));
                json!({"measured_at": r.measured_at, "runs": r.runs, "target": r.target,
                    "standing": "diagnostic", "machine": r.machine, "rows": r.rows,
                    "tables": Map::from_iter(tables)})
            }
            read => {
                let refused: Vec<Refusal> = refused.into_iter().chain(read.err()).collect();
                let why = refused.iter().map(|r| format!("{} {}", r.why, r.found));
                let why: Vec<String> = why.collect();
                said.push(format!("{} REFUSED ({})", m.id, why.join("; ")));
                json!({"standing": "refused", "refused": refused})
            }
        };
        benches.insert(m.id.into(), of);
    }
    let all = json!({"schema": "grand-finale.benchmarks/v1", "commit": commit, "benches": benches});
    let text = (!said.is_empty()).then(|| json_pretty(&all));
    (said, text)
}

/// Puts the data file in its place, or takes an older one away.
fn place(file: &Path, text: Option<String>) -> std::io::Result<()> {
    match text {
        Some(text) => std::fs::write(file, text),
        None if file.exists() => std::fs::remove_file(file),
        None => Ok(()),
    }
}

pub fn run(root: &Path, commit: &str) -> Result<String, String> {
    let dir = gf_bench::asked().unwrap_or_else(|| PathBuf::from(REPORTS));
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.expect("a clock after 1970").as_secs() as i64;
    let reg = Registry::load(root)?;
    let (said, text) = data(&reg, &root.join(dir), commit, now);
    place(&root.join(DATA), text).map_err(|e| format!("{DATA}: {e}"))?;
    Ok(if said.is_empty() {
        "benchmarks: no report, and the page says so".into()
    } else {
        format!("benchmarks: {}", said.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gf_bench::{Machine, Spread};

    const COMMIT: &str = "0123456789012345678901234567890123456789";

    fn now() -> i64 {
        parse_instant("2027-01-04T12:00:00Z").unwrap()
    }

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn report(m: &Method) -> Report {
        let budgets = |name: &str| {
            let op = OPERATIONS.iter().find(|o| o.name == name);
            let class = op.map_or(m.budgets[0].0, |o| o.class.name());
            *m.budgets.iter().find(|(c, _)| *c == class).unwrap()
        };
        let rows = expected(m).into_iter().map(|name| Row {
            name: name.into(),
            class: budgets(name).0.into(),
            inputs: 3,
            budget_ms: budgets(name).1,
            spread: Spread {
                min_ns: 1000,
                q1_ns: 1500,
                median_ns: 20_000,
                q3_ns: 21_000,
                max_ns: 90_000,
            },
        });
        Report {
            schema: SCHEMA.into(),
            id: m.id.into(),
            commit: COMMIT.into(),
            clean: true,
            measured_at: "2027-01-04T11:00:00Z".into(),
            target: "native".into(),
            runs: m.runs,
            machine: Machine {
                os: "linux".into(),
                arch: "x86_64".into(),
                cpu: "A processor".into(),
                cores: 4,
                runner: "github-hosted".into(),
            },
            rows: rows.collect(),
        }
    }

    #[test]
    fn a_report_of_this_commit_is_accepted_and_every_other_refused() {
        for m in METHODS {
            assert_eq!(refusals(&report(m), m, COMMIT, now(), 24), []);
        }
        let said = |change: &dyn Fn(&mut Report)| {
            let mut r = report(&ENGINE);
            change(&mut r);
            let all = refusals(&r, &ENGINE, COMMIT, now(), 24);
            assert_eq!(all.len(), 1, "{all:?}");
            format!("{} {}", all[0].why, all[0].found)
        };
        let names = expected(&ENGINE);
        let less = format!("rows {}", names.len() - 1);
        let first = names[0];
        let class = report(&ENGINE).rows[0].class.clone();
        type Change<'a> = &'a dyn Fn(&mut Report);
        let cases: [(Change, &str); 14] = [
            (&|r| r.schema = "x".into(), "schema x"),
            (&|r| r.id = "rules".into(), "id rules"),
            (&|r| r.commit = "f".into(), "commit f"),
            (&|r| r.clean = false, "changed "),
            (&|r| r.target = "wasm".into(), "target wasm"),
            (&|r| r.runs = 1, "runs 1"),
            (
                &|r| r.measured_at = "2027-01-03T11:59:59Z".into(),
                "time 2027-01-03T11:59:59Z",
            ),
            (
                &|r| r.measured_at = "2027-01-04T12:06:00Z".into(),
                "time 2027-01-04T12:06:00Z",
            ),
            (&|r| r.measured_at = "yesterday".into(), "time yesterday"),
            (&|r| drop(r.rows.pop()), &less),
            (
                &|r| r.rows[0].budget_ms = 400,
                &format!("budget {first}: {class} 400 ms"),
            ),
            (
                &|r| r.rows[0].class = "sign".into(),
                &format!("budget {first}: sign 4 ms"),
            ),
            (&|r| r.rows[0].spread.max_ns = 0, &format!("spread {first}")),
            (&|r| r.rows[0].inputs = 0, &format!("spread {first}")),
        ];
        for (change, why) in cases {
            assert_eq!(said(change), why);
        }
    }

    #[test]
    fn the_page_gets_the_reports_there_are_and_nothing_when_there_is_none() {
        let reg = Registry::load(&root()).unwrap();
        let dir = std::env::temp_dir().join(format!("gf-benchmarks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let made = || data(&reg, &dir, COMMIT, now());
        assert_eq!(made(), (vec![], None));
        report(&gf_bench::RULES).write(&dir).unwrap();
        let (found, text) = made();
        assert_eq!(found, ["rules accepted"], "one of the two is enough");
        let v: Value = serde_json::from_str(&text.clone().unwrap()).unwrap();
        assert!(v["benches"]["operations"].is_null());
        let rules = &v["benches"]["rules"];
        assert_eq!(rules["standing"], "diagnostic");
        for (lang, median) in [("cs", "20,0"), ("en", "20.0")] {
            let t = &rules["tables"][lang];
            assert!(crate::table::is_table(t));
            assert!(!t.to_string().contains("[[missing"), "{t}");
            let cells = &t["rows"][0]["cells"];
            assert!(cells[0]["href"]
                .as_str()
                .unwrap()
                .contains(if lang == "cs" {
                    "konektory/"
                } else {
                    "en/connectors/"
                }));
            assert_eq!(cells[3]["text"], median);
            let share = if lang == "cs" { "1,0 %" } else { "1.0 %" };
            assert_eq!(cells[7]["text"], share);
        }
        report(&ENGINE).write(&dir).unwrap();
        assert_eq!(made().0, ["operations accepted", "rules accepted"]);
        let (other, _) = data(&reg, &dir, "other", now());
        assert!(other[0].contains(&format!("operations REFUSED (commit {COMMIT})")));
        // One refused report takes nothing from the other, and none of its figures is published.
        std::fs::write(dir.join("rules.json"), "{}").unwrap();
        let (said, one) = made();
        assert!(
            said[1].starts_with("rules REFUSED (unreadable missing field"),
            "{said:?}"
        );
        let v: Value = serde_json::from_str(&one.unwrap()).unwrap();
        assert_eq!(v["benches"]["operations"]["standing"], "diagnostic");
        let rules = &v["benches"]["rules"];
        assert_eq!(rules["refused"][0]["why"], "unreadable");
        assert!(rules["rows"].is_null() && rules["tables"].is_null());

        let file = dir.join("page.json");
        place(&file, None).unwrap();
        place(&file, text).unwrap();
        assert!(file.exists());
        place(&file, None).unwrap();
        assert!(!file.exists(), "an older report is taken away");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_refusal_has_its_words_in_both_languages() {
        let reg = Registry::load(&root()).unwrap();
        let whys = [
            "schema",
            "id",
            "commit",
            "changed",
            "target",
            "runs",
            "time",
            "rows",
            "budget",
            "spread",
            "unreadable",
        ];
        for (why, lang) in whys.iter().flat_map(|w| LANGS.map(|l| (w, l))) {
            let words = reg.ui(lang, &format!("bench_refused_{why}"));
            assert!(!words.starts_with("[["), "{lang} {why}");
        }
    }

    #[test]
    fn the_command_says_what_it_found() {
        let root = crate::util::broken("benchmarks-run", "site");
        let target = root.join("target");
        let _ = std::fs::remove_file(&target);
        assert!(run(&root, COMMIT).unwrap().contains("no report"));
        let mut r = report(&ENGINE);
        let old = r.clone().write(&target.join("bench"));
        assert!(old.is_ok());
        assert!(run(&root, COMMIT).unwrap().contains("REFUSED (time "));
        r.measured_at = gf_bench::Report::new(&ENGINE, vec![], &self::root())
            .unwrap()
            .measured_at;
        r.write(&target.join("bench")).unwrap();
        assert!(run(&root, COMMIT).unwrap().ends_with("operations accepted"));
        assert!(root.join(DATA).exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
