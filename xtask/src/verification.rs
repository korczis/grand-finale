//! Verification reports (`grand-finale.verification/v1`, ADR 0021): the result of one concrete CI
//! run of the Rust suite, attached to the links the registries declare.
//!
//! Each input format is read through a trait of its own (`junit::TestResults`,
//! `coverage::CoverageFormat`); the report keeps what was measured apart from what was not, so a
//! missing result stays missing: an absent JUnit file is `missing`, a declared test that did not
//! run is `not_run`, and coverage nobody measured is `null`, never 100 %.
//!
//! - `cargo xtask verification build --junit <f> --test-list <f> --cobertura <f> --llvm-json <f>
//!   [--doctests <step outcome>] [--sha <tested>] --out <report.json> [--summary <file>]`
//! - `cargo xtask verification check-run --report <f> --run-id <id> --head-sha <sha>`: the check
//!   run payload, refused when the report is of another run or commit
//! - `cargo xtask verification attach --report <f> --commit <sha>`: refuses a report of another
//!   revision than the one being built
//! - `cargo xtask verification site [--report <f>] --commit <sha> [--site <dir>]`: the
//!   verification pages of the commit being built (ignored content under site/content and
//!   site/static/verification/); a report of another commit is recorded as a mismatch and never
//!   shown as its result

#[path = "coverage.rs"]
pub mod coverage;
#[path = "junit.rs"]
pub mod junit;
#[path = "product_links.rs"]
pub mod product_links;
#[path = "summary.rs"]
pub mod summary;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// The schema id every report carries; a reader refuses any other.
pub const SCHEMA: &str = "grand-finale.verification/v1";
/// Where `cargo xtask gen` writes the report's JSON schema.
pub const SCHEMA_FILE: &str = "xtask/verification.schema.json";

/// The outcome of a test, of a declared link or of a whole run. The order is the order of
/// precedence when outcomes are combined: the first one present wins, except that `skipped` wins
/// only when every part was skipped.
#[derive(
    Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// It ran and failed (a timeout and an abort are failures too).
    Failed,
    /// No result exists, or the result is incomplete: a missing file, a step that never ran.
    Missing,
    /// It was declared but this run did not run it.
    NotRun,
    /// It failed first and passed on a later attempt.
    PassedAfterRetry,
    /// It was skipped by the run (ignored, filtered), with its reason where one is known.
    Skipped,
    /// It ran and passed.
    Passed,
}

impl Outcome {
    pub fn code(self) -> &'static str {
        match self {
            Outcome::Failed => "failed",
            Outcome::Missing => "missing",
            Outcome::NotRun => "not_run",
            Outcome::PassedAfterRetry => "passed_after_retry",
            Outcome::Skipped => "skipped",
            Outcome::Passed => "passed",
        }
    }

    /// Several outcomes as one: the most serious present; `skipped` only when all were skipped,
    /// so a passed test beside a skipped one still reads passed. Nothing at all is `not_run`.
    pub fn combine(all: impl IntoIterator<Item = Outcome>) -> Outcome {
        let all: Vec<Outcome> = all.into_iter().collect();
        if all.is_empty() {
            return Outcome::NotRun;
        }
        let worst = *all.iter().min().expect("not empty");
        if worst == Outcome::Skipped && all.contains(&Outcome::Passed) {
            Outcome::Passed
        } else {
            worst
        }
    }

    /// A GitHub Actions step outcome (`steps.<id>.outcome`): `success`, `failure`, `cancelled`,
    /// `skipped`; anything else, or nothing, is missing.
    pub fn from_step(step: Option<&str>) -> Outcome {
        match step {
            Some("success") => Outcome::Passed,
            Some("failure") => Outcome::Failed,
            Some("cancelled") | Some("skipped") => Outcome::NotRun,
            _ => Outcome::Missing,
        }
    }
}

/// The report of one run.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
#[schemars(
    title = "Grand Finale verification report",
    description = "The result of one CI run of the Rust suite (grand-finale.verification/v1): tests, coverage and the registry links they prove."
)]
pub struct Report {
    /// Always `grand-finale.verification/v1`.
    pub schema: String,
    pub run: Run,
    pub revision: Revision,
    pub environment: Environment,
    pub summary: Summary,
    pub tests: Vec<TestResult>,
    pub coverage: Coverage,
    pub links: product_links::Links,
    pub completeness: Completeness,
}

/// Which run produced the report.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// GitHub Actions run id; null outside Actions.
    pub id: Option<String>,
    pub attempt: Option<u32>,
    pub workflow: Option<String>,
    /// The run's page.
    pub url: Option<String>,
    /// The event that started it: pull_request, push, workflow_dispatch.
    pub event: Option<String>,
    /// When the test run started, as the JUnit report says (RFC 3339).
    pub started_at: Option<String>,
    /// When the report was built (`YYYY-MM-DDTHH:MM:SSZ`).
    pub generated_at: String,
}

/// What was tested. On a pull request the tested commit is GitHub's merge commit, so it differs
/// from the head of the author's branch.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    /// The commit the tests ran on (`GITHUB_SHA`).
    pub tested_sha: String,
    /// The head of the pull request's branch, or the tested commit on a push.
    pub head_sha: Option<String>,
    pub base_sha: Option<String>,
    pub git_ref: Option<String>,
    pub pull_request: Option<u64>,
}

/// How the tests were run.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    pub toolchain: Option<String>,
    pub target: Option<String>,
    pub os: Option<String>,
    pub features: Option<String>,
    pub cargo_profile: Option<String>,
    pub nextest_profile: Option<String>,
    pub selection: Option<String>,
    pub test_runner: Option<String>,
    pub coverage_tool: Option<String>,
}

/// The run in figures. A ratio nobody measured is null.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub outcome: Outcome,
    pub counts: Counts,
    pub duration_seconds: Option<f64>,
    pub doctests: Outcome,
    pub lines: Option<Ratio>,
    pub regions: Option<Ratio>,
    pub functions: Option<Ratio>,
    pub branches: Option<Ratio>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    pub passed_after_retry: u64,
    pub skipped: u64,
    /// Listed tests the run was to run and has no result for.
    pub not_run: u64,
}

/// Covered out of measured. `measured` is never 0: a metric with nothing measured is null.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Ratio {
    pub covered: u64,
    pub measured: u64,
}

impl Ratio {
    /// A ratio, or None when nothing was measured (0 of 0 is not 100 %).
    pub fn of(covered: u64, measured: u64) -> Option<Ratio> {
        (measured > 0).then_some(Ratio { covered, measured })
    }

    pub fn percent(self) -> f64 {
        self.covered as f64 * 100.0 / self.measured as f64
    }

    /// Two ratios added; None stays None only when both are.
    pub fn add(a: Option<Ratio>, b: Option<Ratio>) -> Option<Ratio> {
        match (a, b) {
            (Some(a), Some(b)) => Some(Ratio {
                covered: a.covered + b.covered,
                measured: a.measured + b.measured,
            }),
            (a, None) => a,
            (None, b) => b,
        }
    }
}

/// One test of the run.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TestResult {
    /// `<binary id>::<test name>`, stable across runs while the test keeps its name.
    pub id: String,
    /// Nextest's binary id: `gf-engine`, `gf-engine::semantics`, `gf-cli::bin/grand-finale`.
    pub binary: String,
    /// The test's path inside its binary: `eval::tests::x` or `x`.
    pub name: String,
    /// The package the binary belongs to.
    pub package: String,
    /// The source file that defines the test, relative to the repository; null when unresolved.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub outcome: Outcome,
    pub duration_seconds: Option<f64>,
    /// Failed attempts before the last one.
    pub retries: u32,
    /// The first line of the failure, or the reason it was skipped.
    pub message: Option<String>,
}

/// Coverage of the instrumented run, per file.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    /// The formats it was read from (`cobertura`, `llvm-json`); empty when none was found.
    pub formats: Vec<String>,
    pub files: Vec<coverage::FileCoverage>,
    /// What the measurement left out, and why.
    pub exclusions: Vec<Exclusion>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Exclusion {
    pub what: String,
    pub reason: String,
}

/// What this report can and cannot say.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Completeness {
    pub parts: Vec<Part>,
    /// Registry references no result of this run matched (`<registry>:<id>:<reference>`).
    pub unmatched_declared: Vec<String>,
    /// Results whose source file could not be found.
    pub unresolved_results: Vec<String>,
}

/// One kind of evidence and whether this run measured it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// tests, doctests, lines, regions, functions, branches, browser, proofs.
    pub id: String,
    pub state: PartState,
    /// A stable code the pages translate: `measured`, `file_missing`, `step_not_run`,
    /// `not_instrumented_on_stable`, `native_is_not_browser`, `proofs_are_their_own_workflow`.
    pub reason: String,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PartState {
    Measured,
    NotMeasured,
    Missing,
}

/// The inputs of one build, read before anything is computed.
pub struct Inputs {
    pub junit: Option<String>,
    /// `cargo nextest list --message-format json`: the tests JUnit leaves out.
    pub test_list: Option<String>,
    pub cobertura: Option<String>,
    pub llvm_json: Option<String>,
    pub doctests: Option<String>,
}

/// The run, revision and environment, read from the Actions environment at the boundary.
pub struct Context {
    pub run: Run,
    pub revision: Revision,
    pub environment: Environment,
}

/// The context of a run from its environment variables and, on Actions, its event payload.
/// `sha` overrides `GITHUB_SHA`; one of them is required.
pub fn context(
    env: &dyn Fn(&str) -> Option<String>,
    event: Option<&Value>,
    sha: Option<&str>,
    now: i64,
) -> Result<Context, String> {
    let tested = sha
        .map(String::from)
        .or_else(|| env("GITHUB_SHA"))
        .ok_or("no tested revision: pass --sha or set GITHUB_SHA")?;
    if !is_sha(&tested) {
        return Err(format!("'{tested}' is not a 40-character commit id"));
    }
    let id = env("GITHUB_RUN_ID");
    let url = match (&id, env("GITHUB_SERVER_URL"), env("GITHUB_REPOSITORY")) {
        (Some(id), Some(server), Some(repo)) => Some(format!("{server}/{repo}/actions/runs/{id}")),
        _ => None,
    };
    let pr = event.and_then(|e| e.get("pull_request"));
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
    let head = pr
        .and_then(|p| text(p.pointer("/head/sha")))
        .or_else(|| Some(tested.clone()));
    let base = match pr {
        Some(p) => text(p.pointer("/base/sha")),
        None => event.and_then(|e| text(e.get("before"))),
    };
    Ok(Context {
        run: Run {
            id,
            attempt: env("GITHUB_RUN_ATTEMPT").and_then(|a| a.parse().ok()),
            workflow: env("GITHUB_WORKFLOW"),
            url,
            event: env("GITHUB_EVENT_NAME"),
            started_at: None,
            generated_at: gf_model::time::format_instant(now),
        },
        revision: Revision {
            tested_sha: tested,
            head_sha: head,
            base_sha: base,
            git_ref: env("GITHUB_REF"),
            pull_request: pr.and_then(|p| p.get("number")).and_then(Value::as_u64),
        },
        environment: Environment {
            toolchain: env("GF_TOOLCHAIN"),
            target: env("GF_TARGET"),
            os: env("RUNNER_OS"),
            features: env("GF_FEATURES"),
            cargo_profile: env("GF_CARGO_PROFILE"),
            nextest_profile: env("GF_NEXTEST_PROFILE"),
            selection: env("GF_TEST_SELECTION"),
            test_runner: env("GF_TEST_RUNNER"),
            coverage_tool: env("GF_COVERAGE_TOOL"),
        },
    })
}

/// A link to `file`, at `line` when one is known, as it stood at commit `sha`: a result belongs to
/// one commit, so its links never move with main.
pub fn blob(repo: &str, sha: &str, file: &str, line: Option<u32>) -> String {
    match line {
        Some(l) => format!("{repo}/blob/{sha}/{file}#L{l}"),
        None => format!("{repo}/blob/{sha}/{file}"),
    }
}

pub fn is_sha(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl Counts {
    /// The tests counted by outcome.
    pub fn of(tests: &[TestResult]) -> Counts {
        let count = |o: Outcome| tests.iter().filter(|t| t.outcome == o).count() as u64;
        Counts {
            total: tests.len() as u64,
            passed: count(Outcome::Passed),
            failed: count(Outcome::Failed),
            passed_after_retry: count(Outcome::PassedAfterRetry),
            skipped: count(Outcome::Skipped),
            not_run: count(Outcome::NotRun),
        }
    }
}

/// What one producer of evidence measured: the part of the report it answers for, in what
/// state and why, and its results in the report's own terms.
#[allow(
    dead_code,
    reason = "the seam PR #157 plugs its producers into; tested here with one"
)]
pub struct Evidence {
    pub state: PartState,
    pub reason: String,
    pub tests: Vec<TestResult>,
}

/// A producer of evidence beyond the native Rust run (ADR 0021: seams are traits): the browser
/// suite, the Lean proofs, the scenarios. It answers for one part of the report, read from its
/// own files at the boundary; `add` puts it in without a change to the model or its schema.
#[allow(
    dead_code,
    reason = "the seam PR #157 plugs its producers into; tested here with one"
)]
pub trait Producer {
    /// The part it answers for, a part id of the report (`browser`, `proofs`) or a new one.
    fn part(&self) -> &str;
    fn evidence(&self) -> Result<Evidence, String>;
}

/// Adds a producer's evidence to a report: its part replaces the one that said it was not
/// measured, its results join the tests, and the counts and the outcome follow. A part another
/// producer already measured and a test id the report already holds are refused, so evidence is
/// never counted twice or overwritten.
#[allow(
    dead_code,
    reason = "the seam PR #157 plugs its producers into; tested here with one"
)]
pub fn add(r: &mut Report, producer: &dyn Producer) -> Result<(), String> {
    let id = producer.part();
    let e = producer.evidence()?;
    if let Some(p) = r.completeness.parts.iter().find(|p| p.id == id) {
        if p.state == PartState::Measured {
            return Err(format!("part '{id}' is measured already"));
        }
    }
    if let Some(t) = e
        .tests
        .iter()
        .find(|t| r.tests.iter().any(|x| x.id == t.id))
    {
        return Err(format!(
            "part '{id}': test '{}' is in the report already",
            t.id
        ));
    }
    let new = part(id, e.state, &e.reason);
    match r.completeness.parts.iter_mut().find(|p| p.id == id) {
        Some(p) => *p = new,
        None => r.completeness.parts.push(new),
    }
    let mut outcomes: Vec<Outcome> = e.tests.iter().map(|t| t.outcome).collect();
    outcomes.push(r.summary.outcome);
    if e.state == PartState::Missing {
        outcomes.push(Outcome::Missing);
    }
    r.summary.outcome = Outcome::combine(outcomes);
    r.tests.extend(e.tests);
    r.tests.sort_by(|a, b| a.id.cmp(&b.id));
    r.summary.counts = Counts::of(&r.tests);
    Ok(())
}

fn part(id: &str, state: PartState, reason: &str) -> Part {
    Part {
        id: id.into(),
        state,
        reason: reason.into(),
    }
}

/// The report of a run: its inputs read through their formats, its tests resolved to their files
/// and linked to the registries under `root`.
pub fn build(root: &Path, ctx: Context, inputs: &Inputs) -> Result<Report, String> {
    use coverage::CoverageFormat;
    use junit::{TestList, TestResults};
    let mut run = ctx.run;
    let mut tests = Vec::new();
    let mut duration = None;
    let tests_part = match &inputs.junit {
        Some(text) => {
            let read = junit::NextestJunit.read(text)?;
            run.started_at = read.started_at;
            duration = read.duration_seconds;
            tests = read.tests;
            if let Some(list) = &inputs.test_list {
                junit::complete(&mut tests, junit::NextestList.read(list)?);
            }
            if tests.is_empty() {
                part("tests", PartState::Missing, "no_tests_in_report")
            } else {
                part("tests", PartState::Measured, "measured")
            }
        }
        None => part("tests", PartState::Missing, "file_missing"),
    };
    let workspace = product_links::Workspace::load(root)?;
    let mut unresolved = Vec::new();
    for t in &mut tests {
        match workspace.locate(&t.binary, &t.name) {
            Some((file, line)) => {
                t.file = Some(file);
                t.line = line;
            }
            None => unresolved.push(t.id.clone()),
        }
    }

    let mut formats = Vec::new();
    let mut files = std::collections::BTreeMap::new();
    let readers: [(&Option<String>, &dyn CoverageFormat); 2] = [
        (&inputs.cobertura, &coverage::Cobertura),
        (&inputs.llvm_json, &coverage::LlvmJson),
    ];
    for (text, format) in readers {
        if let Some(text) = text {
            coverage::merge(&mut files, format.read(text, root)?);
            formats.push(format.name().to_string());
        }
    }
    let files: Vec<coverage::FileCoverage> = files.into_values().collect();
    let total = |f: fn(&coverage::FileCoverage) -> Option<Ratio>| {
        files.iter().map(f).fold(None, Ratio::add)
    };
    let (lines, regions, functions, branches) = (
        total(|f| f.lines),
        total(|f| f.regions),
        total(|f| f.functions),
        total(|f| f.branches),
    );

    let doctests = Outcome::from_step(inputs.doctests.as_deref());
    let junit_present = inputs.junit.is_some();
    let links = product_links::Links::derive(root, &tests, junit_present)?;
    let counts = Counts::of(&tests);
    let measured_tests = tests_part.state == PartState::Measured;
    let outcome = overall(measured_tests, &tests, doctests);

    let coverage_part = |id: &str, r: Option<Ratio>, missing_reason: &str| match r {
        Some(_) => part(id, PartState::Measured, "measured"),
        None if formats.is_empty() => part(id, PartState::Missing, "file_missing"),
        None => part(id, PartState::NotMeasured, missing_reason),
    };
    let doctest_part = match doctests {
        Outcome::Passed | Outcome::Failed => part("doctests", PartState::Measured, "measured"),
        Outcome::NotRun => part("doctests", PartState::NotMeasured, "step_not_run"),
        _ => part("doctests", PartState::Missing, "step_outcome_missing"),
    };
    let list_part = match (&inputs.test_list, junit_present) {
        (Some(_), true) => part("skips", PartState::Measured, "measured"),
        (_, false) => part("skips", PartState::Missing, "file_missing"),
        (None, true) => part("skips", PartState::Missing, "test_list_missing"),
    };
    let parts = vec![
        tests_part,
        list_part,
        doctest_part,
        coverage_part("lines", lines, "not_in_report"),
        coverage_part("regions", regions, "llvm_json_missing"),
        coverage_part("functions", functions, "llvm_json_missing"),
        coverage_part("branches", branches, "not_instrumented_on_stable"),
        part("browser", PartState::NotMeasured, "native_is_not_browser"),
        part(
            "proofs",
            PartState::NotMeasured,
            "proofs_are_their_own_workflow",
        ),
    ];

    Ok(Report {
        schema: SCHEMA.into(),
        run,
        revision: ctx.revision,
        environment: ctx.environment,
        summary: Summary {
            outcome,
            counts,
            duration_seconds: duration,
            doctests,
            lines,
            regions,
            functions,
            branches,
        },
        tests,
        coverage: Coverage {
            formats,
            files,
            exclusions: vec![
                Exclusion {
                    what: "gf-wasm in the browser".into(),
                    reason: "native_is_not_browser".into(),
                },
                Exclusion {
                    what: "doctests".into(),
                    reason: "doctests_are_not_instrumented".into(),
                },
            ],
        },
        completeness: Completeness {
            parts,
            unmatched_declared: links.unmatched(junit_present),
            unresolved_results: unresolved,
        },
        links,
    })
}

/// The run's outcome: a failure anywhere wins, then anything missing, then a retry; a run whose
/// tests were not measured is missing however its doctests went, unless they failed.
fn overall(measured: bool, tests: &[TestResult], doctests: Outcome) -> Outcome {
    let mut all: Vec<Outcome> = tests.iter().map(|t| t.outcome).collect();
    if !measured {
        all.push(Outcome::Missing);
    }
    // A doctest step that was skipped by the workflow is not a measurement of this run.
    all.push(match doctests {
        Outcome::NotRun => Outcome::Missing,
        other => other,
    });
    Outcome::combine(all)
}

/// What is wrong with a report read from a file: an unknown schema, a commit id that is none,
/// counts that disagree with its tests, a ratio above one.
pub fn problems(r: &Report) -> Vec<String> {
    let mut out = Vec::new();
    if r.schema != SCHEMA {
        out.push(format!("schema '{}' is not {SCHEMA}", r.schema));
    }
    if !is_sha(&r.revision.tested_sha) {
        out.push(format!(
            "tested_sha '{}' is not a commit id",
            r.revision.tested_sha
        ));
    }
    if r.summary.counts != Counts::of(&r.tests) {
        out.push("summary.counts disagree with the tests".into());
    }
    let ratios = [
        r.summary.lines,
        r.summary.regions,
        r.summary.functions,
        r.summary.branches,
    ];
    let files = r
        .coverage
        .files
        .iter()
        .flat_map(|f| [f.lines, f.regions, f.functions, f.branches]);
    if ratios
        .into_iter()
        .chain(files)
        .flatten()
        .any(|x| x.measured == 0 || x.covered > x.measured)
    {
        out.push("a coverage ratio is empty or above 100 %".into());
    }
    if r.summary.counts.failed > 0 && r.summary.outcome != Outcome::Failed {
        out.push("a failed test under an outcome that is not failed".into());
    }
    out
}

/// A report read from JSON and judged by `problems`.
pub fn read(text: &str) -> Result<Report, String> {
    let r: Report = serde_json::from_str(text).map_err(|e| format!("report: {e}"))?;
    let p = problems(&r);
    if p.is_empty() {
        Ok(r)
    } else {
        Err(format!("report: {}", p.join("; ")))
    }
}

/// The report, if it is of `commit`; a report of any other revision is refused, never shown as
/// this one's result.
pub fn attach(r: &Report, commit: &str) -> Result<(), String> {
    if r.revision.tested_sha == commit {
        Ok(())
    } else {
        Err(format!(
            "revision mismatch: the report tested {} and this build is {commit}",
            r.revision.tested_sha
        ))
    }
}

/// What a site build has to show: the report of its own commit, a report of another one (refused,
/// never shown as this build's result), or none at all.
#[derive(Debug, Clone, PartialEq)]
pub enum SiteState {
    None,
    Mismatch { tested: String },
    Measured(Box<Report>),
}

impl SiteState {
    /// The state of a build of `commit`, given the report it was handed, if any.
    pub fn of(report: Option<Report>, commit: &str) -> SiteState {
        match report {
            None => SiteState::None,
            Some(r) => match attach(&r, commit) {
                Ok(()) => SiteState::Measured(Box::new(r)),
                Err(_) => SiteState::Mismatch {
                    tested: r.revision.tested_sha,
                },
            },
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            SiteState::None => "none",
            SiteState::Mismatch { .. } => "mismatch",
            SiteState::Measured(_) => "measured",
        }
    }
}

/// The JSON schema of the report.
pub fn schema() -> String {
    crate::util::json_pretty(&schemars::schema_for!(Report))
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1).map(String::as_str)
}

fn read_optional(path: Option<&str>) -> Result<Option<String>, String> {
    match path {
        None => Ok(None),
        Some(p) => match std::fs::read_to_string(p) {
            Ok(t) => Ok(Some(t)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{p}: {e}")),
        },
    }
}

fn read_report(args: &[String]) -> Result<Report, String> {
    let path = flag(args, "--report").ok_or("--report <file> is required")?;
    read(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
}

/// `cargo xtask verification <command> ...`; `env` is the process environment, `now` the time.
pub fn run(
    root: &Path,
    args: &[String],
    env: &dyn Fn(&str) -> Option<String>,
    now: i64,
) -> Result<String, String> {
    match args.first().map(String::as_str) {
        Some("build") => {
            let event = match env("GITHUB_EVENT_PATH") {
                Some(p) => read_optional(Some(p.as_str()))?
                    .map(|t| serde_json::from_str::<Value>(&t).map_err(|e| format!("{p}: {e}")))
                    .transpose()?,
                None => None,
            };
            let ctx = context(env, event.as_ref(), flag(args, "--sha"), now)?;
            let inputs = Inputs {
                junit: read_optional(flag(args, "--junit"))?,
                test_list: read_optional(flag(args, "--test-list"))?,
                cobertura: read_optional(flag(args, "--cobertura"))?,
                llvm_json: read_optional(flag(args, "--llvm-json"))?,
                doctests: flag(args, "--doctests").map(String::from),
            };
            let report = build(root, ctx, &inputs)?;
            let out = flag(args, "--out").ok_or("--out <file> is required")?;
            write(out, &crate::util::json_pretty(&report))?;
            if let Some(s) = flag(args, "--summary") {
                let mut text = std::fs::read_to_string(s).unwrap_or_default();
                text.push_str(&summary::markdown(&report, &repo_url(env)));
                write(s, &text)?;
            }
            Ok(format!(
                "verification: {} ({} tests) -> {out}",
                report.summary.outcome.code(),
                report.summary.counts.total
            ))
        }
        Some("check-run") => {
            let report = read_report(args)?;
            let run_id = flag(args, "--run-id").ok_or("--run-id <id> is required")?;
            let head = flag(args, "--head-sha").ok_or("--head-sha <sha> is required")?;
            let payload = summary::check_run(&report, run_id, head, &repo_url(env))?;
            Ok(crate::util::json_pretty(&payload))
        }
        Some("attach") => {
            let report = read_report(args)?;
            let commit = flag(args, "--commit").ok_or("--commit <sha> is required")?;
            attach(&report, commit)?;
            Ok(format!(
                "verification: the report is of {commit}, {}",
                report.summary.outcome.code()
            ))
        }
        Some("site") => {
            let commit = flag(args, "--commit").ok_or("--commit <sha> is required")?;
            let report = match flag(args, "--report") {
                Some(_) => Some(read_report(args)?),
                None => None,
            };
            let state = SiteState::of(report, commit);
            let site = flag(args, "--site").map_or_else(|| root.join("site"), |d| root.join(d));
            let n = crate::site::verification_site(root, &site, &state, commit)?;
            Ok(format!(
                "verification: {} for {commit}, {n} page(s) written",
                state.code()
            ))
        }
        _ => Err("usage: cargo xtask verification build|check-run|attach|site ...".into()),
    }
}

fn repo_url(env: &dyn Fn(&str) -> Option<String>) -> String {
    match (env("GITHUB_SERVER_URL"), env("GITHUB_REPOSITORY")) {
        (Some(s), Some(r)) => format!("{s}/{r}"),
        _ => "https://github.com/korczis/grand-finale".into(),
    }
}

pub(crate) fn write(path: &str, text: &str) -> Result<(), String> {
    let dir = Path::new(path).parent().unwrap_or(Path::new(""));
    std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
    std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))
}

#[cfg(test)]
#[path = "verification_tests.rs"]
mod tests;
