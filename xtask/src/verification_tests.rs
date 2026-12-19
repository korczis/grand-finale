//! The report end to end: every outcome, a missing report, a revision mismatch, the command line
//! and the words GitHub shows.

use super::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

const SHA: &str = "1cf574d5cd021935b8f967a43e032f89dad4b962";
const HEAD: &str = "efc0cbad0000000000000000000000000000beef";
const NOW: i64 = 1_797_652_800; // 2026-12-19T04:00:00Z

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// A run with one test of every outcome a JUnit file can carry, and one nobody can find.
const JUNIT: &str = r#"<testsuites timestamp="2026-12-19T04:00:00Z" time="2.5">
  <testsuite name="gf-engine::semantics">
    <testcase name="no_release_without_the_full_path" time="0.5"/>
    <testcase name="every_fixture_scenario_meets_its_expectation" time="1.0">
      <failure message="scenario x: expected paused"/>
    </testcase>
    <testcase name="no_such_test_anywhere" time="0.1">
      <flakyFailure message="flaked"/>
    </testcase>
  </testsuite>
  <testsuite name="gf-model">
    <testcase name="time::tests::skipped_one"><skipped message="ignored"/></testcase>
  </testsuite>
</testsuites>"#;

const COBERTURA: &str = r#"<coverage><sources><source>/nowhere</source></sources><packages><package><classes>
  <class filename="crates/gf-engine/src/eval.rs"><lines>
    <line number="1" hits="2"/><line number="2" hits="0"/>
  </lines></class>
</classes></package></packages></coverage>"#;

fn llvm(root: &Path) -> String {
    format!(
        r#"{{"type":"llvm.coverage.json.export","data":[{{"files":[{{"filename":"{}/crates/gf-engine/src/eval.rs","summary":{{"lines":{{"count":2,"covered":1}},"regions":{{"count":4,"covered":3}},"functions":{{"count":1,"covered":1}},"branches":{{"count":0,"covered":0}}}}}}]}}]}}"#,
        root.display()
    )
}

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: BTreeMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |k| map.get(k).cloned()
}

fn actions() -> Vec<(&'static str, &'static str)> {
    vec![
        ("GITHUB_SHA", SHA),
        ("GITHUB_RUN_ID", "42"),
        ("GITHUB_RUN_ATTEMPT", "2"),
        ("GITHUB_WORKFLOW", "ci"),
        ("GITHUB_SERVER_URL", "https://github.com"),
        ("GITHUB_REPOSITORY", "korczis/grand-finale"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_REF", "refs/pull/7/merge"),
        ("GF_TOOLCHAIN", "rustc 1.98.1"),
        ("GF_TARGET", "x86_64-unknown-linux-gnu"),
        ("RUNNER_OS", "Linux"),
        ("GF_FEATURES", "default"),
        ("GF_CARGO_PROFILE", "test"),
        ("GF_NEXTEST_PROFILE", "ci"),
        ("GF_TEST_SELECTION", "--workspace"),
        ("GF_TEST_RUNNER", "cargo-nextest 0.9"),
        ("GF_COVERAGE_TOOL", "cargo-llvm-cov 0.9"),
    ]
}

fn pull_request() -> Value {
    serde_json::json!({"pull_request": {"number": 7, "head": {"sha": HEAD}, "base": {"sha": "b".repeat(40)}}})
}

/// The run's test list: one test JUnit left out because it is ignored, one it never reported.
const LIST: &str = r#"{"rust-suites": {"gf-engine::semantics": {"package-name": "gf-engine", "testcases": {
  "no_release_without_the_full_path": {"filter-match": {"status": "matches"}},
  "a_stand_down_at_any_hour_before_the_hold_ends_prevents_the_release": {"filter-match": {"status": "mismatch", "reason": "ignored"}},
  "a_refused_stand_down_is_named_once_at_any_hour_and_moves_nothing": {"filter-match": {"status": "matches"}}
}}}}"#;

fn full() -> Inputs {
    Inputs {
        junit: Some(JUNIT.into()),
        test_list: Some(LIST.into()),
        cobertura: Some(COBERTURA.into()),
        llvm_json: Some(llvm(&repo())),
        doctests: Some("success".into()),
    }
}

fn report(inputs: &Inputs) -> Report {
    let env = env_of(&actions());
    let ctx = context(&env, Some(&pull_request()), None, NOW).unwrap();
    build(&repo(), ctx, inputs).unwrap()
}

fn test<'a>(r: &'a Report, id: &str) -> &'a TestResult {
    r.tests.iter().find(|t| t.id == id).expect(id)
}

fn state(r: &Report, id: &str) -> (PartState, String) {
    let p = r.completeness.parts.iter().find(|p| p.id == id).unwrap();
    (p.state, p.reason.clone())
}

#[test]
fn outcomes_combine_by_precedence() {
    use Outcome::*;
    assert_eq!(Outcome::combine([]), NotRun);
    assert_eq!(Outcome::combine([Passed, Failed, Missing]), Failed);
    assert_eq!(Outcome::combine([Passed, Missing]), Missing);
    assert_eq!(Outcome::combine([Passed, NotRun]), NotRun);
    assert_eq!(
        Outcome::combine([Passed, PassedAfterRetry]),
        PassedAfterRetry
    );
    assert_eq!(Outcome::combine([Passed, Skipped]), Passed);
    assert_eq!(Outcome::combine([Skipped, Skipped]), Skipped);
    let codes: Vec<&str> = [Failed, Missing, NotRun, PassedAfterRetry, Skipped, Passed]
        .iter()
        .map(|o| o.code())
        .collect();
    assert_eq!(
        codes,
        [
            "failed",
            "missing",
            "not_run",
            "passed_after_retry",
            "skipped",
            "passed"
        ]
    );
    // The codes are the serialized names.
    assert_eq!(
        serde_json::to_value(PassedAfterRetry).unwrap(),
        "passed_after_retry"
    );
}

#[test]
fn a_step_outcome_is_read_and_an_unknown_one_is_missing() {
    use Outcome::*;
    assert_eq!(Outcome::from_step(Some("success")), Passed);
    assert_eq!(Outcome::from_step(Some("failure")), Failed);
    assert_eq!(Outcome::from_step(Some("cancelled")), NotRun);
    assert_eq!(Outcome::from_step(Some("skipped")), NotRun);
    assert_eq!(Outcome::from_step(Some("")), Missing);
    assert_eq!(Outcome::from_step(None), Missing);
}

#[test]
fn the_context_of_a_pull_request_names_both_commits() {
    let env = env_of(&actions());
    let c = context(&env, Some(&pull_request()), None, NOW).unwrap();
    assert_eq!(c.revision.tested_sha, SHA);
    assert_eq!(c.revision.head_sha.as_deref(), Some(HEAD));
    assert_eq!(c.revision.base_sha, Some("b".repeat(40)));
    assert_eq!(c.revision.pull_request, Some(7));
    assert_eq!(c.revision.git_ref.as_deref(), Some("refs/pull/7/merge"));
    assert_eq!(
        c.run.url.as_deref(),
        Some("https://github.com/korczis/grand-finale/actions/runs/42")
    );
    assert_eq!(c.run.attempt, Some(2));
    assert_eq!(c.run.generated_at, "2026-12-19T04:00:00Z");
    assert_eq!(c.environment.toolchain.as_deref(), Some("rustc 1.98.1"));
    assert_eq!(
        c.environment.coverage_tool.as_deref(),
        Some("cargo-llvm-cov 0.9")
    );
}

#[test]
fn the_context_of_a_push_or_a_local_run() {
    let env = env_of(&actions());
    let push = serde_json::json!({"before": "c".repeat(40)});
    let c = context(&env, Some(&push), None, NOW).unwrap();
    assert_eq!(c.revision.head_sha.as_deref(), Some(SHA));
    assert_eq!(c.revision.base_sha, Some("c".repeat(40)));
    assert_eq!(c.revision.pull_request, None);
    let none = env_of(&[]);
    let local = context(&none, None, Some(HEAD), NOW).unwrap();
    assert_eq!(local.revision.tested_sha, HEAD);
    assert_eq!(local.run.id, None);
    assert_eq!(local.run.url, None);
    assert_eq!(local.revision.base_sha, None);
    assert_eq!(
        context(&none, None, None, NOW).err().unwrap(),
        "no tested revision: pass --sha or set GITHUB_SHA"
    );
    assert_eq!(
        context(&none, None, Some("HEAD"), NOW).err().unwrap(),
        "'HEAD' is not a 40-character commit id"
    );
    assert!(!is_sha(&SHA.to_uppercase()));
}

#[test]
fn a_full_run_has_every_outcome_coverage_and_links() {
    let r = report(&full());
    assert_eq!(r.schema, SCHEMA);
    assert_eq!(r.run.started_at.as_deref(), Some("2026-12-19T04:00:00Z"));
    assert_eq!(r.summary.duration_seconds, Some(2.5));
    let pass = test(&r, "gf-engine::semantics::no_release_without_the_full_path");
    assert_eq!(pass.outcome, Outcome::Passed);
    assert_eq!(
        pass.file.as_deref(),
        Some("crates/gf-engine/tests/semantics.rs")
    );
    assert!(pass.line.is_some());
    let fail = test(
        &r,
        "gf-engine::semantics::every_fixture_scenario_meets_its_expectation",
    );
    assert_eq!(fail.outcome, Outcome::Failed);
    let flaky = test(&r, "gf-engine::semantics::no_such_test_anywhere");
    assert_eq!(flaky.outcome, Outcome::PassedAfterRetry);
    assert_eq!(flaky.file, None);
    assert_eq!(
        test(&r, "gf-model::time::tests::skipped_one").outcome,
        Outcome::Skipped
    );
    assert_eq!(
        r.completeness.unresolved_results,
        [
            "gf-engine::semantics::no_such_test_anywhere",
            "gf-model::time::tests::skipped_one"
        ]
    );
    assert_eq!(
        r.summary.counts,
        Counts {
            total: 6,
            passed: 1,
            failed: 1,
            passed_after_retry: 1,
            skipped: 2,
            not_run: 1
        }
    );
    let ignored =
        "gf-engine::semantics::a_stand_down_at_any_hour_before_the_hold_ends_prevents_the_release";
    assert_eq!(test(&r, ignored).outcome, Outcome::Skipped);
    assert_eq!(test(&r, ignored).message.as_deref(), Some("ignored"));
    assert!(test(&r, ignored).file.is_some());
    let never =
        "gf-engine::semantics::a_refused_stand_down_is_named_once_at_any_hour_and_moves_nothing";
    assert_eq!(test(&r, never).outcome, Outcome::NotRun);
    assert_eq!(state(&r, "skips").0, PartState::Measured);
    assert_eq!(r.summary.outcome, Outcome::Failed);
    assert_eq!(r.summary.doctests, Outcome::Passed);
    assert_eq!(
        r.summary.lines,
        Some(Ratio {
            covered: 1,
            measured: 2
        })
    );
    assert_eq!(
        r.summary.regions,
        Some(Ratio {
            covered: 3,
            measured: 4
        })
    );
    assert_eq!(
        r.summary.functions,
        Some(Ratio {
            covered: 1,
            measured: 1
        })
    );
    assert_eq!(r.summary.branches, None, "not measured is never 100 %");
    assert_eq!(r.coverage.formats, ["cobertura", "llvm-json"]);
    assert_eq!(state(&r, "tests").0, PartState::Measured);
    assert_eq!(state(&r, "doctests").0, PartState::Measured);
    assert_eq!(state(&r, "lines").0, PartState::Measured);
    assert_eq!(
        state(&r, "branches"),
        (PartState::NotMeasured, "not_instrumented_on_stable".into())
    );
    assert_eq!(
        state(&r, "browser"),
        (PartState::NotMeasured, "native_is_not_browser".into())
    );
    assert_eq!(
        state(&r, "proofs"),
        (
            PartState::NotMeasured,
            "proofs_are_their_own_workflow".into()
        )
    );
    let rule = r
        .links
        .rules
        .iter()
        .find(|l| l.id == "deliberate-confirmation")
        .unwrap();
    assert_eq!(rule.declared[0].outcome, Outcome::Passed);
    assert_eq!(rule.outcome, Outcome::Failed);
    assert!(!r.completeness.unmatched_declared.is_empty());
    assert!(problems(&r).is_empty(), "{:?}", problems(&r));
}

#[test]
fn a_passing_run_passes_and_a_retry_or_a_skip_is_said() {
    let only = |junit: &str, doctests: &str| {
        report(&Inputs {
            junit: Some(junit.into()),
            test_list: None,
            cobertura: None,
            llvm_json: None,
            doctests: Some(doctests.into()),
        })
    };
    let pass = r#"<testsuites><testsuite name="gf-model"><testcase name="a"/><testcase name="b"><skipped/></testcase></testsuite></testsuites>"#;
    assert_eq!(only(pass, "success").summary.outcome, Outcome::Passed);
    let retry = r#"<testsuites><testsuite name="gf-model"><testcase name="a"><flakyFailure/></testcase></testsuite></testsuites>"#;
    assert_eq!(
        only(retry, "success").summary.outcome,
        Outcome::PassedAfterRetry
    );
    // A failed doctest step fails the run; a skipped one leaves it incomplete.
    assert_eq!(only(pass, "failure").summary.outcome, Outcome::Failed);
    let skipped = only(pass, "skipped");
    assert_eq!(skipped.summary.outcome, Outcome::Missing);
    assert_eq!(
        state(&skipped, "doctests"),
        (PartState::NotMeasured, "step_not_run".into())
    );
    // No coverage file: every coverage metric is missing, not zero and not full.
    assert_eq!(
        state(&skipped, "lines"),
        (PartState::Missing, "file_missing".into())
    );
    assert!(skipped.coverage.formats.is_empty());
}

#[test]
fn a_missing_report_is_missing_never_a_pass() {
    let r = report(&Inputs {
        junit: None,
        test_list: None,
        cobertura: None,
        llvm_json: None,
        doctests: None,
    });
    assert_eq!(r.summary.outcome, Outcome::Missing);
    assert_eq!(r.summary.counts.total, 0);
    assert_eq!(r.summary.doctests, Outcome::Missing);
    assert_eq!(r.summary.lines, None);
    assert_eq!(
        state(&r, "tests"),
        (PartState::Missing, "file_missing".into())
    );
    assert_eq!(
        state(&r, "doctests"),
        (PartState::Missing, "step_outcome_missing".into())
    );
    assert!(r
        .links
        .rules
        .iter()
        .flat_map(|l| &l.declared)
        .all(|d| d.outcome == Outcome::Missing));
    // A report with no test in it is no pass either.
    let empty = report(&Inputs {
        junit: Some("<testsuites/>".into()),
        test_list: None,
        cobertura: Some(COBERTURA.into()),
        llvm_json: None,
        doctests: Some("success".into()),
    });
    assert_eq!(empty.summary.outcome, Outcome::Missing);
    assert_eq!(
        state(&empty, "tests"),
        (PartState::Missing, "no_tests_in_report".into())
    );
    assert_eq!(
        state(&empty, "regions"),
        (PartState::NotMeasured, "llvm_json_missing".into())
    );
    assert_eq!(state(&empty, "lines").0, PartState::Measured);
    assert_eq!(
        state(&empty, "skips"),
        (PartState::Missing, "test_list_missing".into())
    );
    assert_eq!(
        state(&r, "skips"),
        (PartState::Missing, "file_missing".into())
    );
}

#[test]
fn a_broken_input_is_refused() {
    let env = env_of(&actions());
    let ctx = || context(&env, None, None, NOW).unwrap();
    let broken = |junit: Option<&str>, cobertura: Option<&str>| Inputs {
        junit: junit.map(String::from),
        test_list: None,
        cobertura: cobertura.map(String::from),
        llvm_json: None,
        doctests: None,
    };
    assert!(build(&repo(), ctx(), &broken(Some("<"), None)).is_err());
    let mut bad_list = broken(Some(JUNIT), None);
    bad_list.test_list = Some("[".into());
    assert!(build(&repo(), ctx(), &bad_list)
        .unwrap_err()
        .starts_with("test list: "));
    assert!(build(&repo(), ctx(), &broken(None, Some("<"))).is_err());
    let nowhere = std::env::temp_dir().join("gf-verification-no-workspace");
    assert!(build(&nowhere, ctx(), &broken(None, None)).is_err());
}

#[test]
fn a_revision_mismatch_is_refused() {
    let r = report(&full());
    assert_eq!(attach(&r, SHA), Ok(()));
    assert_eq!(
        attach(&r, HEAD).unwrap_err(),
        format!("revision mismatch: the report tested {SHA} and this build is {HEAD}")
    );
}

#[test]
fn a_report_that_contradicts_itself_is_refused() {
    let good = report(&full());
    let text = serde_json::to_string(&good).unwrap();
    assert_eq!(read(&text).unwrap(), good);
    assert!(read("{}").unwrap_err().starts_with("report: "));
    let mut bad = good.clone();
    bad.schema = "other/v9".into();
    bad.revision.tested_sha = "main".into();
    bad.summary.counts.passed += 1;
    bad.summary.outcome = Outcome::Passed;
    bad.summary.lines = Some(Ratio {
        covered: 3,
        measured: 2,
    });
    let p = problems(&bad);
    assert_eq!(p.len(), 5, "{p:?}");
    assert!(read(&serde_json::to_string(&bad).unwrap())
        .unwrap_err()
        .contains("schema 'other/v9'"));
    let mut empty = good;
    empty.coverage.files[0].regions = Some(Ratio {
        covered: 0,
        measured: 0,
    });
    assert_eq!(
        problems(&empty),
        ["a coverage ratio is empty or above 100 %"]
    );
}

#[test]
fn ratios_never_read_nothing_as_everything() {
    assert_eq!(Ratio::of(0, 0), None);
    assert_eq!(Ratio::of(1, 4).unwrap().percent(), 25.0);
    let a = Ratio::of(1, 2);
    assert_eq!(Ratio::add(a, None), a);
    assert_eq!(Ratio::add(None, a), a);
    assert_eq!(Ratio::add(None, None), None);
    assert_eq!(Ratio::add(a, a), Ratio::of(2, 4));
}

#[test]
fn the_schema_names_the_report_and_its_outcomes() {
    let s: Value = serde_json::from_str(&schema()).unwrap();
    assert_eq!(s["title"], "Grand Finale verification report");
    assert!(schema().contains("passed_after_retry"));
    let committed = std::fs::read_to_string(repo().join(SCHEMA_FILE)).unwrap();
    assert_eq!(committed, schema(), "run `cargo xtask gen`");
}

#[test]
fn links_are_pinned_to_the_tested_commit() {
    assert_eq!(
        blob("https://g/r", SHA, "a/b.rs", Some(7)),
        format!("https://g/r/blob/{SHA}/a/b.rs#L7")
    );
    assert_eq!(
        blob("https://g/r", SHA, "a/b.rs", None),
        format!("https://g/r/blob/{SHA}/a/b.rs")
    );
}

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("gf-verification-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_command_line_builds_publishes_and_attaches() {
    let dir = scratch("run");
    let p = |f: &str| dir.join(f).to_string_lossy().into_owned();
    std::fs::write(p("junit.xml"), JUNIT).unwrap();
    std::fs::write(p("cobertura.xml"), COBERTURA).unwrap();
    std::fs::write(p("event.json"), pull_request().to_string()).unwrap();
    std::fs::write(p("summary.md"), "before\n").unwrap();
    let mut vars = actions();
    let event = p("event.json");
    vars.push(("GITHUB_EVENT_PATH", &event));
    let env = env_of(&vars);
    let out = p("out/report.json");
    let said = run(
        &repo(),
        &args(&[
            "build",
            "--junit",
            &p("junit.xml"),
            "--cobertura",
            &p("cobertura.xml"),
            "--llvm-json",
            &p("absent.json"),
            "--doctests",
            "success",
            "--out",
            &out,
            "--summary",
            &p("summary.md"),
        ]),
        &env,
        NOW,
    )
    .unwrap();
    assert_eq!(said, format!("verification: failed (4 tests) -> {out}"));
    let summary = std::fs::read_to_string(p("summary.md")).unwrap();
    assert!(summary.starts_with("before\n## Verification: failed"));
    let report = read(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(report.revision.head_sha.as_deref(), Some(HEAD));

    let check = run(
        &repo(),
        &args(&[
            "check-run",
            "--report",
            &out,
            "--run-id",
            "42",
            "--head-sha",
            HEAD,
        ]),
        &env,
        NOW,
    )
    .unwrap();
    let check: Value = serde_json::from_str(&check).unwrap();
    assert_eq!(check["conclusion"], "failure");
    assert_eq!(check["head_sha"], HEAD);

    let attached = run(
        &repo(),
        &args(&["attach", "--report", &out, "--commit", SHA]),
        &env,
        NOW,
    );
    assert_eq!(
        attached.unwrap(),
        format!("verification: the report is of {SHA}, failed")
    );
    let refused = run(
        &repo(),
        &args(&["attach", "--report", &out, "--commit", HEAD]),
        &env,
        NOW,
    );
    assert!(refused.unwrap_err().starts_with("revision mismatch"));

    // A summary file that does not exist yet is created.
    let fresh = p("fresh/summary.md");
    run(
        &repo(),
        &args(&["build", "--out", &p("r2.json"), "--summary", &fresh]),
        &env,
        NOW,
    )
    .unwrap();
    assert!(std::fs::read_to_string(&fresh)
        .unwrap()
        .starts_with("## Verification: missing"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_command_line_refuses_what_it_cannot_do() {
    let dir = scratch("refuse");
    let p = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let env = env_of(&actions());
    let go = |a: &[&str]| run(&repo(), &args(a), &env, NOW).unwrap_err();
    assert_eq!(
        go(&[]),
        "usage: cargo xtask verification build|check-run|attach|site ..."
    );
    assert_eq!(go(&["build"]), "--out <file> is required");
    assert_eq!(go(&["attach"]), "--report <file> is required");
    assert!(go(&["attach", "--report", &p("none.json")]).contains("none.json"));
    // A directory cannot be read as a file, so the error is not "missing".
    assert!(go(&["build", "--junit", &p(""), "--out", &p("r.json")]).contains(&p("")));
    std::fs::write(
        p("r.json"),
        serde_json::to_string(&report(&full())).unwrap(),
    )
    .unwrap();
    assert_eq!(
        go(&["attach", "--report", &p("r.json")]),
        "--commit <sha> is required"
    );
    assert_eq!(
        go(&["check-run", "--report", &p("r.json")]),
        "--run-id <id> is required"
    );
    assert_eq!(
        go(&["check-run", "--report", &p("r.json"), "--run-id", "42"]),
        "--head-sha <sha> is required"
    );
    // The out file cannot be written where a file stands in place of its folder.
    std::fs::write(p("blocker"), "").unwrap();
    assert!(go(&["build", "--out", &p("blocker/r.json")]).contains("blocker"));
    // An event payload that is no JSON is refused.
    std::fs::write(p("event.json"), "{").unwrap();
    let event = p("event.json");
    let mut vars = actions();
    vars.push(("GITHUB_EVENT_PATH", &event));
    let bad_event = env_of(&vars);
    let err = run(
        &repo(),
        &args(&["build", "--out", &p("x.json")]),
        &bad_event,
        NOW,
    );
    assert!(err.unwrap_err().contains("event.json"));
    // An event path that does not exist is no event.
    let missing = p("missing-event.json");
    let mut vars = actions();
    vars.push(("GITHUB_EVENT_PATH", &missing));
    let no_event = env_of(&vars);
    assert!(run(
        &repo(),
        &args(&["build", "--out", &p("y.json")]),
        &no_event,
        NOW
    )
    .is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_repository_url_comes_from_the_environment() {
    assert_eq!(
        repo_url(&env_of(&actions())),
        "https://github.com/korczis/grand-finale"
    );
    assert_eq!(
        repo_url(&env_of(&[])),
        "https://github.com/korczis/grand-finale"
    );
    let other = env_of(&[
        ("GITHUB_SERVER_URL", "https://ghe"),
        ("GITHUB_REPOSITORY", "o/r"),
    ]);
    assert_eq!(repo_url(&other), "https://ghe/o/r");
}

mod words {
    use super::super::summary::{check_run, markdown, reason_words};
    use super::*;

    const REPO: &str = "https://github.com/korczis/grand-finale";

    #[test]
    fn the_job_summary_names_failures_retries_and_gaps() {
        let r = report(&full());
        let md = markdown(&r, REPO);
        assert!(md.starts_with("## Verification: failed\n"));
        assert!(md.contains("Tested commit `1cf574d`, head `efc0cba` of pull request #7"));
        assert!(md
            .contains("[run, attempt 2](https://github.com/korczis/grand-finale/actions/runs/42)"));
        assert!(md.contains(
            "| Tests | 1 of 6 passed · 1 failed · 1 passed after retry · 2 skipped · 1 not run |"
        ));
        assert!(md.contains("| Branches | not measured |"));
        assert!(md.contains("| Lines | 50.0 % (1 of 2) |"));
        assert!(md.contains("### Failed"));
        assert!(md.contains(&format!(
            "[`gf-engine::semantics::every_fixture_scenario_meets_its_expectation`]({REPO}/blob/{SHA}/crates/gf-engine/tests/semantics.rs#L"
        )));
        assert!(md.contains("| `gf-engine::semantics::no_such_test_anywhere` | flaked |"));
        assert!(md.contains("- **browser**: native Rust coverage does not prove browser behaviour"));
        assert!(md.contains("### Declared in the registries, not run"));
    }

    #[test]
    fn long_lists_are_cut_and_counted() {
        let mut r = report(&full());
        let failed = r
            .tests
            .iter()
            .find(|t| t.outcome == Outcome::Failed)
            .unwrap()
            .clone();
        for i in 0..30 {
            let mut t = failed.clone();
            t.id = format!("x::t{i}");
            t.message = Some("a | b".into());
            r.tests.push(t);
        }
        r.completeness.unmatched_declared = (0..30).map(|i| format!("rule:r{i}:x")).collect();
        let md = markdown(&r, REPO);
        assert!(md.contains("| and 6 more | |"));
        assert!(md.contains("- and 5 more"));
        assert!(md.contains("a \\| b"));
    }

    #[test]
    fn a_missing_report_says_missing_and_names_no_run() {
        let env = env_of(&[]);
        let ctx = context(&env, None, Some(SHA), NOW).unwrap();
        let r = build(
            &repo(),
            ctx,
            &Inputs {
                junit: None,
                test_list: None,
                cobertura: None,
                llvm_json: None,
                doctests: None,
            },
        )
        .unwrap();
        let md = markdown(&r, REPO);
        assert!(md.contains("| Tests | missing or incomplete |"));
        assert!(md.contains("Tested commit `1cf574d`\n"));
        assert!(!md.contains("[run"));
        assert!(!md.contains("### Failed"));
    }

    #[test]
    fn the_check_run_belongs_to_its_run_and_commit() {
        let r = report(&full());
        let c = check_run(&r, "42", HEAD, REPO).unwrap();
        assert_eq!(c["name"], "verification");
        assert_eq!(c["status"], "completed");
        assert_eq!(c["external_id"], "42");
        assert_eq!(
            c["details_url"],
            "https://github.com/korczis/grand-finale/actions/runs/42"
        );
        assert_eq!(
            c["output"]["title"],
            "failed: 1 of 6 tests passed, 1 failed · lines 50.0 %"
        );
        assert_eq!(
            check_run(&r, "41", HEAD, REPO).unwrap_err(),
            "the report is of run 42, not of run 41"
        );
        assert_eq!(
            check_run(&r, "42", SHA, REPO).unwrap_err(),
            format!("revision mismatch: the report's head is {HEAD}, the run's is {SHA}")
        );
        let mut anonymous = r.clone();
        anonymous.run.id = None;
        anonymous.revision.head_sha = None;
        assert!(check_run(&anonymous, "42", HEAD, REPO)
            .unwrap_err()
            .contains("(none)"));
        anonymous.run.id = Some("42".into());
        assert!(check_run(&anonymous, "42", HEAD, REPO)
            .unwrap_err()
            .contains("(none)"));
    }

    #[test]
    fn every_outcome_has_its_conclusion() {
        let mut r = report(&full());
        let mut conclusion = |o: Outcome| {
            r.summary.outcome = o;
            check_run(&r, "42", HEAD, REPO).unwrap()["conclusion"].clone()
        };
        assert_eq!(conclusion(Outcome::Passed), "success");
        assert_eq!(conclusion(Outcome::Skipped), "success");
        assert_eq!(conclusion(Outcome::Failed), "failure");
        assert_eq!(conclusion(Outcome::PassedAfterRetry), "neutral");
        assert_eq!(conclusion(Outcome::NotRun), "neutral");
        assert_eq!(conclusion(Outcome::Missing), "neutral");
        let mut r = report(&full());
        r.summary.lines = None;
        let title = check_run(&r, "42", HEAD, REPO).unwrap()["output"]["title"].clone();
        assert!(title.as_str().unwrap().ends_with("lines not measured"));
    }

    #[test]
    fn a_summary_above_the_check_limit_is_cut_on_a_character() {
        let mut r = report(&full());
        r.completeness.unmatched_declared.clear();
        for p in &mut r.completeness.parts {
            p.reason = "ř".repeat(40_000);
        }
        let c = check_run(&r, "42", HEAD, REPO).unwrap();
        let s = c["output"]["summary"].as_str().unwrap();
        assert!(s.len() <= 65_535);
        assert!(s.ends_with('…'));
    }

    #[test]
    fn every_reason_code_has_words() {
        for code in [
            "measured",
            "file_missing",
            "no_tests_in_report",
            "step_not_run",
            "test_list_missing",
            "step_outcome_missing",
            "not_in_report",
            "llvm_json_missing",
            "not_instrumented_on_stable",
            "native_is_not_browser",
            "proofs_are_their_own_workflow",
            "doctests_are_not_instrumented",
        ] {
            assert!(!reason_words(code).contains('_'), "{code}");
        }
        assert_eq!(reason_words("new_code"), "new_code");
    }
}

/// A producer as another suite would write one: the part it answers for and what it found.
struct Fake {
    part: &'static str,
    state: PartState,
    tests: Vec<&'static str>,
    fails: bool,
}

impl Producer for Fake {
    fn part(&self) -> &str {
        self.part
    }
    fn evidence(&self) -> Result<Evidence, String> {
        if self.fails {
            return Err(format!("{}: its file is broken", self.part));
        }
        let tests = self
            .tests
            .iter()
            .map(|id| TestResult {
                id: id.to_string(),
                binary: self.part.into(),
                name: id.to_string(),
                package: "site".into(),
                file: None,
                line: None,
                outcome: Outcome::Passed,
                duration_seconds: Some(0.1),
                retries: 0,
                message: None,
            })
            .collect();
        Ok(Evidence {
            state: self.state,
            reason: "measured".into(),
            tests,
        })
    }
}

#[test]
fn another_producer_adds_its_part_without_a_change_to_the_model() {
    let mut r = report(&full());
    let before = r.summary.counts.total;
    let browser = Fake {
        part: "browser",
        state: PartState::Measured,
        tests: vec!["browser::routes::every_route_loads"],
        fails: false,
    };
    add(&mut r, &browser).unwrap();
    assert_eq!(
        state(&r, "browser"),
        (PartState::Measured, "measured".into())
    );
    assert_eq!(r.summary.counts.total, before + 1);
    assert_eq!(r.summary.counts, Counts::of(&r.tests));
    assert_eq!(
        r.summary.outcome,
        Outcome::Failed,
        "a failure elsewhere still wins"
    );
    assert!(problems(&r).is_empty(), "{:?}", problems(&r));
    // The same part twice, or a test the report holds, is refused: nothing counts twice.
    assert_eq!(
        add(&mut r, &browser).unwrap_err(),
        "part 'browser' is measured already"
    );
    let twice = Fake {
        part: "scenarios",
        state: PartState::Measured,
        tests: vec!["browser::routes::every_route_loads"],
        fails: false,
    };
    assert_eq!(
        add(&mut r, &twice).unwrap_err(),
        "part 'scenarios': test 'browser::routes::every_route_loads' is in the report already"
    );
    let broken = Fake {
        part: "proofs",
        state: PartState::Measured,
        tests: vec![],
        fails: true,
    };
    assert_eq!(
        add(&mut r, &broken).unwrap_err(),
        "proofs: its file is broken"
    );
    // A new part whose producer found nothing makes a passing run missing, never passed.
    r.summary.outcome = Outcome::Passed;
    let missing = Fake {
        part: "scenarios",
        state: PartState::Missing,
        tests: vec![],
        fails: false,
    };
    add(&mut r, &missing).unwrap();
    assert_eq!(state(&r, "scenarios").0, PartState::Missing);
    assert_eq!(r.summary.outcome, Outcome::Missing);
}

#[test]
fn the_command_line_writes_the_pages_of_each_state() {
    let dir = scratch("site");
    let p = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let env = env_of(&actions());
    let site = p("site");
    let go = |a: &[&str]| run(&repo(), &args(a), &env, NOW);
    assert_eq!(go(&["site"]).unwrap_err(), "--commit <sha> is required");
    let status =
        || std::fs::read_to_string(dir.join("site/static/verification/status.json")).unwrap();
    // No report: the build says so, and writes no page of a run.
    assert_eq!(
        go(&["site", "--commit", SHA, "--site", &site]).unwrap(),
        format!("verification: none for {SHA}, 0 page(s) written")
    );
    assert!(status().contains("\"none\""));
    let r = report(&full());
    std::fs::write(p("r.json"), serde_json::to_string(&r).unwrap()).unwrap();
    // A report of another commit is named, never shown as this build's.
    assert_eq!(
        go(&[
            "site",
            "--commit",
            HEAD,
            "--report",
            &p("r.json"),
            "--site",
            &site
        ])
        .unwrap(),
        format!("verification: mismatch for {HEAD}, 0 page(s) written")
    );
    assert!(status().contains(SHA));
    // The report of this commit writes its pages.
    let said = go(&[
        "site",
        "--commit",
        SHA,
        "--report",
        &p("r.json"),
        "--site",
        &site,
    ])
    .unwrap();
    assert!(
        said.starts_with(&format!("verification: measured for {SHA}, ")),
        "{said}"
    );
    assert!(!said.ends_with(" 0 page(s) written"), "{said}");
    assert!(go(&["site", "--commit", SHA, "--report", &p("none.json")])
        .unwrap_err()
        .contains("none.json"));
    std::fs::remove_dir_all(&dir).unwrap();
}
