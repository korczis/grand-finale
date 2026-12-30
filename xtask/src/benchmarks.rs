//! `cargo xtask benchmarks <commit>`: the reports a bench run wrote (`gf_bench::Report`), judged and
//! made into the tables of the page that explains the benchmarks.
//!
//! A report belongs to the commit the site is built from, to files that were those of the commit, and
//! to the last hours (`bench_max_age_hours` of registry/documentation.toml); it measures all there is
//! to measure and states the budgets of `gf_bench::METHODS`. Anything else is refused, so the build
//! stops. No report is no error: the file the page reads is taken away and the page says so.

use super::{Registry, LANGS};
use crate::table::{Cell, Kind as Column, Table};
use crate::util::json_pretty;
use gf_bench::{Method, Report, Row, METHODS, OPERATIONS as ENGINE, SCHEMA};
use gf_connect::generated::MODULES;
use gf_model::time::{parse_instant, HOUR, MINUTE};
use gf_wasm::OPERATIONS;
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

/// What is wrong with a report of `m` for a site built from `commit` at `now`.
fn problems(r: &Report, m: &Method, commit: &str, now: i64, max_hours: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut refuse = |wrong: bool, why: String| {
        if wrong {
            out.push(why);
        }
    };
    refuse(r.schema != SCHEMA, format!("its schema is '{}'", r.schema));
    refuse(r.id != m.id, format!("it is the report of '{}'", r.id));
    let other = format!("it measured another commit, {}", r.commit);
    refuse(r.commit != commit, other);
    refuse(
        !r.clean,
        "it measured files changed after the commit".into(),
    );
    refuse(
        r.target != "native",
        format!("its target is '{}'", r.target),
    );
    let runs = format!("it took {} samples, not {}", r.runs, m.runs);
    refuse(r.runs != m.runs, runs);
    match parse_instant(&r.measured_at) {
        Ok(at) => {
            let old = format!("it is older than {max_hours} h, from {}", r.measured_at);
            refuse(now - at > max_hours as i64 * HOUR, old);
            let ahead = format!("it comes from the future, {}", r.measured_at);
            refuse(at - now > 5 * MINUTE, ahead);
        }
        Err(e) => refuse(true, format!("measured_at: {e}")),
    }
    let names: Vec<&str> = r.rows.iter().map(|x| x.name.as_str()).collect();
    refuse(
        names != expected(m),
        "it does not measure each thing once".into(),
    );
    for x in &r.rows {
        let own = (x.class.as_str(), x.budget_ms);
        let budget = format!("{}: no such budget, {} {} ms", x.name, x.class, x.budget_ms);
        refuse(!m.budgets.contains(&own), budget);
        let spread = format!("{}: its times are no spread", x.name);
        refuse(!x.spread.ordered() || x.inputs == 0, spread);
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
    let mut t = Table::new(&format!("bench-{}", r.id), ui(&format!("bench_{}", r.id)))
        .column("name", ui("bench_name"), Column::Link)
        .column("class", ui("bench_class"), Column::Badge)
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

/// The reports found in `dir`, each judged; the text of the page's data file, or none.
fn data(
    reg: &Registry,
    dir: &Path,
    commit: &str,
    now: i64,
) -> Result<(Vec<&'static str>, Option<String>), String> {
    let (mut found, mut wrong, mut benches) = (Vec::new(), Vec::new(), Map::new());
    for m in METHODS {
        let file = dir.join(format!("{}.json", m.id));
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let at = file.display();
        let r: Report = serde_json::from_str(&text).map_err(|e| format!("{at}: {e}"))?;
        let said = problems(&r, m, commit, now, reg.docs.bench_max_age_hours);
        wrong.extend(said.iter().map(|p| format!("{at}: {p}")));
        found.push(m.id);
        if said.is_empty() {
            let tables: Map<String, Value> = LANGS
                .iter()
                .map(|l| (l.to_string(), table(reg, &r, l)))
                .collect();
            let of = json!({"measured_at": r.measured_at, "runs": r.runs, "target": r.target,
                "standing": "diagnostic", "machine": r.machine, "tables": tables, "rows": r.rows});
            benches.insert(m.id.into(), of);
        }
    }
    if !wrong.is_empty() {
        return Err(format!("benchmarks:\n  {}", wrong.join("\n  ")));
    }
    let all = json!({"schema": "grand-finale.benchmarks/v1", "commit": commit, "benches": benches});
    let text = (!found.is_empty()).then(|| json_pretty(&all));
    Ok((found, text))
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
    let (found, text) = data(&reg, &root.join(dir), commit, now)?;
    place(&root.join(DATA), text).map_err(|e| format!("{DATA}: {e}"))?;
    Ok(if found.is_empty() {
        "benchmarks: no report, and the page says so".into()
    } else {
        format!("benchmarks: the reports of {}", found.join(" and "))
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
            assert_eq!(problems(&report(m), m, COMMIT, now(), 24), [""; 0]);
        }
        let said = |change: &dyn Fn(&mut Report)| {
            let mut r = report(&ENGINE);
            change(&mut r);
            problems(&r, &ENGINE, COMMIT, now(), 24).join("; ")
        };
        let cases: [(&dyn Fn(&mut Report), &str); 14] = [
            (&|r| r.schema = "x".into(), "its schema is 'x'"),
            (&|r| r.id = "rules".into(), "the report of 'rules'"),
            (&|r| r.commit = "f".into(), "another commit, f"),
            (&|r| r.clean = false, "changed after the commit"),
            (&|r| r.target = "wasm".into(), "its target is 'wasm'"),
            (&|r| r.runs = 1, "it took 1 samples, not 31"),
            (
                &|r| r.measured_at = "2027-01-03T11:59:59Z".into(),
                "older than 24 h",
            ),
            (
                &|r| r.measured_at = "2027-01-04T12:06:00Z".into(),
                "from the future",
            ),
            (&|r| r.measured_at = "yesterday".into(), "measured_at: "),
            (&|r| drop(r.rows.pop()), "each thing once"),
            (
                &|r| r.rows[0].budget_ms = 400,
                "no such budget, read 400 ms",
            ),
            (&|r| r.rows[0].class = "sign".into(), "no such budget, sign"),
            (&|r| r.rows[0].spread.max_ns = 0, "are no spread"),
            (&|r| r.rows[0].inputs = 0, "are no spread"),
        ];
        for (change, why) in cases {
            assert!(said(change).contains(why), "{why}: {}", said(change));
        }
    }

    #[test]
    fn the_page_gets_the_reports_there_are_and_nothing_when_there_is_none() {
        let reg = Registry::load(&root()).unwrap();
        let dir = std::env::temp_dir().join(format!("gf-benchmarks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let made = || data(&reg, &dir, COMMIT, now());
        assert_eq!(made().unwrap(), (vec![], None));
        report(&gf_bench::RULES).write(&dir).unwrap();
        let (found, text) = made().unwrap();
        assert_eq!(found, ["rules"], "one of the two is enough");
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
        assert_eq!(made().unwrap().0, ["operations", "rules"]);
        let e = data(&reg, &dir, "other", now()).unwrap_err();
        assert!(
            e.contains("operations.json: it measured another commit"),
            "{e}"
        );
        std::fs::write(dir.join("rules.json"), "{}").unwrap();
        assert!(made().unwrap_err().contains("rules.json: missing field"));

        let file = dir.join("page.json");
        place(&file, None).unwrap();
        place(&file, text).unwrap();
        assert!(file.exists());
        place(&file, None).unwrap();
        assert!(!file.exists(), "an older report is taken away");
        std::fs::remove_dir_all(dir).unwrap();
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
        assert!(run(&root, COMMIT).unwrap_err().contains("older than"));
        r.measured_at = gf_bench::Report::new(&ENGINE, vec![], &self::root())
            .unwrap()
            .measured_at;
        r.write(&target.join("bench")).unwrap();
        assert!(run(&root, COMMIT).unwrap().ends_with("of operations"));
        assert!(root.join(DATA).exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
