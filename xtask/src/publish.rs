//! `cargo xtask verify publish <site>`: puts the results of a passed report into the built and
//! tested site (ADR 0023). It replaces the texts of `data-fill` cells on the two verification pages
//! and the file `verification/report.json`, and nothing else: no row, id, link or script changes.
//!
//! It refuses a report that did not pass, is of a changed tree or of another commit than the site,
//! a cell it has no result for, and a result it has no cell for.

use crate::site::{check_key, verification_page, LANGS};
use gf_verify::judge::Judgement;
use gf_verify::model::{Completeness, EvidenceKind, Measurement, Outcome, ProducerRun, Report};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The file the page links to, below the site.
const DATA: &str = "verification/report.json";
/// Its schema; scripts/site-build.mjs writes the file with the state `not_collected`.
const SCHEMA: &str = "grand-finale.verification-summary/v1";

fn word(o: Outcome, cs: bool) -> &'static str {
    match (o, cs) {
        (Outcome::Passed, true) => "prošel",
        (Outcome::Passed, false) => "passed",
        (Outcome::Flaky, true) => "prošel až na další pokus",
        (Outcome::Flaky, false) => "passed on a retry",
        (Outcome::Skipped, true) => "přeskočen",
        (Outcome::Skipped, false) => "skipped",
        (Outcome::Failed | Outcome::Errored, true) => "selhal",
        (Outcome::Failed | Outcome::Errored, false) => "failed",
        (Outcome::NotRun, true) => "neproběhl",
        (Outcome::NotRun, false) => "did not run",
    }
}

fn share(name: &str, m: &Measurement, cs: bool) -> String {
    match m {
        Measurement::Measured { covered, total } => {
            let (of, point) = if cs { ("z", ',') } else { ("of", '.') };
            // Nothing to cover has no share.
            let Some(tenths) = (covered * 1000).checked_div(*total) else {
                return format!("{name} 0 {of} 0");
            };
            format!(
                "{name} {covered} {of} {total} ({}{point}{} %)",
                tenths / 10,
                tenths % 10
            )
        }
        Measurement::NotMeasured { .. } if cs => format!("{name} neměřeno"),
        Measurement::NotMeasured { .. } => format!("{name} not measured"),
    }
}

/// How many tests a cell names; the data file names them all.
const NAMED: usize = 5;

fn listed(r: &ProducerRun, outcome: Outcome) -> Vec<&str> {
    let all = r.tests.iter().filter(|t| t.outcome == outcome);
    all.map(|t| t.name.as_str()).collect()
}

/// The names of the tests that did not simply pass, in brackets, or nothing.
fn names(r: &ProducerRun, outcome: Outcome) -> String {
    let all = listed(r, outcome);
    match all.len() {
        0 => String::new(),
        n => {
            let more = if n > NAMED { "; …" } else { "" };
            format!(" ({}{more})", all[..n.min(NAMED)].join("; "))
        }
    }
}

/// What a producer found, in one line.
fn said(r: &ProducerRun, cs: bool) -> String {
    let count = |o: &[Outcome]| r.tests.iter().filter(|t| o.contains(&t.outcome)).count();
    match r.kind {
        EvidenceKind::Test | EvidenceKind::Scenario => {
            let (ok, again, left) = (
                count(&[Outcome::Passed]),
                count(&[Outcome::Flaky]),
                count(&[Outcome::Skipped]),
            );
            let (retried, skipped) = (names(r, Outcome::Flaky), names(r, Outcome::Skipped));
            if cs {
                format!(
                    "prošlo {ok}, až na další pokus {again}{retried}, přeskočeno {left}{skipped}"
                )
            } else {
                format!("{ok} passed, {again} passed on a retry{retried}, {left} skipped{skipped}")
            }
        }
        EvidenceKind::Coverage => r.coverage.as_ref().map_or_else(String::new, |c| {
            let names = if cs {
                ["řádky", "funkce", "oblasti", "větve"]
            } else {
                ["lines", "functions", "regions", "branches"]
            };
            let all = [&c.lines, &c.functions, &c.regions, &c.branches];
            let all = names.iter().zip(all).map(|(n, m)| share(n, m, cs));
            all.collect::<Vec<_>>().join("; ")
        }),
        EvidenceKind::Proof => {
            let open = r.proofs.iter().filter(|p| !p.gaps.is_empty()).count();
            let all = r.proofs.len();
            if cs {
                let have = if (2..=4).contains(&open) {
                    "mají"
                } else {
                    "má"
                };
                format!(
                    "přijato {all} vět, {open} z nich {have} zapsanou mezeru mezi modelem a kódem"
                )
            } else {
                format!("{all} theorems accepted, {open} of them with a recorded gap between the model and the code")
            }
        }
        EvidenceKind::Compile | EvidenceKind::Benchmark if cs => "prošlo".into(),
        EvidenceKind::Compile | EvidenceKind::Benchmark => "passed".into(),
    }
}

/// The outcome of a check a page names: a scenario by its file, a Rust test by its file's suite and
/// its function. None and more than one are both refused.
fn outcome(root: &Path, report: &Report, check: &str) -> Result<Outcome, String> {
    let tests = report.runs.iter().flat_map(|r| &r.tests);
    let found: Vec<Outcome> = if check.contains("::") {
        let (suite, whole, module, name) = crate::site::check_place(root, check)?;
        let here = |t: &str| t == suite || (!whole && t.starts_with(&suite));
        // In the file itself or in a module written inside it, such as `tests`; never in another file's.
        let file = check.split("::").next().unwrap_or(check);
        let text = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let ours = |full: &str| {
            let inner = match module.as_str() {
                "" => Some(full),
                m => full.strip_prefix(m).and_then(|r| r.strip_prefix("::")),
            };
            inner.is_some_and(|i| {
                let mut parts: Vec<&str> = i.split("::").collect();
                let last = parts.pop();
                let inside = |m: &&str| text.contains(&format!("mod {m} {{"));
                last == Some(name) && parts.iter().all(inside)
            })
        };
        tests
            .filter(|t| here(&t.suite) && ours(&t.name))
            .map(|t| t.outcome)
            .collect()
    } else {
        tests
            .filter(|t| t.defined_at.as_ref().is_some_and(|l| l.path == check))
            .map(|t| t.outcome)
            .collect()
    };
    match found.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("{check}: the report holds no such test")),
        many => Err(format!(
            "{check}: the report holds {} such tests",
            many.len()
        )),
    }
}

/// Every key of the page with its text, in one language.
fn values(
    report: &Report,
    digest: &str,
    checks: &BTreeMap<String, Outcome>,
    date: &str,
    cs: bool,
) -> BTreeMap<String, String> {
    let say = |c: &str, e: &str| if cs { c.to_string() } else { e.to_string() };
    let mut out = BTreeMap::from([
        (
            "verdict".into(),
            say(
                "Všechny povinné kontroly prošly",
                "Every mandatory check passed",
            ),
        ),
        ("commit".into(), report.source.sha.clone()),
        ("date".into(), date.to_string()),
        ("digest".into(), digest.to_string()),
        (
            "note".into(),
            say(
                "Výsledky patří přesně té verzi kódu, ze které je tenhle web.",
                "The results belong to exactly the version of the code this site is made from.",
            ),
        ),
    ]);
    for r in &report.runs {
        out.insert(format!("producer:{}", r.id), said(r, cs));
    }
    for (check, o) in checks {
        out.insert(format!("check:{}", check_key(check)), word(*o, cs).into());
    }
    out
}

const OPEN: &str = "<span data-fill=\"";

/// The page with every `data-fill` text replaced. Each cell needs a value and each value a cell.
fn fill(html: &str, values: &BTreeMap<String, String>) -> Result<String, String> {
    let mut out = String::with_capacity(html.len());
    let mut used = BTreeSet::new();
    let mut rest = html;
    while let Some(at) = rest.find(OPEN) {
        let (before, cell) = rest.split_at(at + OPEN.len());
        let (key, after) = cell.split_once("\">").ok_or("a cell without an end")?;
        let (_, after) = after
            .split_once("</span>")
            .ok_or_else(|| format!("{key}: a cell without an end"))?;
        let value = values
            .get(key)
            .ok_or_else(|| format!("{key}: the report has no result for this cell"))?;
        used.insert(key.to_string());
        let text = value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        out.push_str(&format!("{before}{key}\">{text}</span>"));
        rest = after;
    }
    out.push_str(rest);
    match values.keys().find(|k| !used.contains(*k)) {
        Some(k) => Err(format!("{k}: the page has no cell for this result")),
        None => Ok(out),
    }
}

/// Fills `site`, a tree the browser suite has walked, from a validated report and its judgement.
pub fn publish(
    root: &Path,
    site: &Path,
    report: &Report,
    judgement: &Judgement,
    digest: &str,
) -> Result<String, String> {
    if judgement.completeness != Completeness::Passed {
        return Err("only a report that passed is published".into());
    }
    if report.source.dirty {
        return Err("a report of a changed tree is not a report of its commit".into());
    }
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let built = read(&site.join("revision.txt"))?;
    if built.trim() != report.source.sha {
        return Err(format!(
            "the site is of {}, the report of {}",
            built.trim(),
            report.source.sha
        ));
    }
    let mut checks = BTreeMap::new();
    for check in crate::site::named_checks(root)? {
        checks.insert(check.clone(), outcome(root, report, &check)?);
    }
    let date = gf_model::time::format_instant(report.execution.ended_ms / 1000);
    let mut files = vec![];
    for lang in LANGS {
        let path = site.join(verification_page(lang)).join("index.html");
        let values = values(report, digest, &checks, &date, lang == "cs");
        let page = fill(&read(&path)?, &values).map_err(|e| format!("{}: {e}", path.display()))?;
        files.push((path, page));
    }
    let producers: Vec<Value> = report
        .runs
        .iter()
        .map(|r| json!({"id": r.id, "kind": r.kind, "producer": r.producer, "version": r.producer_version, "result": said(r, false),
                      "retried": listed(r, Outcome::Flaky), "skipped": listed(r, Outcome::Skipped)}))
        .collect();
    let named: Vec<Value> = checks
        .iter()
        .map(|(c, o)| json!({"check": c, "outcome": o}))
        .collect();
    let data = json!({"schema": SCHEMA, "state": "passed", "commit": report.source.sha,
                      "ended_at": date, "digest": digest, "producers": producers, "checks": named});
    files.push((site.join(DATA), crate::util::json_pretty(&data)));
    // Everything is known before the first file is written, so a refusal leaves the site as it was.
    for (path, text) in &files {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(format!(
        "verify: {} checks and {} producers published for {}",
        checks.len(),
        report.runs.len(),
        &report.source.sha[..7]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gf_verify::judge::judge;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    /// A passed report that holds every check the registries name, as the producers would write it.
    fn report() -> Report {
        let case = |id: &str, suite: &str, name: &str, outcome: &str, at: Option<&str>| {
            json!({"id": id, "suite": suite, "name": name, "outcome": outcome, "attempts": [],
                   "reason": null, "diagnostic": null, "failed_at": null,
                   "defined_at": at.map(|p| json!({"path": p, "line": 1}))})
        };
        let (mut rust, mut scenarios) = (vec![], vec![]);
        for check in crate::site::named_checks(&root()).unwrap() {
            match check.split_once("::") {
                Some((_, name)) => {
                    let (suite, whole, module, _) =
                        crate::site::check_place(&root(), &check).unwrap();
                    let suite = if whole { suite } else { format!("{suite}x") };
                    // An integration test stands in its file, a unit test in its module `tests`.
                    let inner = if check.contains("/src/") { "tests" } else { "" };
                    let name = [module.as_str(), inner, name]
                        .into_iter()
                        .filter(|p| !p.is_empty());
                    let name = name.collect::<Vec<_>>().join("::");
                    rust.push(case(
                        &format!("nextest:{suite}::{name}"),
                        &suite,
                        &name,
                        "passed",
                        None,
                    ));
                }
                None => scenarios.push(case(
                    &format!("gf-cli:{check}"),
                    "s",
                    "n",
                    "passed",
                    Some(&check),
                )),
            }
        }
        rust.push(case("nextest:z::flaky", "z", "flaky", "flaky", None));
        for n in 0..6 {
            let name = format!("left {n}");
            rust.push(case(
                &format!("nextest:z::{name}"),
                "z",
                &name,
                "skipped",
                None,
            ));
        }
        let run = |id: &str, kind: &str, tests: Vec<Value>, coverage: Value, proofs: Value| {
            json!({"id": id, "kind": kind, "producer": "p", "producer_version": "1", "adapter": "a/1",
                   "state": "complete", "exit_code": 0, "artifacts": [], "problems": [],
                   "tests": tests, "coverage": coverage, "proofs": proofs})
        };
        let some = |covered: u64, total: u64| json!({"state": "measured", "covered": covered, "total": total});
        let runs = [
            run("rust-tests", "test", rust, Value::Null, json!([])),
            run("scenarios", "scenario", scenarios, Value::Null, json!([])),
            run("msrv", "compile", vec![], Value::Null, json!([])),
            run(
                "rust-coverage",
                "coverage",
                vec![],
                json!({"scope": "s", "included": [], "excluded": [],
                "lines": some(2, 3), "functions": some(0, 0), "regions": some(1, 1),
                "branches": {"state": "not_measured", "because": "stable"}, "files": [
                    {"path": "crates/a/src/b.rs", "lines": some(2, 3), "functions": some(0, 0),
                     "regions": some(1, 1), "missed": [[3, 3]], "hit": [[1, 2]]}]}),
                json!([]),
            ),
            run(
                "proofs",
                "proof",
                vec![],
                Value::Null,
                json!([
                {"invariant": "INV-001", "theorem": "t", "state": "accepted", "gaps": ["a gap"]},
                {"invariant": "INV-002", "theorem": "u", "state": "accepted", "gaps": []}]),
            ),
        ];
        let expected: Vec<Value> = runs
            .iter()
            .map(|r| json!({"id": r["id"], "kind": r["kind"], "producer": "p", "mandatory": true}))
            .collect();
        let whole = json!({"schema": gf_verify::model::SCHEMA,
            "source": {"repository": "korczis/grand-finale", "sha": SHA, "reference": null,
                       "pull_request": null, "dirty": false, "workspace_digest": null},
            "execution": {"origin": "local", "ci": null, "platform": "t", "tools": {},
                          "started_ms": 0, "ended_ms": 1_000},
            "expected": expected, "runs": runs});
        serde_json::from_value(whole).unwrap()
    }

    /// A built site of two pages with a cell per key, in a folder of its own.
    fn site(name: &str, report: &Report) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("gf-publish-{name}-{}", std::process::id()));
        let keys = ["verdict", "commit", "date", "digest", "note"].map(String::from);
        let runs = report.runs.iter().map(|r| format!("producer:{}", r.id));
        let checks = crate::site::named_checks(&root()).unwrap();
        let checks = checks.iter().map(|c| format!("check:{}", check_key(c)));
        let cells: String = keys
            .into_iter()
            .chain(runs)
            .chain(checks)
            .map(|k| format!("<td><span data-fill=\"{k}\">open</span></td>\n"))
            .collect();
        for lang in LANGS {
            let at = dir.join(verification_page(lang));
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join("index.html"), format!("<main>{cells}</main>")).unwrap();
        }
        std::fs::create_dir_all(dir.join("verification")).unwrap();
        std::fs::write(dir.join(DATA), "{}").unwrap();
        std::fs::write(dir.join("revision.txt"), format!("{SHA}\n")).unwrap();
        dir
    }

    fn put(site: &Path, r: &Report) -> Result<String, String> {
        publish(&root(), site, r, &judge(r), "sha256:0")
    }

    #[test]
    fn a_passed_report_fills_every_cell_in_both_languages_and_the_data() {
        let r = report();
        let dir = site("whole", &r);
        assert!(put(&dir, &r).unwrap().ends_with("published for aaaaaaa"));
        let page = |lang| {
            std::fs::read_to_string(dir.join(verification_page(lang)).join("index.html")).unwrap()
        };
        let (cs, en) = (page("cs"), page("en"));
        assert!(!cs.contains(">open<") && !en.contains(">open<"));
        assert!(en.contains("lines 2 of 3 (66.6 %); functions 0 of 0; regions 1 of 1 (100.0 %); branches not measured"));
        assert!(cs.contains("řádky 2 z 3 (66,6 %)") && cs.contains("větve neměřeno"));
        assert!(en.contains(
            "1 passed on a retry (flaky), 6 skipped (left 0; left 1; left 2; left 3; left 4; …)"
        ));
        assert!(cs.contains("až na další pokus 1 (flaky), přeskočeno 6 (left 0;"));
        assert!(
            en.contains("2 theorems accepted, 1 of them")
                && cs.contains("přijato 2 vět, 1 z nich má")
        );
        assert!(en.contains("1970-01-01T00:00:01Z") && en.contains(SHA));
        let data: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(DATA)).unwrap()).unwrap();
        assert_eq!(
            (&data["state"], &data["commit"]),
            (&json!("passed"), &json!(SHA))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_command_reads_the_kept_report_and_fills_the_site() {
        let mut r = report();
        r.runs[4].proofs[1].gaps = vec!["another gap".into()];
        let dir = site("command", &r);
        let kept = serde_json::to_string(&r).unwrap();
        std::fs::write(dir.join("report.json"), kept).unwrap();
        let at = dir.to_str().unwrap();
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            crate::verify::main(&root(), &args)
        };
        run(&["publish", at, "--out", at]).unwrap();
        let cs = dir.join(verification_page("cs")).join("index.html");
        assert!(std::fs::read_to_string(cs)
            .unwrap()
            .contains("2 z nich mají"));
        assert!(run(&["publish", "--out", at])
            .unwrap_err()
            .contains("usage"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_is_not_a_pass_of_this_site_changes_nothing() {
        let r = report();
        let dir = site("refused", &r);
        let mut failed = r.clone();
        failed.runs[0].tests[0].outcome = Outcome::Failed;
        assert!(put(&dir, &failed).unwrap_err().contains("passed"));
        let mut dirty = r.clone();
        dirty.source.dirty = true;
        assert!(put(&dir, &dirty).unwrap_err().contains("changed tree"));
        let mut lost = r.clone();
        lost.runs[0].tests.remove(0);
        assert!(put(&dir, &lost).unwrap_err().contains("no such test"));
        let mut twice = r.clone();
        let again = twice.runs[0].tests[0].clone();
        twice.runs[0].tests.push(again);
        assert!(put(&dir, &twice).unwrap_err().contains("2 such tests"));
        let mut more = r.clone();
        more.runs[2].id = "stranger".into();
        more.expected[2].id = "stranger".into();
        assert!(put(&dir, &more)
            .unwrap_err()
            .contains("no result for this cell"));
        let mut extra = r.clone();
        extra.runs.push(extra.runs[2].clone());
        extra.runs[5].id = "extra".into();
        assert!(put(&dir, &extra)
            .unwrap_err()
            .contains("no cell for this result"));
        std::fs::write(dir.join("revision.txt"), "another").unwrap();
        assert!(put(&dir, &r)
            .unwrap_err()
            .contains("the site is of another"));
        assert_eq!(std::fs::read_to_string(dir.join(DATA)).unwrap(), "{}");
        let en = std::fs::read_to_string(dir.join(verification_page("en")).join("index.html"));
        assert!(en.unwrap().contains(">open<"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_outcome_has_words_and_a_text_cannot_become_markup() {
        let all = [
            Outcome::Passed,
            Outcome::Flaky,
            Outcome::Skipped,
            Outcome::Failed,
            Outcome::NotRun,
        ];
        let words: BTreeSet<&str> = all
            .iter()
            .flat_map(|o| [word(*o, true), word(*o, false)])
            .collect();
        assert_eq!(words.len(), 10);
        let one = BTreeMap::from([("k".to_string(), "<b>&".to_string())]);
        let cell = "<span data-fill=\"k\">x</span>";
        assert_eq!(
            fill(cell, &one).unwrap(),
            "<span data-fill=\"k\">&lt;b&gt;&amp;</span>"
        );
        assert!(fill("<span data-fill=\"k\">x", &one)
            .unwrap_err()
            .contains("without an end"));
        assert!(fill("<span data-fill=\"k", &one)
            .unwrap_err()
            .contains("without an end"));
        let odd = outcome(&root(), &report(), "xtask/src/a.rs::b").unwrap_err();
        assert!(odd.contains("no suite"), "{odd}");
        // A test of the same name in another file of the crate is another test.
        let mut r = report();
        let mut other = r.runs[0].tests[0].clone();
        other.suite = "gf-engine".into();
        other.name = "elsewhere::tests::store_is_append_only".into();
        r.runs[0].tests.push(other);
        let one = outcome(
            &root(),
            &r,
            "crates/gf-engine/src/adapters.rs::store_is_append_only",
        );
        assert_eq!(one, Ok(Outcome::Passed));
    }
}
