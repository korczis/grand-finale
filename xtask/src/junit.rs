//! Test results as JUnit XML: the format cargo-nextest writes (`[profile.ci.junit]` in
//! `.config/nextest.toml`). JUnit describes results, never coverage. Nextest's JUnit leaves out
//! the tests it did not run, so its test list (`cargo nextest list --message-format json`) says
//! which were skipped and which never ran.

use super::{Outcome, TestResult};

/// What one test-results file says.
#[derive(Debug, PartialEq)]
pub struct Read {
    pub tests: Vec<TestResult>,
    pub started_at: Option<String>,
    pub duration_seconds: Option<f64>,
}

/// A format the results of a test run arrive in.
pub trait TestResults {
    fn read(&self, text: &str) -> Result<Read, String>;
}

/// cargo-nextest's JUnit: `<testsuites>` of `<testsuite name="<binary id>">` of `<testcase>`.
/// A `<failure>` or `<error>` is a failure; each `<rerunFailure>`/`<rerunError>` an earlier
/// attempt; a `<flakyFailure>`/`<flakyError>` beside no failure a pass after a retry; a
/// `<skipped>` a skip.
pub struct NextestJunit;

const MESSAGE_MAX: usize = 300;

/// The first line of a message, cut to a length a summary can show.
fn first_line(s: &str) -> String {
    let line = s
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    if line.chars().count() > MESSAGE_MAX {
        let cut: String = line.chars().take(MESSAGE_MAX).collect();
        format!("{cut}…")
    } else {
        line.to_string()
    }
}

fn seconds(s: Option<&str>) -> Option<f64> {
    s.and_then(|t| t.parse::<f64>().ok())
        .filter(|t| t.is_finite() && *t >= 0.0)
}

impl TestResults for NextestJunit {
    fn read(&self, text: &str) -> Result<Read, String> {
        let doc = roxmltree::Document::parse(text).map_err(|e| format!("junit: {e}"))?;
        let root = doc.root_element();
        if root.tag_name().name() != "testsuites" {
            return Err(format!(
                "junit: the root element is <{}>, not <testsuites>",
                root.tag_name().name()
            ));
        }
        let mut tests = Vec::new();
        let suites = root.children().filter(|n| n.has_tag_name("testsuite"));
        for suite in suites {
            let binary = suite
                .attribute("name")
                .ok_or("junit: a <testsuite> without a name")?;
            let package = binary.split("::").next().unwrap_or(binary).to_string();
            for case in suite.children().filter(|n| n.has_tag_name("testcase")) {
                let name = case
                    .attribute("name")
                    .ok_or_else(|| format!("junit: a <testcase> of {binary} without a name"))?;
                let kids: Vec<_> = case.children().filter(|n| n.is_element()).collect();
                let tagged = |tags: &[&str]| -> Vec<roxmltree::Node> {
                    let named = |k: &roxmltree::Node| tags.iter().any(|t| k.has_tag_name(*t));
                    kids.iter().copied().filter(named).collect()
                };
                let failed = tagged(&["failure", "error"]).into_iter().next();
                let reruns = tagged(&["rerunFailure", "rerunError"]).len();
                let flaky = tagged(&["flakyFailure", "flakyError"]);
                let skipped = tagged(&["skipped"]).into_iter().next();
                let message = |n: &roxmltree::Node| {
                    let m = n
                        .attribute("message")
                        .map(String::from)
                        .or_else(|| n.text().map(String::from))
                        .unwrap_or_default();
                    Some(first_line(&m)).filter(|m| !m.is_empty())
                };
                let (outcome, retries, msg) = if let Some(f) = failed {
                    (Outcome::Failed, reruns as u32, message(&f))
                } else if let Some(first) = flaky.first() {
                    (
                        Outcome::PassedAfterRetry,
                        flaky.len() as u32,
                        message(first),
                    )
                } else if let Some(s) = skipped {
                    (Outcome::Skipped, 0, message(&s))
                } else {
                    (Outcome::Passed, 0, None)
                };
                tests.push(TestResult {
                    id: format!("{binary}::{name}"),
                    binary: binary.to_string(),
                    name: name.to_string(),
                    package: package.clone(),
                    file: None,
                    line: None,
                    outcome,
                    duration_seconds: seconds(case.attribute("time")),
                    retries,
                    message: msg,
                });
            }
        }
        tests.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Read {
            tests,
            started_at: root.attribute("timestamp").map(String::from),
            duration_seconds: seconds(root.attribute("time")),
        })
    }
}

/// One test as a test list names it.
#[derive(Debug, PartialEq)]
pub struct Listed {
    pub binary: String,
    pub name: String,
    pub package: String,
    /// Why the run left it out (`ignored`, a filter), or None when the run was to run it.
    pub left_out: Option<String>,
}

/// A format the list of a run's tests arrives in.
pub trait TestList {
    fn read(&self, text: &str) -> Result<Vec<Listed>, String>;
}

/// `cargo nextest list --message-format json`: `rust-suites` of `testcases`, each with a
/// `filter-match` saying whether the run was to run it and, when not, why.
pub struct NextestList;

impl TestList for NextestList {
    fn read(&self, text: &str) -> Result<Vec<Listed>, String> {
        let v: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("test list: {e}"))?;
        let suites = v["rust-suites"]
            .as_object()
            .ok_or("test list: no rust-suites")?;
        let mut out = Vec::new();
        for (binary, suite) in suites {
            let package = suite["package-name"]
                .as_str()
                .unwrap_or_else(|| binary.split("::").next().expect("one part"))
                .to_string();
            let cases = suite["testcases"]
                .as_object()
                .ok_or_else(|| format!("test list: {binary} has no testcases"))?;
            for (name, case) in cases {
                let filter = &case["filter-match"];
                // An ignored test the run was asked to run (`--run-ignored`) matches the filter.
                let left_out = (filter["status"] == "mismatch")
                    .then(|| filter["reason"].as_str().unwrap_or("filtered").to_string());
                out.push(Listed {
                    binary: binary.clone(),
                    name: name.clone(),
                    package: package.clone(),
                    left_out,
                });
            }
        }
        Ok(out)
    }
}

/// `tests` with every listed test the results lack: one the run left out is `skipped` with its
/// reason, one it was to run and has no result for is `not_run`.
pub fn complete(tests: &mut Vec<TestResult>, listed: Vec<Listed>) {
    let known: std::collections::BTreeSet<String> = tests.iter().map(|t| t.id.clone()).collect();
    for l in listed {
        let id = format!("{}::{}", l.binary, l.name);
        if known.contains(&id) {
            continue;
        }
        let (outcome, message) = match l.left_out {
            Some(reason) => (Outcome::Skipped, Some(reason)),
            None => (Outcome::NotRun, None),
        };
        tests.push(TestResult {
            id,
            binary: l.binary,
            name: l.name,
            package: l.package,
            file: None,
            line: None,
            outcome,
            duration_seconds: None,
            retries: 0,
            message,
        });
    }
    tests.sort_by(|a, b| a.id.cmp(&b.id));
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="6" failures="1" errors="1" timestamp="2026-12-19T04:00:00.000+00:00" time="1.5">
  <testsuite name="gf-engine::semantics" tests="4" disabled="0" errors="0" failures="1">
    <testcase name="passes" classname="gf-engine::semantics" time="0.010"/>
    <testcase name="fails" classname="gf-engine::semantics" time="0.020">
      <failure type="test failure" message="thread 'fails' panicked at semantics.rs:3:5">long output</failure>
      <rerunFailure type="test failure" message="first attempt"/>
    </testcase>
    <testcase name="flaky" classname="gf-engine::semantics" time="0.030">
      <flakyFailure type="test failure" message="flaked once"/>
    </testcase>
    <testcase name="ignored" classname="gf-engine::semantics">
      <skipped message="ignored: needs a network"/>
    </testcase>
  </testsuite>
  <testsuite name="gf-model" tests="2" disabled="0" errors="1" failures="0">
    <testcase name="time::tests::times_out" classname="gf-model" time="60.0">
      <error type="timeout"><![CDATA[

  test timed out after 60 s]]></error>
    </testcase>
    <testcase name="time::tests::bad_time" classname="gf-model" time="nan"/>
  </testsuite>
</testsuites>"#;

    fn read(text: &str) -> Result<Read, String> {
        NextestJunit.read(text)
    }

    fn of<'a>(r: &'a Read, id: &str) -> &'a TestResult {
        r.tests.iter().find(|t| t.id == id).expect(id)
    }

    #[test]
    fn every_outcome_of_a_nextest_run_is_read() {
        let r = read(RUN).unwrap();
        assert_eq!(r.tests.len(), 6);
        assert_eq!(
            r.started_at.as_deref(),
            Some("2026-12-19T04:00:00.000+00:00")
        );
        assert_eq!(r.duration_seconds, Some(1.5));
        let pass = of(&r, "gf-engine::semantics::passes");
        assert_eq!(pass.outcome, Outcome::Passed);
        assert_eq!(pass.duration_seconds, Some(0.01));
        assert_eq!(pass.package, "gf-engine");
        assert_eq!(pass.message, None);
        let fail = of(&r, "gf-engine::semantics::fails");
        assert_eq!(fail.outcome, Outcome::Failed);
        assert_eq!(fail.retries, 1);
        assert_eq!(
            fail.message.as_deref(),
            Some("thread 'fails' panicked at semantics.rs:3:5")
        );
        let flaky = of(&r, "gf-engine::semantics::flaky");
        assert_eq!(flaky.outcome, Outcome::PassedAfterRetry);
        assert_eq!(flaky.retries, 1);
        assert_eq!(flaky.message.as_deref(), Some("flaked once"));
        let skip = of(&r, "gf-engine::semantics::ignored");
        assert_eq!(skip.outcome, Outcome::Skipped);
        assert_eq!(skip.message.as_deref(), Some("ignored: needs a network"));
        assert_eq!(skip.duration_seconds, None);
        let timeout = of(&r, "gf-model::time::tests::times_out");
        assert_eq!(timeout.outcome, Outcome::Failed);
        assert_eq!(
            timeout.message.as_deref(),
            Some("test timed out after 60 s")
        );
        assert_eq!(timeout.binary, "gf-model");
        assert_eq!(
            of(&r, "gf-model::time::tests::bad_time").duration_seconds,
            None
        );
    }

    #[test]
    fn a_long_message_is_cut_and_an_empty_one_is_none() {
        let long = "x".repeat(400);
        let text = format!(
            r#"<testsuites><testsuite name="a"><testcase name="t"><failure message="{long}"/></testcase><testcase name="u"><failure/></testcase></testsuite></testsuites>"#
        );
        let r = read(&text).unwrap();
        let m = r.tests[0].message.clone().unwrap();
        assert_eq!(m.chars().count(), MESSAGE_MAX + 1);
        assert!(m.ends_with('…'));
        assert_eq!(r.tests[1].message, None);
        assert_eq!(r.started_at, None);
    }

    #[test]
    fn a_file_that_is_no_nextest_junit_is_refused() {
        assert!(read("not xml").unwrap_err().starts_with("junit: "));
        assert_eq!(
            read("<coverage/>").unwrap_err(),
            "junit: the root element is <coverage>, not <testsuites>"
        );
        assert_eq!(
            read("<testsuites><testsuite/></testsuites>").unwrap_err(),
            "junit: a <testsuite> without a name"
        );
        assert_eq!(
            read(r#"<testsuites><testsuite name="a"><testcase/></testsuite></testsuites>"#)
                .unwrap_err(),
            "junit: a <testcase> of a without a name"
        );
    }

    const LIST: &str = r#"{"rust-suites": {
      "gf-engine::semantics": {"package-name": "gf-engine", "testcases": {
        "passes": {"ignored": false, "filter-match": {"status": "matches"}},
        "ignored_one": {"ignored": true, "filter-match": {"status": "mismatch", "reason": "ignored"}},
        "never_reported": {"ignored": false, "filter-match": {"status": "matches"}}
      }},
      "xtask::bin/xtask": {"testcases": {
        "filtered": {"ignored": false, "filter-match": {"status": "mismatch"}},
        "ignored_but_run": {"ignored": true, "filter-match": {"status": "matches"}}
      }}
    }}"#;

    #[test]
    fn the_list_says_what_the_junit_leaves_out() {
        let mut tests = read(RUN).unwrap().tests;
        let listed = NextestList.read(LIST).unwrap();
        assert_eq!(listed.len(), 5);
        assert_eq!(listed[3].package, "xtask");
        complete(&mut tests, listed);
        let r = Read {
            tests,
            started_at: None,
            duration_seconds: None,
        };
        let skipped = of(&r, "gf-engine::semantics::ignored_one");
        assert_eq!(skipped.outcome, Outcome::Skipped);
        assert_eq!(skipped.message.as_deref(), Some("ignored"));
        assert_eq!(skipped.package, "gf-engine");
        assert_eq!(
            of(&r, "gf-engine::semantics::never_reported").outcome,
            Outcome::NotRun
        );
        assert_eq!(
            of(&r, "xtask::bin/xtask::filtered").message.as_deref(),
            Some("filtered")
        );
        assert_eq!(
            of(&r, "xtask::bin/xtask::ignored_but_run").outcome,
            Outcome::NotRun
        );
        // A listed test with a result keeps its result.
        assert_eq!(
            of(&r, "gf-engine::semantics::passes").outcome,
            Outcome::Passed
        );
        assert_eq!(r.tests.len(), 10);
        assert!(r.tests.windows(2).all(|w| w[0].id < w[1].id));
    }

    #[test]
    fn a_broken_list_is_refused() {
        assert!(NextestList
            .read("[")
            .unwrap_err()
            .starts_with("test list: "));
        assert_eq!(
            NextestList.read("{}").unwrap_err(),
            "test list: no rust-suites"
        );
        assert_eq!(
            NextestList
                .read(r#"{"rust-suites": {"a": {}}}"#)
                .unwrap_err(),
            "test list: a has no testcases"
        );
    }

    #[test]
    fn an_empty_run_has_no_tests() {
        let r = read("<testsuites/>").unwrap();
        assert!(r.tests.is_empty());
    }
}
