//! What nextest was asked to run (`cargo nextest list --message-format json`), so that a test it
//! never reached is `not_run`, not absent, and an ignored test is listed as skipped.
//!
//! nextest's JUnit holds only the tests that ran; the inventory is the denominator. Checked
//! against cargo-nextest 0.9.154 output in `fixtures/probe/list.json`.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::limits;
use crate::model::{Outcome, TestCase};

/// The adapter version of the inventory reader.
pub const ADAPTER: &str = "nextest-list/1";

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct List {
    rust_suites: BTreeMap<String, Suite>,
}

#[derive(Deserialize)]
struct Suite {
    testcases: BTreeMap<String, Listed>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Listed {
    ignored: bool,
    filter_match: FilterMatch,
}

#[derive(Deserialize)]
struct FilterMatch {
    status: String,
}

/// Why an inventory was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    Json(String),
    TooManyCases,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::Json(e) => write!(f, "not a nextest list: {e}"),
            Refusal::TooManyCases => write!(f, "more than {} test cases", limits::CASES),
        }
    }
}

/// Adds to `cases` every listed test the JUnit file does not hold: an ignored one as skipped, any
/// other as not run. Returns what did not add up: a test that ran but was never listed.
pub fn complete(cases: &mut Vec<TestCase>, list: &[u8]) -> Result<Vec<String>, Refusal> {
    if list.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(list.len()));
    }
    let list: List = serde_json::from_slice(list).map_err(|e| Refusal::Json(e.to_string()))?;
    let ran: BTreeSet<String> = cases.iter().map(|c| c.id.clone()).collect();
    let mut listed = BTreeSet::new();
    for (suite, s) in list.rust_suites {
        for (name, t) in s.testcases {
            if listed.len() >= limits::CASES {
                return Err(Refusal::TooManyCases);
            }
            let id = format!("nextest:{suite}::{name}");
            listed.insert(id.clone());
            if ran.contains(&id) {
                continue;
            }
            let (outcome, reason) = if t.ignored {
                (
                    Outcome::Skipped,
                    Some("ignored in the source (#[ignore])".to_string()),
                )
            } else if t.filter_match.status != "matches" {
                (
                    Outcome::Skipped,
                    Some("left out by the run's filter".to_string()),
                )
            } else {
                (
                    Outcome::NotRun,
                    Some("listed, and the run ended before it reported".to_string()),
                )
            };
            cases.push(TestCase {
                id,
                suite: limits::bounded(&suite, limits::NAME_BYTES),
                name: limits::bounded(&name, limits::NAME_BYTES),
                outcome,
                attempts: vec![],
                reason,
                diagnostic: None,
                defined_at: None,
                failed_at: None,
            });
        }
    }
    cases.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(ran
        .difference(&listed)
        .map(|id| format!("{id} ran but nextest did not list it"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(id: &str) -> TestCase {
        TestCase {
            id: id.into(),
            suite: "s".into(),
            name: "n".into(),
            outcome: Outcome::Passed,
            attempts: vec![],
            reason: None,
            diagnostic: None,
            defined_at: None,
            failed_at: None,
        }
    }

    #[test]
    fn the_probe_lists_its_ignored_test() {
        let junit = crate::junit::read(include_bytes!("../fixtures/probe/junit.xml")).unwrap();
        let mut cases = junit.cases;
        let problems = complete(&mut cases, include_bytes!("../fixtures/probe/list.json")).unwrap();
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(cases.len(), 5);
        let ignored = cases
            .iter()
            .find(|c| c.name == "tests::ignored_on_purpose")
            .unwrap();
        assert_eq!(ignored.outcome, Outcome::Skipped);
        assert_eq!(
            ignored.id,
            "nextest:gf-verify-probe::tests::ignored_on_purpose"
        );
    }

    #[test]
    fn a_listed_test_that_never_reported_is_not_run() {
        let list = br#"{"rust-suites":{"s":{"testcases":{
            "a":{"ignored":false,"filter-match":{"status":"matches"}},
            "b":{"ignored":false,"filter-match":{"status":"matches"}},
            "c":{"ignored":false,"filter-match":{"status":"mismatch"}}}}}}"#;
        let mut cases = vec![ran("nextest:s::a"), ran("nextest:t::z")];
        let problems = complete(&mut cases, list).unwrap();
        assert_eq!(
            problems,
            vec!["nextest:t::z ran but nextest did not list it".to_string()]
        );
        let outcomes: Vec<(&str, Outcome)> =
            cases.iter().map(|c| (c.id.as_str(), c.outcome)).collect();
        assert_eq!(
            outcomes,
            [
                ("nextest:s::a", Outcome::Passed),
                ("nextest:s::b", Outcome::NotRun),
                ("nextest:s::c", Outcome::Skipped),
                ("nextest:t::z", Outcome::Passed)
            ]
        );
    }

    #[test]
    fn what_is_not_a_list_is_refused() {
        assert!(matches!(
            complete(&mut vec![], b"{}"),
            Err(Refusal::Json(_))
        ));
        let big = vec![b' '; limits::INPUT_BYTES + 1];
        assert_eq!(
            complete(&mut vec![], &big),
            Err(Refusal::TooLarge(limits::INPUT_BYTES + 1))
        );
        let cases: Vec<String> = (0..=limits::CASES)
            .map(|i| format!(r#""{i}":{{"ignored":true,"filter-match":{{"status":"matches"}}}}"#))
            .collect();
        let list = format!(
            r#"{{"rust-suites":{{"s":{{"testcases":{{{}}}}}}}}}"#,
            cases.join(",")
        );
        assert_eq!(
            complete(&mut vec![], list.as_bytes()),
            Err(Refusal::TooManyCases)
        );
        for r in [
            Refusal::TooLarge(1),
            Refusal::Json("j".into()),
            Refusal::TooManyCases,
        ] {
            assert!(!r.to_string().is_empty());
        }
    }
}
