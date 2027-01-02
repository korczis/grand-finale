//! A report from what each step left behind: the expected matrix, and per step its exit codes,
//! times and files. The files are read by the adapter each expectation names; nothing is guessed.
//!
//! - a step that never ran gives a `missing` run;
//! - a step whose producer exited non-zero and left no result is `broken` (a compile error);
//! - a result an adapter refused, or one that is absent after a clean exit, is `partial`, with the
//!   reason in its problems;
//! - every file is listed as an artifact with its size and digest, whether or not it was read.

use std::collections::BTreeMap;

use gf_model::canonical;

use crate::coverage::Scope;
use crate::model::{Artifact, EvidenceKind, Expectation, Outcome, ProducerRun, RunState, TestCase};
use crate::{coverage, formal, inventory, junit, playwright, scenarios};

/// One expectation of `registry/verification.toml`, with the step that produces it and the adapter
/// that reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub expectation: Expectation,
    pub step: String,
    pub adapter: Adapter,
}

/// The adapters a matrix may name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adapter {
    /// `junit.xml` and `list.json` of the `test` command.
    NextestJunit,
    /// `coverage.json` and `coverage.lcov`.
    LlvmCov,
    /// The `build` and `check` commands and `check.json`.
    FormalCheck,
    /// `playwright.json` of the `test` command.
    PlaywrightJson,
    /// `scenarios.json` and `safety.json` of the `scenarios` and `safety` commands.
    ScenarioCheck,
    /// Only the `check` command's exit status: a compile check or doctests.
    ExitStatus,
}

impl Adapter {
    /// The adapter a matrix names, by its id.
    pub fn named(id: &str) -> Option<Adapter> {
        Some(match id {
            "nextest-junit" => Adapter::NextestJunit,
            "llvm-cov" => Adapter::LlvmCov,
            "formal-check" => Adapter::FormalCheck,
            "playwright-json" => Adapter::PlaywrightJson,
            "scenario-check" => Adapter::ScenarioCheck,
            "exit-status" => Adapter::ExitStatus,
            _ => return None,
        })
    }

    fn version(self) -> &'static str {
        match self {
            Adapter::NextestJunit => junit::ADAPTER,
            Adapter::LlvmCov => coverage::ADAPTER,
            Adapter::FormalCheck => formal::ADAPTER,
            Adapter::PlaywrightJson => playwright::ADAPTER,
            Adapter::ScenarioCheck => scenarios::ADAPTER,
            Adapter::ExitStatus => "exit-status/1",
        }
    }
}

/// What one step left behind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// Exit code of each command, by its label (`test`, `build`, `check` ...); absent when the
    /// command did not run.
    pub exits: BTreeMap<String, i32>,
    /// Producer name to the version it reported.
    pub versions: BTreeMap<String, String>,
    /// Files by name, as the collector found them.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Where the producers ran, for the paths in their output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// The absolute repository root the producers saw.
    pub root: String,
    pub coverage: Scope,
}

fn empty(e: &Expected, state: RunState) -> ProducerRun {
    ProducerRun {
        id: e.expectation.id.clone(),
        kind: e.expectation.kind,
        producer: e.expectation.producer.clone(),
        producer_version: String::new(),
        adapter: e.adapter.version().into(),
        state,
        exit_code: None,
        artifacts: vec![],
        problems: vec![],
        tests: vec![],
        coverage: None,
        proofs: vec![],
    }
}

/// What an adapter read and could not make agree leaves the run partial: a result that contradicts
/// itself is never a pass.
fn doubt(r: &mut ProducerRun, problems: Vec<String>) {
    if !problems.is_empty() && r.state == RunState::Complete {
        r.state = RunState::Partial;
    }
    r.problems.extend(problems);
}

/// Whether a run holds no evidence of its own kind. A skipped test is none.
pub(crate) fn says_nothing(r: &ProducerRun) -> bool {
    let ran = |t: &TestCase| !matches!(t.outcome, Outcome::Skipped | Outcome::NotRun);
    match r.kind {
        EvidenceKind::Test | EvidenceKind::Scenario => !r.tests.iter().any(ran),
        EvidenceKind::Proof => r.proofs.is_empty(),
        EvidenceKind::Coverage => r.coverage.as_ref().is_none_or(|c| c.files.is_empty()),
        EvidenceKind::Compile | EvidenceKind::Benchmark => r.exit_code != Some(0),
    }
}

/// The run of one expectation from its step, or a missing run.
pub fn run(e: &Expected, step: Option<&Step>, ctx: &Context) -> ProducerRun {
    let Some(step) = step else {
        let mut r = empty(e, RunState::Missing);
        r.problems.push(format!("step {} did not run", e.step));
        return r;
    };
    let mut r = empty(e, RunState::Complete);
    r.producer_version = step
        .versions
        .get(&e.expectation.producer)
        .cloned()
        .unwrap_or_default();
    r.artifacts = step
        .files
        .iter()
        .map(|(name, bytes)| Artifact {
            name: format!("{}/{name}", e.step),
            bytes: bytes.len() as u64,
            digest: canonical::sha256_tagged(bytes),
        })
        .collect();
    let exit = |label: &str| step.exits.get(label).copied();
    let file = |name: &str| step.files.get(name).map(Vec::as_slice);
    let main = match e.adapter {
        Adapter::FormalCheck | Adapter::ExitStatus => "check",
        Adapter::ScenarioCheck => "scenarios",
        _ => "test",
    };
    r.exit_code = exit(main);
    // A producer that exited non-zero and left nothing to read stopped before it tested.
    let broken = |r: &mut ProducerRun, what: &str| {
        r.state = if r.exit_code.unwrap_or(0) != 0 {
            RunState::Broken
        } else {
            RunState::Partial
        };
        r.problems.push(format!("{what} is absent"));
    };
    let refused = |r: &mut ProducerRun, what: &str, why: String| {
        r.state = RunState::Partial;
        r.problems.push(format!("{what} was refused: {why}"));
    };
    match e.adapter {
        Adapter::ExitStatus => match r.exit_code {
            None => broken(&mut r, "the exit status"),
            Some(0) => {}
            Some(code) => {
                r.state = RunState::Broken;
                r.problems.push(format!("the check exited with {code}"));
            }
        },
        Adapter::NextestJunit => match file("junit.xml").map(junit::read) {
            None => broken(&mut r, "junit.xml"),
            Some(Err(why)) => refused(&mut r, "junit.xml", why.to_string()),
            Some(Ok(j)) => {
                doubt(&mut r, j.problems);
                r.tests = j.cases;
                match file("list.json").map(|l| inventory::complete(&mut r.tests, l)) {
                    None => refused(
                        &mut r,
                        "list.json",
                        "absent: a test that never ran cannot be told".into(),
                    ),
                    Some(Err(why)) => refused(&mut r, "list.json", why.to_string()),
                    Some(Ok(problems)) => doubt(&mut r, problems),
                }
            }
        },
        Adapter::LlvmCov => match (file("coverage.json"), file("coverage.lcov")) {
            (Some(json), Some(lcov)) => match coverage::read(json, lcov, &ctx.coverage) {
                Ok(c) => {
                    doubt(&mut r, c.problems);
                    r.problems.extend(c.notes);
                    r.coverage = Some(c.coverage);
                }
                Err(why) => refused(&mut r, "the coverage export", why.to_string()),
            },
            _ => broken(&mut r, "the coverage export"),
        },
        Adapter::FormalCheck => match (file("check.json"), exit("build")) {
            (_, None) => broken(&mut r, "lake build's exit status"),
            (None, Some(build)) => {
                r.exit_code = Some(build).filter(|b| *b != 0).or(r.exit_code);
                broken(&mut r, "check.json");
            }
            (Some(json), Some(build)) => match formal::read(json, build) {
                Ok(f) => {
                    r.state = f.state;
                    r.problems.extend(f.problems);
                    r.proofs = f.proofs;
                }
                Err(why) => refused(&mut r, "check.json", why.to_string()),
            },
        },
        Adapter::PlaywrightJson => {
            match file("playwright.json").map(|b| playwright::read(b, &ctx.root)) {
                None => broken(&mut r, "playwright.json"),
                Some(Err(why)) => refused(&mut r, "playwright.json", why.to_string()),
                Some(Ok(p)) => {
                    r.producer_version = p.version;
                    doubt(&mut r, p.problems);
                    r.tests = p.cases;
                }
            }
        }
        Adapter::ScenarioCheck => {
            for name in ["scenarios.json", "safety.json"] {
                match file(name).map(scenarios::read) {
                    None => broken(&mut r, name),
                    Some(Err(why)) => refused(&mut r, name, why.to_string()),
                    Some(Ok(cases)) if cases.is_empty() => {
                        refused(&mut r, name, "it holds no case".into());
                    }
                    Some(Ok(cases)) => r.tests.extend(cases),
                }
            }
        }
    }
    // A run with nothing in it proves nothing, however cleanly it ended.
    if r.state == RunState::Complete && says_nothing(&r) {
        r.state = RunState::Partial;
        r.problems.push("the producer reported nothing".into());
    }
    // A clean exit with failed tests, or a failing exit with every test passed, is a contradiction
    // the report names; the tests still decide the verdict.
    let failed = r
        .tests
        .iter()
        .any(|t| matches!(t.outcome, Outcome::Failed | Outcome::Errored));
    if r.state == RunState::Complete && r.exit_code == Some(0) && failed {
        r.problems
            .push("the producer exited 0 and reported failed tests".into());
    }
    // A command of this producer that failed while no test failed left the run unexplained: it is
    // partial, never a pass. The tests of a failed run already decide the verdict.
    if r.state == RunState::Complete && !failed {
        for label in commands(e.adapter) {
            let why = match exit(label) {
                Some(0) => continue,
                Some(code) => format!("{label} exited {code} with no failed test"),
                None => format!("{label} recorded no exit"),
            };
            r.state = RunState::Partial;
            r.problems.push(why);
        }
    }
    r
}

/// The commands of a step whose exit belongs to a producer. Coverage leaves out the test run:
/// its failed tests are the test producer's verdict, and its profiles are still measured.
fn commands(adapter: Adapter) -> &'static [&'static str] {
    match adapter {
        Adapter::NextestJunit => &["list", "test"],
        Adapter::LlvmCov => &["clean", "json", "lcov"],
        Adapter::FormalCheck => &["build", "check"],
        Adapter::ScenarioCheck => &["scenarios", "safety"],
        Adapter::PlaywrightJson => &["test"],
        Adapter::ExitStatus => &["check"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ProofState;

    fn expected(
        id: &str,
        kind: EvidenceKind,
        producer: &str,
        step: &str,
        adapter: &str,
    ) -> Expected {
        Expected {
            expectation: Expectation {
                id: id.into(),
                kind,
                producer: producer.into(),
                mandatory: true,
            },
            step: step.into(),
            adapter: Adapter::named(adapter).unwrap(),
        }
    }

    fn ctx() -> Context {
        Context {
            root: "/work/probe".into(),
            coverage: Scope {
                name: "probe".into(),
                root: "/work/probe".into(),
                included: vec![],
                excluded: vec![],
                branches_because: "stable rustc".into(),
            },
        }
    }

    fn step(exits: &[(&str, i32)], files: &[(&str, &[u8])]) -> Step {
        Step {
            exits: exits.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            versions: BTreeMap::from([("nextest".to_string(), "0.9.154".to_string())]),
            files: files
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_vec()))
                .collect(),
        }
    }

    const JUNIT: &[u8] = include_bytes!("../fixtures/probe/junit.xml");
    const LIST: &[u8] = include_bytes!("../fixtures/probe/list.json");

    #[test]
    fn the_probe_steps_give_their_runs() {
        let tests = expected(
            "rust-tests",
            EvidenceKind::Test,
            "nextest",
            "rust",
            "nextest-junit",
        );
        let cov = expected(
            "rust-coverage",
            EvidenceKind::Coverage,
            "llvm-cov",
            "rust",
            "llvm-cov",
        );
        let rust = step(
            &[("test", 100)],
            &[
                ("junit.xml", JUNIT),
                ("list.json", LIST),
                (
                    "coverage.json",
                    include_bytes!("../fixtures/probe/coverage.json"),
                ),
                (
                    "coverage.lcov",
                    include_bytes!("../fixtures/probe/coverage.lcov"),
                ),
            ],
        );
        let runs = [tests, cov].map(|e| run(&e, Some(&rust), &ctx()));
        assert_eq!(
            (runs[0].state, runs[0].tests.len(), runs[0].exit_code),
            (RunState::Complete, 5, Some(100))
        );
        assert_eq!(runs[0].producer_version, "0.9.154");
        assert_eq!(runs[0].artifacts.len(), 4);
        assert!(
            runs[0].artifacts[0].name.starts_with("rust/")
                && runs[0].artifacts[0].digest.starts_with("sha256:")
        );
        assert_eq!(runs[1].coverage.as_ref().unwrap().files.len(), 1);
    }

    #[test]
    fn absent_or_refused_output_is_broken_or_partial() {
        let tests = expected(
            "rust-tests",
            EvidenceKind::Test,
            "nextest",
            "rust",
            "nextest-junit",
        );
        let missing = run(&tests, None, &ctx());
        assert_eq!(
            (missing.state, missing.problems[0].as_str()),
            (RunState::Missing, "step rust did not run")
        );
        let compile_error = run(&tests, Some(&step(&[("test", 101)], &[])), &ctx());
        assert_eq!(compile_error.state, RunState::Broken);
        let clean_but_empty = run(&tests, Some(&step(&[("test", 0)], &[])), &ctx());
        assert_eq!(clean_but_empty.state, RunState::Partial);
        let refused = run(
            &tests,
            Some(&step(&[("test", 0)], &[("junit.xml", b"<x/>")])),
            &ctx(),
        );
        assert_eq!(refused.state, RunState::Partial);
        assert!(refused.problems[0].starts_with("junit.xml was refused"));
        let no_list = run(
            &tests,
            Some(&step(&[("test", 100)], &[("junit.xml", JUNIT)])),
            &ctx(),
        );
        assert_eq!(no_list.state, RunState::Partial);
        let bad_list = run(
            &tests,
            Some(&step(
                &[("test", 100)],
                &[("junit.xml", JUNIT), ("list.json", b"{}")],
            )),
            &ctx(),
        );
        assert_eq!(bad_list.state, RunState::Partial);
        let cov = expected(
            "rust-coverage",
            EvidenceKind::Coverage,
            "llvm-cov",
            "rust",
            "llvm-cov",
        );
        assert_eq!(
            run(&cov, Some(&step(&[("test", 101)], &[])), &ctx()).state,
            RunState::Broken
        );
        let bad = run(
            &cov,
            Some(&step(
                &[("test", 0)],
                &[("coverage.json", b"{"), ("coverage.lcov", b"")],
            )),
            &ctx(),
        );
        assert_eq!(bad.state, RunState::Partial);
    }

    #[test]
    fn exit_codes_that_contradict_the_tests_are_named() {
        let tests = expected(
            "rust-tests",
            EvidenceKind::Test,
            "nextest",
            "rust",
            "nextest-junit",
        );
        let lying = run(
            &tests,
            Some(&step(
                &[("test", 0)],
                &[("junit.xml", JUNIT), ("list.json", LIST)],
            )),
            &ctx(),
        );
        assert!(lying
            .problems
            .contains(&"the producer exited 0 and reported failed tests".to_string()));
        let passing = br#"<testsuites tests="1"><testsuite name="s"><testcase name="a"/></testsuite></testsuites>"#;
        let list = br#"{"rust-suites":{"s":{"testcases":{"a":{"ignored":false,"filter-match":{"status":"matches"}}}}}}"#;
        let crashed = run(
            &tests,
            Some(&step(
                &[("list", 0), ("test", 9)],
                &[("junit.xml", passing), ("list.json", list)],
            )),
            &ctx(),
        );
        assert_eq!(crashed.state, RunState::Partial);
        assert_eq!(crashed.problems, ["test exited 9 with no failed test"]);
        // A command beside the main one counts too: the list, here, failed while every test passed.
        let listed = run(
            &tests,
            Some(&step(
                &[("list", 2), ("test", 0)],
                &[("junit.xml", passing), ("list.json", list)],
            )),
            &ctx(),
        );
        assert_eq!(listed.state, RunState::Partial);
        assert_eq!(listed.problems, ["list exited 2 with no failed test"]);
    }

    #[test]
    fn a_producer_that_proved_nothing_is_never_complete() {
        let set = |cases: &str| {
            format!(
                r#"{{"schema": "grand-finale.scenario-check/v1", "set": "s", "cases": [{cases}]}}"#
            )
        };
        let some = set(r#"{"id": "a", "file": "a.json", "ok": true, "failures": []}"#);
        let scenarios = step(
            &[("scenarios", 0), ("safety", 0)],
            &[
                ("scenarios.json", set("").as_bytes()),
                ("safety.json", some.as_bytes()),
            ],
        );
        let tests = step(
            &[("list", 0), ("test", 0)],
            &[("junit.xml", b"<testsuites/>"), ("list.json", LIST)],
        );
        let proofs: &[u8] = br#"{"schema": "grand-finale.formal-check/v1", "audit": "ran",
            "ok": true, "errors": [], "invariants": []}"#;
        let lean = step(&[("build", 0), ("check", 0)], &[("check.json", proofs)]);
        // The export is sound, and its files are all of another checkout.
        let export = step(
            &[("clean", 0), ("json", 0), ("lcov", 0)],
            &[
                (
                    "coverage.json",
                    include_bytes!("../fixtures/probe/coverage.json"),
                ),
                (
                    "coverage.lcov",
                    include_bytes!("../fixtures/probe/coverage.lcov"),
                ),
            ],
        );
        let mut elsewhere = ctx();
        elsewhere.coverage.root = "/another".into();
        for (kind, adapter, left, why) in [
            (
                EvidenceKind::Scenario,
                "scenario-check",
                scenarios,
                "holds no case",
            ),
            (
                EvidenceKind::Test,
                "nextest-junit",
                tests,
                "reported nothing",
            ),
            (
                EvidenceKind::Proof,
                "formal-check",
                lean,
                "reported nothing",
            ),
            (
                EvidenceKind::Coverage,
                "llvm-cov",
                export,
                "reported nothing",
            ),
        ] {
            let r = run(
                &expected("x", kind, "p", "s", adapter),
                Some(&left),
                &elsewhere,
            );
            assert_eq!(r.state, RunState::Partial, "{adapter}");
            assert!(
                r.problems.iter().any(|p| p.contains(why)),
                "{adapter}: {:?}",
                r.problems
            );
        }
    }

    #[test]
    fn a_result_that_contradicts_itself_is_partial() {
        let twice = String::from_utf8(JUNIT.to_vec()).unwrap();
        let twice = twice.replacen("tests=\"4\"", "tests=\"5\"", 1);
        let left = step(
            &[("list", 0), ("test", 0)],
            &[("junit.xml", twice.as_bytes()), ("list.json", LIST)],
        );
        let tests = expected("x", EvidenceKind::Test, "p", "s", "nextest-junit");
        let r = run(&tests, Some(&left), &ctx());
        assert_eq!(r.state, RunState::Partial);
        assert_eq!(r.problems, ["the root declares 5 tests, the file holds 4"]);
    }

    #[test]
    fn a_command_without_a_recorded_exit_leaves_the_run_partial() {
        let proofs: &[u8] = br#"{"schema": "grand-finale.formal-check/v1", "audit": "ran",
            "ok": true, "errors": [], "invariants": [{"id": "INV-001", "theorem": "t",
            "declared": true, "status": null, "gap": null}]}"#;
        let lean = expected("x", EvidenceKind::Proof, "p", "s", "formal-check");
        let left = step(&[("build", 0)], &[("check.json", proofs)]);
        let r = run(&lean, Some(&left), &ctx());
        assert_eq!(r.state, RunState::Partial);
        assert_eq!(r.problems, ["check recorded no exit"]);
    }

    #[test]
    fn each_producer_owns_its_commands() {
        let all = [
            ("nextest-junit", &["list", "test"][..]),
            ("llvm-cov", &["clean", "json", "lcov"]),
            ("formal-check", &["build", "check"]),
            ("scenario-check", &["scenarios", "safety"]),
            ("playwright-json", &["test"]),
            ("exit-status", &["check"]),
        ];
        for (name, want) in all {
            assert_eq!(commands(Adapter::named(name).unwrap()), want, "{name}");
        }
    }

    #[test]
    fn exit_status_formal_playwright_and_scenarios_are_read() {
        let msrv = expected(
            "msrv",
            EvidenceKind::Compile,
            "cargo",
            "msrv",
            "exit-status",
        );
        assert_eq!(
            run(&msrv, Some(&step(&[("check", 0)], &[])), &ctx()).state,
            RunState::Complete
        );
        assert_eq!(
            run(&msrv, Some(&step(&[("check", 101)], &[])), &ctx()).state,
            RunState::Broken
        );
        assert_eq!(
            run(&msrv, Some(&step(&[], &[])), &ctx()).state,
            RunState::Partial
        );

        let lean = expected(
            "proofs",
            EvidenceKind::Proof,
            "lean",
            "lean",
            "formal-check",
        );
        let check: &[u8] = include_bytes!("../fixtures/formal/check.json");
        let ok = run(
            &lean,
            Some(&step(
                &[("build", 0), ("check", 0)],
                &[("check.json", check)],
            )),
            &ctx(),
        );
        assert_eq!((ok.state, ok.proofs.len()), (RunState::Partial, 19));
        assert!(ok.proofs.iter().all(|p| p.state == ProofState::Accepted));
        let failed_build = run(&lean, Some(&step(&[("build", 1)], &[])), &ctx());
        assert_eq!(
            (failed_build.state, failed_build.exit_code),
            (RunState::Broken, Some(1))
        );
        assert_eq!(
            run(&lean, Some(&step(&[], &[])), &ctx()).state,
            RunState::Partial
        );
        let unreadable = run(
            &lean,
            Some(&step(
                &[("build", 0), ("check", 0)],
                &[("check.json", b"{}")],
            )),
            &ctx(),
        );
        assert_eq!(unreadable.state, RunState::Partial);
        let built_unchecked = run(
            &lean,
            Some(&step(&[("build", 0), ("check", 1)], &[])),
            &ctx(),
        );
        assert_eq!(built_unchecked.state, RunState::Broken);

        let browser = expected(
            "browser",
            EvidenceKind::Test,
            "playwright",
            "browser",
            "playwright-json",
        );
        let pw: &[u8] = include_bytes!("../fixtures/probe/playwright.json");
        let b = run(
            &browser,
            Some(&step(&[("test", 1)], &[("playwright.json", pw)])),
            &ctx(),
        );
        assert_eq!(
            (b.state, b.tests.len(), b.producer_version.as_str()),
            (RunState::Complete, 4, "1.66.0")
        );
        assert_eq!(
            run(&browser, Some(&step(&[("test", 1)], &[])), &ctx()).state,
            RunState::Broken
        );
        let mut elsewhere = ctx();
        elsewhere.root = "/other".into();
        assert_eq!(
            run(
                &browser,
                Some(&step(&[("test", 1)], &[("playwright.json", pw)])),
                &elsewhere
            )
            .state,
            RunState::Partial
        );

        let scen = expected(
            "scenarios",
            EvidenceKind::Scenario,
            "gf-cli",
            "scenarios",
            "scenario-check",
        );
        let doc = |set: &str| {
            format!(
                r#"{{"schema":"grand-finale.scenario-check/v1","set":"{set}","cases":[{{"id":"a","file":"fixtures/{set}/a.json","ok":true,"failures":[]}}]}}"#
            )
        };
        let (s1, s2) = (doc("scenarios"), doc("safety"));
        let both = step(
            &[("scenarios", 0), ("safety", 0)],
            &[
                ("scenarios.json", s1.as_bytes()),
                ("safety.json", s2.as_bytes()),
            ],
        );
        let r = run(&scen, Some(&both), &ctx());
        assert_eq!((r.state, r.tests.len()), (RunState::Complete, 2));
        let half = step(
            &[("scenarios", 0)],
            &[("scenarios.json", s1.as_bytes()), ("safety.json", b"{}")],
        );
        assert_eq!(run(&scen, Some(&half), &ctx()).state, RunState::Partial);
        let none = step(&[("scenarios", 1)], &[]);
        assert_eq!(run(&scen, Some(&none), &ctx()).state, RunState::Broken);
    }

    #[test]
    fn adapters_are_named_or_refused() {
        for id in [
            "nextest-junit",
            "llvm-cov",
            "formal-check",
            "playwright-json",
            "scenario-check",
            "exit-status",
        ] {
            assert!(!Adapter::named(id).unwrap().version().is_empty());
        }
        assert_eq!(Adapter::named("guess"), None);
    }
}
