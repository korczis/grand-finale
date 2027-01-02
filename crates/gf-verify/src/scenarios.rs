//! The replayed scenarios: `grand-finale check --json` and `grand-finale safety check --json`
//! (`grand-finale.scenario-check/v1`), one row per case, read as data.
//!
//! A scenario is evidence of its own kind: a declared sequence of synthetic events replayed
//! against its recorded expectation, never a unit test and never a real delivery.

use serde::Deserialize;

use crate::limits;
use crate::model::{Attempt, Location, Outcome, TestCase};
use crate::paths;

/// The adapter version.
pub const ADAPTER: &str = "scenario-check/1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    schema: String,
    set: String,
    cases: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    file: String,
    ok: bool,
    failures: Vec<String>,
}

/// Why a check result was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    Json(String),
    Schema(String),
    TooManyCases,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::Json(e) => write!(f, "not a scenario check result: {e}"),
            Refusal::Schema(s) => write!(f, "schema {s:?}, not grand-finale.scenario-check/v1"),
            Refusal::TooManyCases => write!(f, "more than {} cases", limits::CASES),
        }
    }
}

/// Reads one scenario check result into test cases with ids `gf-cli:<set>::<case id>`.
pub fn read(json: &[u8]) -> Result<Vec<TestCase>, Refusal> {
    if json.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(json.len()));
    }
    let check: Check = serde_json::from_slice(json).map_err(|e| Refusal::Json(e.to_string()))?;
    if check.schema != "grand-finale.scenario-check/v1" {
        return Err(Refusal::Schema(check.schema));
    }
    if check.cases.len() > limits::CASES {
        return Err(Refusal::TooManyCases);
    }
    let set = limits::bounded(&check.set, limits::NAME_BYTES);
    Ok(check
        .cases
        .into_iter()
        .map(|r| {
            let outcome = if r.ok {
                Outcome::Passed
            } else {
                Outcome::Failed
            };
            let said = r.failures.join("\n");
            TestCase {
                id: format!("gf-cli:{set}::{}", r.id),
                suite: set.clone(),
                name: limits::bounded(&r.id, limits::NAME_BYTES),
                outcome,
                attempts: vec![Attempt {
                    outcome,
                    duration_ms: 0,
                }],
                reason: None,
                diagnostic: (!r.ok).then(|| limits::bounded(&said, limits::DIAGNOSTIC_BYTES)),
                defined_at: paths::relative(&r.file).map(|path| Location { path, line: 1 }),
                failed_at: None,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_become_cases_with_their_file() {
        let json = serde_json::json!({
            "schema": "grand-finale.scenario-check/v1", "set": "scenarios",
            "cases": [
                {"id": "silent-release", "file": "fixtures/scenarios/silent-release.scenario.json", "ok": true, "failures": []},
                {"id": "bad", "file": "/tmp/x/bad.scenario.json", "ok": false, "failures": ["a", "b"]}
            ]
        });
        let cases = read(json.to_string().as_bytes()).unwrap();
        assert_eq!(cases[0].id, "gf-cli:scenarios::silent-release");
        assert_eq!(cases[0].outcome, Outcome::Passed);
        assert_eq!(
            cases[0].defined_at.as_ref().unwrap().path,
            "fixtures/scenarios/silent-release.scenario.json"
        );
        assert_eq!(
            (cases[1].outcome, cases[1].diagnostic.as_deref()),
            (Outcome::Failed, Some("a\nb"))
        );
        // An absolute path from the machine that ran it is never published.
        assert_eq!(cases[1].defined_at, None);
    }

    #[test]
    fn what_is_not_a_check_result_is_refused() {
        assert!(matches!(read(b"{}"), Err(Refusal::Json(_))));
        let other = br#"{"schema":"x","set":"s","cases":[]}"#;
        assert_eq!(read(other), Err(Refusal::Schema("x".into())));
        let big = vec![b' '; limits::INPUT_BYTES + 1];
        assert_eq!(read(&big), Err(Refusal::TooLarge(limits::INPUT_BYTES + 1)));
        let row = r#"{"id":"a","file":"f","ok":true,"failures":[]}"#;
        let many = format!(
            r#"{{"schema":"grand-finale.scenario-check/v1","set":"s","cases":[{}]}}"#,
            vec![row; limits::CASES + 1].join(",")
        );
        assert_eq!(read(many.as_bytes()), Err(Refusal::TooManyCases));
        for r in [
            Refusal::TooLarge(1),
            Refusal::Json("j".into()),
            Refusal::Schema("s".into()),
            Refusal::TooManyCases,
        ] {
            assert!(!r.to_string().is_empty());
        }
    }
}
