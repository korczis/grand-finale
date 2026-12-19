//! The verdict of one report, decided from its expected matrix (ADR 0023).
//!
//! - `failed` when anything failed: a test or scenario failed or errored, a proof was refused, or
//!   a producer broke before it could test (a compile error);
//! - else `incomplete` when anything is missing: a mandatory producer that never reported or did
//!   not complete, a listed test that never ran, or an empty matrix;
//! - else `passed`.
//!
//! A known failure outranks missing evidence, and the missing evidence is listed either way. A
//! flaky test passed on a retry: it counts as passed and is listed as flaky. An open proof is a
//! declared gap, listed, and neither a failure nor missing evidence.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{Completeness, Outcome, ProofState, Report, RunState};

/// What the verdict rests on: every list is sorted and names ids, never prose from a producer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Judgement {
    pub completeness: Completeness,
    /// Mandatory expectations with no run.
    pub missing: Vec<String>,
    /// Expected runs that did not complete, with their state.
    pub incomplete: Vec<(String, RunState)>,
    /// Test ids that failed or errored, and refused theorems as `proof:<invariant>`.
    pub failed: Vec<String>,
    /// Runs that broke before testing.
    pub broken: Vec<String>,
    /// Test ids that passed only on a retry.
    pub flaky: Vec<String>,
    /// Test ids listed and never run.
    pub not_run: Vec<String>,
    /// Invariants whose proof is declared open.
    pub open_proofs: Vec<String>,
    /// Runs no expectation asked for; they never count towards the verdict.
    pub unexpected: Vec<String>,
    /// Optional expectations with no run.
    pub optional_missing: Vec<String>,
    /// Test cases by outcome, over every expected run.
    pub outcomes: BTreeMap<Outcome, u64>,
}

/// Judges `report` against its own expected matrix.
pub fn judge(report: &Report) -> Judgement {
    let mut j = Judgement {
        completeness: Completeness::Passed,
        missing: vec![],
        incomplete: vec![],
        failed: vec![],
        broken: vec![],
        flaky: vec![],
        not_run: vec![],
        open_proofs: vec![],
        unexpected: vec![],
        optional_missing: vec![],
        outcomes: BTreeMap::new(),
    };
    for e in &report.expected {
        let runs: Vec<_> = report.runs.iter().filter(|r| r.id == e.id).collect();
        if runs.iter().all(|r| r.state == RunState::Missing) {
            if e.mandatory {
                j.missing.push(e.id.clone());
            } else {
                j.optional_missing.push(e.id.clone());
            }
        }
        // Every test of every run is read, even of a run that says it is missing: a failure is
        // never hidden behind a state.
        for run in runs {
            match run.state {
                RunState::Complete | RunState::Missing => {}
                RunState::Broken => j.broken.push(run.id.clone()),
                state if e.mandatory => j.incomplete.push((run.id.clone(), state)),
                _ => {}
            }
            for t in &run.tests {
                *j.outcomes.entry(t.outcome).or_default() += 1;
                match t.outcome {
                    Outcome::Failed | Outcome::Errored => j.failed.push(t.id.clone()),
                    Outcome::Flaky => j.flaky.push(t.id.clone()),
                    Outcome::NotRun => j.not_run.push(t.id.clone()),
                    Outcome::Passed | Outcome::Skipped => {}
                }
            }
            for p in &run.proofs {
                match p.state {
                    ProofState::Refused => j.failed.push(format!("proof:{}", p.invariant)),
                    ProofState::Open => j.open_proofs.push(p.invariant.clone()),
                    ProofState::Accepted => {}
                }
            }
        }
    }
    for r in &report.runs {
        if !report.expected.iter().any(|e| e.id == r.id) {
            j.unexpected.push(r.id.clone());
        }
    }
    for list in [
        &mut j.missing,
        &mut j.failed,
        &mut j.broken,
        &mut j.flaky,
        &mut j.not_run,
        &mut j.open_proofs,
        &mut j.unexpected,
        &mut j.optional_missing,
    ] {
        list.sort();
        list.dedup();
    }
    j.incomplete.sort();
    j.completeness = if !j.failed.is_empty() || !j.broken.is_empty() {
        Completeness::Failed
    } else if !j.missing.is_empty()
        || !j.incomplete.is_empty()
        || !j.not_run.is_empty()
        || report.expected.is_empty()
    {
        Completeness::Incomplete
    } else {
        Completeness::Passed
    };
    j
}

/// A GitHub check run's conclusion and title for a verdict. Only a passed report is a success; an
/// incomplete one asks for action, so a required check never reads it as green.
pub fn check_run(c: Completeness) -> (&'static str, &'static str) {
    match c {
        Completeness::Passed => (
            "success",
            "Passed: every expected producer ran and nothing failed",
        ),
        Completeness::Failed => ("failure", "Failed: a test, proof or producer failed"),
        Completeness::Incomplete => (
            "action_required",
            "Incomplete: expected evidence is missing; this is not a pass",
        ),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::*;
    use proptest::prelude::*;

    pub(crate) fn report(expected: &[(&str, bool)], runs: Vec<ProducerRun>) -> Report {
        Report {
            schema: SCHEMA.into(),
            source: Source {
                repository: "korczis/grand-finale".into(),
                sha: "a".repeat(40),
                reference: None,
                pull_request: None,
                dirty: false,
                workspace_digest: None,
            },
            execution: Execution {
                origin: Origin::Local,
                ci: None,
                platform: "test".into(),
                tools: Default::default(),
                started_ms: 0,
                ended_ms: 1,
            },
            expected: expected
                .iter()
                .map(|(id, mandatory)| Expectation {
                    id: id.to_string(),
                    kind: EvidenceKind::Test,
                    producer: "nextest".into(),
                    mandatory: *mandatory,
                })
                .collect(),
            runs,
        }
    }

    pub(crate) fn run(id: &str, state: RunState, outcomes: &[Outcome]) -> ProducerRun {
        ProducerRun {
            id: id.into(),
            kind: EvidenceKind::Test,
            producer: "nextest".into(),
            producer_version: "0.9.154".into(),
            adapter: crate::junit::ADAPTER.into(),
            state,
            exit_code: Some(0),
            artifacts: vec![],
            problems: vec![],
            tests: outcomes
                .iter()
                .enumerate()
                .map(|(i, o)| TestCase {
                    id: format!("nextest:{id}::t{i}"),
                    suite: id.into(),
                    name: format!("t{i}"),
                    outcome: *o,
                    attempts: vec![],
                    reason: None,
                    diagnostic: None,
                    defined_at: None,
                    failed_at: None,
                })
                .collect(),
            coverage: None,
            proofs: vec![],
        }
    }

    fn proof(invariant: &str, state: ProofState) -> Proof {
        Proof {
            invariant: invariant.into(),
            theorem: format!("GrandFinale.{invariant}"),
            state,
            gaps: vec![],
        }
    }

    use Outcome::*;

    #[test]
    fn only_a_passed_report_is_a_successful_check() {
        assert_eq!(check_run(Completeness::Passed).0, "success");
        assert_eq!(check_run(Completeness::Failed).0, "failure");
        let (conclusion, title) = check_run(Completeness::Incomplete);
        assert_eq!(conclusion, "action_required");
        assert!(title.contains("not a pass"));
    }

    #[test]
    fn everything_complete_and_passing_is_passed_and_flaky_is_listed() {
        let r = report(
            &[("a", true)],
            vec![run("a", RunState::Complete, &[Passed, Flaky, Skipped])],
        );
        let j = judge(&r);
        assert_eq!(j.completeness, Completeness::Passed);
        assert_eq!(j.flaky, ["nextest:a::t1"]);
        assert_eq!(
            j.outcomes,
            BTreeMap::from([(Passed, 1), (Flaky, 1), (Skipped, 1)])
        );
    }

    #[test]
    fn a_failure_outranks_missing_evidence_and_both_are_listed() {
        let r = report(
            &[("a", true), ("b", true)],
            vec![run("a", RunState::Complete, &[Failed, Errored])],
        );
        let j = judge(&r);
        assert_eq!(j.completeness, Completeness::Failed);
        assert_eq!(j.failed, ["nextest:a::t0", "nextest:a::t1"]);
        assert_eq!(j.missing, ["b"]);
    }

    #[test]
    fn missing_partial_or_unrun_evidence_is_incomplete_never_passed() {
        let missing = report(&[("a", true)], vec![]);
        assert_eq!(judge(&missing).completeness, Completeness::Incomplete);
        let declared_missing = report(&[("a", true)], vec![run("a", RunState::Missing, &[])]);
        assert_eq!(judge(&declared_missing).missing, ["a"]);
        let hiding = report(&[("a", true)], vec![run("a", RunState::Missing, &[Failed])]);
        assert_eq!(judge(&hiding).completeness, Completeness::Failed);
        for state in [RunState::Partial, RunState::Cancelled, RunState::TimedOut] {
            let j = judge(&report(&[("a", true)], vec![run("a", state, &[Passed])]));
            assert_eq!(
                (j.completeness, j.incomplete),
                (Completeness::Incomplete, vec![("a".to_string(), state)])
            );
        }
        let unrun = judge(&report(
            &[("a", true)],
            vec![run("a", RunState::Complete, &[Passed, NotRun])],
        ));
        assert_eq!(
            (unrun.completeness, unrun.not_run),
            (Completeness::Incomplete, vec!["nextest:a::t1".to_string()])
        );
        assert_eq!(
            judge(&report(&[], vec![])).completeness,
            Completeness::Incomplete
        );
    }

    #[test]
    fn a_broken_producer_is_a_failure() {
        let j = judge(&report(
            &[("a", true)],
            vec![run("a", RunState::Broken, &[])],
        ));
        assert_eq!(
            (j.completeness, j.broken),
            (Completeness::Failed, vec!["a".to_string()])
        );
    }

    #[test]
    fn optional_and_unexpected_runs_never_decide() {
        let r = report(
            &[("a", true), ("o", false)],
            vec![
                run("a", RunState::Complete, &[Passed]),
                run("x", RunState::Complete, &[Failed]),
            ],
        );
        let j = judge(&r);
        assert_eq!(j.completeness, Completeness::Passed);
        assert_eq!(
            (j.optional_missing, j.unexpected),
            (vec!["o".to_string()], vec!["x".to_string()])
        );
        let partial_optional = report(
            &[("o", false)],
            vec![run("o", RunState::Partial, &[Passed])],
        );
        assert_eq!(judge(&partial_optional).completeness, Completeness::Passed);
    }

    #[test]
    fn proofs_refused_fail_and_open_ones_are_listed() {
        let mut lean = run("lean", RunState::Complete, &[]);
        lean.proofs = vec![
            proof("INV-001", ProofState::Accepted),
            proof("INV-002", ProofState::Open),
        ];
        let j = judge(&report(&[("lean", true)], vec![lean.clone()]));
        assert_eq!(
            (j.completeness, j.open_proofs),
            (Completeness::Passed, vec!["INV-002".to_string()])
        );
        lean.proofs.push(proof("INV-003", ProofState::Refused));
        let j = judge(&report(&[("lean", true)], vec![lean]));
        assert_eq!(
            (j.completeness, j.failed),
            (Completeness::Failed, vec!["proof:INV-003".to_string()])
        );
    }

    fn outcome() -> impl Strategy<Value = Outcome> {
        prop_oneof![
            Just(Passed),
            Just(Flaky),
            Just(Failed),
            Just(Errored),
            Just(Skipped),
            Just(NotRun)
        ]
    }

    fn state() -> impl Strategy<Value = RunState> {
        prop_oneof![
            Just(RunState::Complete),
            Just(RunState::Partial),
            Just(RunState::Broken),
            Just(RunState::Cancelled),
            Just(RunState::TimedOut),
            Just(RunState::Missing)
        ]
    }

    proptest! {
        /// The verdict never depends on the order runs arrived in, a failure is never hidden, and
        /// `passed` holds only when every mandatory run completed with nothing failed or unrun.
        #[test]
        fn the_verdict_is_monotone_and_order_free(
            runs in proptest::collection::vec((0usize..4, state(), proptest::collection::vec(outcome(), 0..5)), 0..6),
            mandatory in proptest::collection::vec(any::<bool>(), 4),
            settle in any::<bool>(),
        ) {
            let ids = ["a", "b", "c", "d"];
            let expected: Vec<(&str, bool)> = ids.iter().copied().zip(mandatory.iter().copied()).collect();
            let mut built: Vec<ProducerRun> = runs.iter().map(|(i, s, o)| run(ids[*i], *s, o)).collect();
            if settle {
                // Half the cases also get a complete passing run of every id, so `passed` is reached.
                built.extend(ids.iter().map(|id| run(id, RunState::Complete, &[Passed])));
            }
            let j = judge(&report(&expected, built.clone()));
            let mut reversed = built.clone();
            reversed.reverse();
            prop_assert_eq!(&j, &judge(&report(&expected, reversed)));
            let any_failure = built.iter().any(|r| r.state == RunState::Broken
                || r.tests.iter().any(|t| matches!(t.outcome, Failed | Errored)));
            prop_assert_eq!(any_failure, j.completeness == Completeness::Failed);
            if j.completeness == Completeness::Passed {
                for (id, m) in &expected {
                    if *m {
                        let theirs: Vec<_> = built.iter().filter(|r| r.id == *id).collect();
                        prop_assert!(!theirs.is_empty());
                        prop_assert!(theirs.iter().all(|r| r.state == RunState::Complete || r.state == RunState::Missing));
                        prop_assert!(theirs.iter().any(|r| r.state == RunState::Complete));
                        prop_assert!(theirs.iter().all(|r| r.tests.iter().all(|t| t.outcome != NotRun)));
                    }
                }
            }
        }
    }
}
