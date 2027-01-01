//! The Playwright JSON reporter (`reporter: [['json', { outputFile }]]`), read as untrusted data.
//!
//! Supported (adapter [`ADAPTER`]), checked against @playwright/test 1.66.0 output in
//! `fixtures/probe/playwright.json`: nested `suites` with `specs`, each spec's `tests` (one per
//! project) with `status` (`expected`, `unexpected`, `flaky`, `skipped`), `expectedStatus`,
//! `annotations` and `results` (one per attempt, with `status`, `duration`, `error.message` and
//! `errorLocation`). Every path is made relative to the repository; a path outside it is dropped.
//! ANSI colour codes are removed from messages; the rest is kept as text.

use serde::Deserialize;

use crate::limits;
use crate::model::{Attempt, Location, Outcome, TestCase};
use crate::paths;

/// The adapter version.
pub const ADAPTER: &str = "playwright-json/1";

#[derive(Deserialize)]
struct Export {
    config: Config,
    #[serde(default)]
    suites: Vec<Suite>,
    #[serde(default)]
    errors: Vec<Error>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    root_dir: String,
    version: String,
}

#[derive(Deserialize)]
struct Suite {
    title: String,
    #[serde(default)]
    specs: Vec<Spec>,
    #[serde(default)]
    suites: Vec<Suite>,
}

#[derive(Deserialize)]
struct Spec {
    title: String,
    file: String,
    line: u32,
    tests: Vec<Test>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Test {
    #[serde(default)]
    project_name: String,
    status: String,
    #[serde(default)]
    annotations: Vec<Annotation>,
    results: Vec<Run>,
}

#[derive(Deserialize)]
struct Annotation {
    #[serde(rename = "type")]
    kind: String,
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    status: String,
    duration: f64,
    error: Option<Error>,
    error_location: Option<ErrorLocation>,
}

#[derive(Deserialize)]
struct Error {
    message: Option<String>,
}

#[derive(Deserialize)]
struct ErrorLocation {
    file: String,
    line: u32,
}

/// What a Playwright JSON report holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub version: String,
    pub cases: Vec<TestCase>,
    /// Errors outside any test (a failed global setup, a config error), and what did not add up.
    pub problems: Vec<String>,
}

/// Why a report was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    Json(String),
    Root(String),
    TooManyCases,
    Status(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::Json(e) => write!(f, "not a Playwright JSON report: {e}"),
            Refusal::Root(r) => write!(
                f,
                "the report's test directory {r:?} is not under the repository"
            ),
            Refusal::TooManyCases => write!(f, "more than {} test cases", limits::CASES),
            Refusal::Status(s) => write!(f, "an unknown status {s:?}"),
        }
    }
}

/// `text` without ANSI escape sequences (CSI `ESC [ ... letter`) and without any other control
/// character than a newline and a tab, which a report refuses.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.clone().next() == Some('[') {
                chars.next();
                for d in chars.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if !c.is_control() || c == '\n' || c == '\t' {
            out.push(c);
        }
    }
    out
}

fn attempt(status: &str, duration: f64) -> Result<Attempt, Refusal> {
    let outcome = match status {
        "passed" => Outcome::Passed,
        "failed" => Outcome::Failed,
        "timedOut" | "interrupted" => Outcome::Errored,
        "skipped" => Outcome::Skipped,
        other => return Err(Refusal::Status(other.to_string())),
    };
    // Playwright gives milliseconds with a fraction; a negative or absent number is 0.
    Ok(Attempt {
        outcome,
        duration_ms: duration.max(0.0) as u64,
    })
}

struct Walk<'a> {
    repo_root: &'a str,
    test_dir: String,
    cases: Vec<TestCase>,
}

impl Walk<'_> {
    fn suite(&mut self, s: &Suite, titles: &[String]) -> Result<(), Refusal> {
        for spec in &s.specs {
            for t in &spec.tests {
                self.test(spec, t, titles)?;
            }
        }
        for child in &s.suites {
            let mut next = titles.to_vec();
            next.push(child.title.clone());
            self.suite(child, &next)?;
        }
        Ok(())
    }

    fn test(&mut self, spec: &Spec, t: &Test, titles: &[String]) -> Result<(), Refusal> {
        if self.cases.len() >= limits::CASES {
            return Err(Refusal::TooManyCases);
        }
        let file = paths::relative(&format!("{}/{}", self.test_dir, spec.file));
        let mut name: Vec<&str> = titles.iter().map(String::as_str).collect();
        name.push(&spec.title);
        let name = limits::bounded(&name.join(" › "), limits::NAME_BYTES);
        let suite = match (&file, t.project_name.as_str()) {
            (Some(f), "") => f.clone(),
            (Some(f), p) => format!("{f} [{p}]"),
            (None, _) => "(outside the repository)".into(),
        };
        let attempts = t
            .results
            .iter()
            .map(|r| attempt(&r.status, r.duration))
            .collect::<Result<Vec<_>, _>>()?;
        let skip_reason = t
            .annotations
            .iter()
            .find(|a| a.kind == "skip" || a.kind == "fixme")
            .map(|a| {
                a.description
                    .clone()
                    .unwrap_or_else(|| format!("marked {}", a.kind))
            });
        let outcome = match t.status.as_str() {
            // A result without one attempt is a claim, not a run.
            "expected" | "flaky" if attempts.is_empty() => Outcome::NotRun,
            "expected" => Outcome::Passed,
            "flaky" => Outcome::Flaky,
            "unexpected"
                if attempts
                    .last()
                    .is_some_and(|a| a.outcome == Outcome::Errored) =>
            {
                Outcome::Errored
            }
            "unexpected" => Outcome::Failed,
            "skipped" if t.results.is_empty() && skip_reason.is_none() => Outcome::NotRun,
            "skipped" => Outcome::Skipped,
            other => return Err(Refusal::Status(other.to_string())),
        };
        let failure = t.results.iter().find(|r| r.error.is_some());
        let diagnostic = failure
            .and_then(|r| r.error.as_ref()?.message.as_deref())
            .map(|m| limits::bounded(strip_ansi(m).trim(), limits::DIAGNOSTIC_BYTES));
        let failed_at = failure
            .and_then(|r| r.error_location.as_ref())
            .and_then(|l| {
                paths::under(&l.file, self.repo_root).map(|path| Location { path, line: l.line })
            });
        let reason = match outcome {
            Outcome::Skipped => skip_reason.or_else(|| Some("skipped by the producer".into())),
            Outcome::NotRun => Some("listed, and the run ended before it started".into()),
            _ => None,
        };
        self.cases.push(TestCase {
            id: format!("playwright:{suite}::{name}"),
            defined_at: file.map(|path| Location {
                path,
                line: spec.line,
            }),
            suite,
            name,
            outcome,
            attempts,
            reason,
            diagnostic: if outcome == Outcome::Passed {
                None
            } else {
                diagnostic
            },
            failed_at: if matches!(outcome, Outcome::Passed | Outcome::Skipped) {
                None
            } else {
                failed_at
            },
        });
        Ok(())
    }
}

/// Reads a Playwright JSON report of a run in the repository at `repo_root` (absolute, as the
/// producer saw it).
pub fn read(bytes: &[u8], repo_root: &str) -> Result<Read, Refusal> {
    if bytes.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(bytes.len()));
    }
    let export: Export = serde_json::from_slice(bytes).map_err(|e| Refusal::Json(e.to_string()))?;
    let test_dir = paths::under(&export.config.root_dir, repo_root)
        .ok_or(Refusal::Root(export.config.root_dir.clone()))?;
    let mut walk = Walk {
        repo_root,
        test_dir,
        cases: vec![],
    };
    for s in &export.suites {
        walk.suite(s, &[])?;
    }
    let mut problems: Vec<String> = export
        .errors
        .iter()
        .map(|e| {
            let m = e.message.as_deref().unwrap_or("an error without a message");
            limits::bounded(strip_ansi(m).trim(), limits::DIAGNOSTIC_BYTES)
        })
        .collect();
    walk.cases.sort_by(|a, b| a.id.cmp(&b.id));
    for pair in walk.cases.windows(2) {
        if pair[0].id == pair[1].id {
            problems.push(format!("{} appears more than once", pair[0].id));
        }
    }
    Ok(Read {
        version: export.config.version,
        cases: walk.cases,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE: &[u8] = include_bytes!("../fixtures/probe/playwright.json");

    fn case<'a>(r: &'a Read, name: &str) -> &'a TestCase {
        r.cases.iter().find(|c| c.name == name).unwrap()
    }

    #[test]
    fn the_probe_reads_as_playwright_wrote_it() {
        let r = read(PROBE, "/work/probe").unwrap();
        assert_eq!(
            (r.version.as_str(), r.cases.len(), r.problems.len()),
            ("1.66.0", 4, 0)
        );
        let pass = case(&r, "probe › passes");
        assert_eq!(pass.id, "playwright:e2e/probe.spec.mjs::probe › passes");
        assert_eq!(pass.outcome, Outcome::Passed);
        assert_eq!(
            pass.defined_at,
            Some(Location {
                path: "e2e/probe.spec.mjs".into(),
                line: 9
            })
        );
        let failed = case(&r, "probe › fails with markup");
        assert_eq!(
            (failed.outcome, failed.attempts.len()),
            (Outcome::Failed, 2)
        );
        let d = failed.diagnostic.as_deref().unwrap();
        assert!(
            d.contains("<script>alert(1)</script>") && !d.contains('\u{1b}'),
            "{d}"
        );
        assert_eq!(
            failed.failed_at,
            Some(Location {
                path: "e2e/probe.spec.mjs".into(),
                line: 14
            })
        );
        let flaky = case(&r, "probe › passes on the second attempt");
        let outcomes: Vec<Outcome> = flaky.attempts.iter().map(|a| a.outcome).collect();
        assert_eq!(
            (flaky.outcome, outcomes),
            (Outcome::Flaky, vec![Outcome::Failed, Outcome::Passed])
        );
        let skipped = case(&r, "probe › is skipped on purpose");
        assert_eq!(skipped.outcome, Outcome::Skipped);
        assert_eq!(
            skipped.reason.as_deref(),
            Some("the probe skips it on purpose")
        );
    }

    fn report(tests: serde_json::Value, errors: serde_json::Value) -> Vec<u8> {
        serde_json::json!({
            "config": {"rootDir": "/r/tests/e2e", "version": "1.66.0"},
            "suites": [{"title": "a.spec.mjs", "specs": [{"title": "t", "file": "a.spec.mjs", "line": 3, "tests": tests}],
                        "suites": [{"title": "inner", "specs": []}]}],
            "errors": errors
        })
        .to_string()
        .into_bytes()
    }

    fn test(
        status: &str,
        results: serde_json::Value,
        annotations: serde_json::Value,
    ) -> serde_json::Value {
        serde_json::json!([{ "projectName": "chromium", "status": status, "results": results, "annotations": annotations }])
    }

    #[test]
    fn every_status_has_its_outcome() {
        let one = |status: &str, results: serde_json::Value, ann: serde_json::Value| {
            read(
                &report(test(status, results, ann), serde_json::json!([])),
                "/r",
            )
            .unwrap()
            .cases
            .remove(0)
        };
        let timed = one(
            "unexpected",
            serde_json::json!([{"status": "timedOut", "duration": 30000.7, "error": {"message": "\u{1b}[31mTimeout\u{1b}[39m"}}]),
            serde_json::json!([]),
        );
        assert_eq!(
            (timed.outcome, timed.diagnostic.as_deref()),
            (Outcome::Errored, Some("Timeout"))
        );
        assert_eq!(timed.attempts[0].duration_ms, 30000);
        assert_eq!(timed.suite, "tests/e2e/a.spec.mjs [chromium]");
        let interrupted = one(
            "unexpected",
            serde_json::json!([{"status": "interrupted", "duration": -1.0}]),
            serde_json::json!([]),
        );
        assert_eq!(
            (interrupted.outcome, interrupted.attempts[0].duration_ms),
            (Outcome::Errored, 0)
        );
        let never = one("skipped", serde_json::json!([]), serde_json::json!([]));
        assert_eq!(never.outcome, Outcome::NotRun);
        let fixme = one(
            "skipped",
            serde_json::json!([]),
            serde_json::json!([{"type": "fixme"}]),
        );
        assert_eq!(
            (fixme.outcome, fixme.reason.as_deref()),
            (Outcome::Skipped, Some("marked fixme"))
        );
        let plain = one(
            "skipped",
            serde_json::json!([{"status": "skipped", "duration": 0}]),
            serde_json::json!([]),
        );
        assert_eq!(plain.reason.as_deref(), Some("skipped by the producer"));
        let outside = one(
            "unexpected",
            serde_json::json!([{"status": "failed", "duration": 1, "error": {}, "errorLocation": {"file": "/elsewhere/x.js", "line": 1}}]),
            serde_json::json!([]),
        );
        assert_eq!((outside.failed_at, outside.diagnostic), (None, None));
    }

    #[test]
    fn a_pass_without_an_attempt_never_ran() {
        for status in ["expected", "flaky"] {
            let none = test(status, serde_json::json!([]), serde_json::json!([]));
            let r = read(&report(none, serde_json::json!([])), "/r").unwrap();
            assert_eq!(r.cases[0].outcome, Outcome::NotRun, "{status}");
        }
    }

    #[test]
    fn errors_outside_tests_and_doubled_ids_are_named() {
        let tests = serde_json::json!([
            {"status": "expected", "results": [{"status": "passed", "duration": 1}]},
            {"status": "expected", "results": [{"status": "passed", "duration": 1}]}
        ]);
        let r = read(
            &report(
                tests,
                serde_json::json!([{"message": "global setup failed"}, {}]),
            ),
            "/r",
        )
        .unwrap();
        assert_eq!(
            r.problems,
            [
                "global setup failed",
                "an error without a message",
                "playwright:tests/e2e/a.spec.mjs::t appears more than once"
            ]
        );
    }

    #[test]
    fn what_cannot_be_read_is_refused() {
        assert!(matches!(read(b"{}", "/r"), Err(Refusal::Json(_))));
        assert_eq!(
            read(PROBE, "/elsewhere"),
            Err(Refusal::Root("/work/probe/e2e".into()))
        );
        let bad = report(
            test("odd", serde_json::json!([]), serde_json::json!([])),
            serde_json::json!([]),
        );
        assert_eq!(read(&bad, "/r"), Err(Refusal::Status("odd".into())));
        let bad = report(
            test(
                "expected",
                serde_json::json!([{"status": "odd", "duration": 1}]),
                serde_json::json!([]),
            ),
            serde_json::json!([]),
        );
        assert_eq!(read(&bad, "/r"), Err(Refusal::Status("odd".into())));
        let big = vec![b' '; limits::INPUT_BYTES + 1];
        assert_eq!(
            read(&big, "/r"),
            Err(Refusal::TooLarge(limits::INPUT_BYTES + 1))
        );
        let many: Vec<serde_json::Value> = (0..=limits::CASES)
            .map(|_| serde_json::json!({"status": "expected", "results": []}))
            .collect();
        let many = report(serde_json::Value::Array(many), serde_json::json!([]));
        assert_eq!(read(&many, "/r"), Err(Refusal::TooManyCases));
        let outside = br#"{"config":{"rootDir":"/r/x","version":"1"},"suites":[{"title":"s","specs":[{"title":"t","file":"../../y.js","line":1,"tests":[{"status":"expected","results":[]}]}]}]}"#;
        assert_eq!(
            read(outside, "/r").unwrap().cases[0].suite,
            "(outside the repository)"
        );
        for r in [
            Refusal::TooLarge(1),
            Refusal::Json("j".into()),
            Refusal::Root("r".into()),
            Refusal::TooManyCases,
            Refusal::Status("s".into()),
        ] {
            assert!(!r.to_string().is_empty());
        }
    }

    #[test]
    fn ansi_is_removed_and_a_lone_escape_dropped() {
        assert_eq!(
            strip_ansi("\u{1b}[2mdim\u{1b}[22m plain \u{1b}x"),
            "dim plain x"
        );
        assert_eq!(strip_ansi("\u{1b}[31"), "");
        assert_eq!(strip_ansi("a\r\n\u{7}b\tc"), "a\nb\tc");
    }
}
