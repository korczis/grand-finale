//! Whole-report validation and the report's canonical digest.
//!
//! A report is checked before anything is judged, rendered or published: identity (repository,
//! full commits, the CI run's own address), the expected matrix (unique ids, every run expected,
//! of the expected kind and producer), and every number and path it carries (unique test ids,
//! relative source paths, coverage counts that add up line by line). The digest is GF-CJ1
//! (gf-model's RFC 8785 canonical JSON, SHA-256), so the same report always has the same digest.

use std::collections::BTreeSet;

use gf_model::canonical;

use crate::limits;
use crate::model::{Coverage, FileCoverage, Measurement, Origin, Report, RunState, SCHEMA};
use crate::paths;

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|h| is_hex(h, 64))
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

fn is_repository(s: &str) -> bool {
    let ok = |p: &str| {
        !p.is_empty()
            && p.len() <= 100
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    matches!(s.split_once('/'), Some((o, n)) if ok(o) && ok(n) && !n.contains('/') && n != "." && n != "..")
}

/// Text from a producer may hold a newline or a tab, never another control character.
fn is_text(s: &str) -> bool {
    !s.chars().any(|c| c.is_control() && c != '\n' && c != '\t')
}

/// The CI run's address, derived from the repository and the run; nothing else is accepted.
pub fn run_url(repository: &str, run_id: u64, attempt: u32) -> String {
    format!("https://github.com/{repository}/actions/runs/{run_id}/attempts/{attempt}")
}

/// Every problem that makes `report` unfit to judge or publish; empty when it is valid.
pub fn validate(report: &Report) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |s: String| out.push(s);
    if report.schema != SCHEMA {
        say(format!("schema is {:?}, not {SCHEMA}", report.schema));
    }
    let s = &report.source;
    if !is_repository(&s.repository) {
        say(format!("repository {:?} is not owner/name", s.repository));
    }
    if !is_hex(&s.sha, 40) {
        say("source.sha is not a full lowercase commit".into());
    }
    if let Some(pr) = &s.pull_request {
        if !is_hex(&pr.head_sha, 40) || !is_hex(&pr.base_sha, 40) || pr.number == 0 {
            say("the pull request's number or commits are not valid".into());
        }
    }
    match (&s.workspace_digest, s.dirty) {
        (Some(d), true) if is_digest(d) => {}
        (None, false) => {}
        _ => say("a dirty tree carries a sha256 workspace digest, and a clean one none".into()),
    }
    let e = &report.execution;
    match (&e.origin, &e.ci) {
        (Origin::Local, None) => {}
        (Origin::Ci, Some(ci)) => {
            if ci.url != run_url(&s.repository, ci.run_id, ci.attempt) || ci.attempt == 0 {
                say(format!(
                    "the CI run's address {:?} is not the one its repository and run give",
                    ci.url
                ));
            }
        }
        _ => say("a CI execution names its CI run, and a local one none".into()),
    }
    if e.ended_ms < e.started_ms {
        say("the execution ended before it started".into());
    }
    let mut expected = BTreeSet::new();
    for x in &report.expected {
        if !is_slug(&x.id) || !expected.insert(x.id.as_str()) {
            say(format!("expectation id {:?} is not a unique slug", x.id));
        }
    }
    let mut tests = BTreeSet::new();
    for run in &report.runs {
        match report.expected.iter().find(|x| x.id == run.id) {
            None => say(format!("run {:?} was not expected", run.id)),
            Some(x) if x.kind != run.kind || x.producer != run.producer => say(format!(
                "run {:?} is not the kind or producer its expectation declares",
                run.id
            )),
            Some(_) => {}
        }
        if run.state == RunState::Missing
            && (!run.tests.is_empty() || run.coverage.is_some() || !run.proofs.is_empty())
        {
            say(format!(
                "run {:?} is missing and still carries evidence",
                run.id
            ));
        }
        for a in &run.artifacts {
            if !is_digest(&a.digest) || paths::relative(&a.name).is_none() {
                say(format!(
                    "run {:?} has an artifact with an invalid name or digest",
                    run.id
                ));
            }
        }
        for p in &run.problems {
            if !is_text(p) || p.len() > limits::DIAGNOSTIC_BYTES {
                say(format!(
                    "run {:?} has a problem text that is not plain or too long",
                    run.id
                ));
            }
        }
        for t in &run.tests {
            if !tests.insert(t.id.as_str()) {
                say(format!("test {:?} appears more than once", t.id));
            }
            let texts = [
                Some(&t.id),
                Some(&t.suite),
                Some(&t.name),
                t.reason.as_ref(),
                t.diagnostic.as_ref(),
            ];
            if texts.into_iter().flatten().any(|x| !is_text(x)) {
                say(format!("test {:?} carries a control character", t.id));
            }
            if t.diagnostic
                .as_ref()
                .is_some_and(|d| d.len() > limits::DIAGNOSTIC_BYTES + 32)
            {
                say(format!("test {:?} has a diagnostic past the bound", t.id));
            }
            for at in [&t.defined_at, &t.failed_at].into_iter().flatten() {
                if paths::relative(&at.path).is_none() || at.line == 0 {
                    say(format!(
                        "test {:?} points at an invalid source location",
                        t.id
                    ));
                }
            }
        }
        if let Some(c) = &run.coverage {
            coverage(c, &run.id, &mut say);
        }
    }
    if let Err(e) = digest(report) {
        say(format!("the report has no canonical digest: {e}"));
    }
    out
}

fn counts(m: &Measurement) -> Option<(u64, u64)> {
    match m {
        Measurement::Measured { covered, total } => Some((*covered, *total)),
        Measurement::NotMeasured { .. } => None,
    }
}

/// The number of lines in sorted, disjoint ranges, or `None` when they are not.
fn span(ranges: &[[u32; 2]]) -> Option<u64> {
    let mut last = 0u32;
    let mut n = 0u64;
    for [a, b] in ranges {
        if *a == 0 || a > b || *a <= last {
            return None;
        }
        n += u64::from(b - a) + 1;
        last = *b;
    }
    Some(n)
}

fn file(f: &FileCoverage, run: &str, say: &mut impl FnMut(String)) {
    if paths::relative(&f.path).is_none() {
        say(format!("run {run:?} covers a file with an invalid path"));
        return;
    }
    for m in [&f.lines, &f.functions, &f.regions] {
        if counts(m).is_some_and(|(c, t)| c > t) {
            say(format!("{}: more covered than there is", f.path));
        }
    }
    let (Some(hit), Some(missed)) = (span(&f.hit), span(&f.missed)) else {
        say(format!(
            "{}: line ranges are not sorted and disjoint",
            f.path
        ));
        return;
    };
    let mut all: Vec<[u32; 2]> = f.hit.iter().chain(&f.missed).copied().collect();
    all.sort();
    if span(&all).is_none() {
        say(format!("{}: a line is both hit and missed", f.path));
    }
    if counts(&f.lines) != Some((hit, hit + missed)) {
        say(format!(
            "{}: the line ranges do not add up to the line counts",
            f.path
        ));
    }
}

fn coverage(c: &Coverage, run: &str, say: &mut impl FnMut(String)) {
    let mut last: Option<&str> = None;
    for f in &c.files {
        if last.is_some_and(|l| l >= f.path.as_str()) {
            say(format!(
                "run {run:?}: coverage files are not sorted and unique"
            ));
        }
        last = Some(&f.path);
        file(f, run, say);
    }
    let pick: [fn(&FileCoverage) -> &Measurement; 3] =
        [|f| &f.lines, |f| &f.functions, |f| &f.regions];
    let totals = [&c.lines, &c.functions, &c.regions];
    for (pick, total) in pick.iter().zip(totals) {
        let sum = c
            .files
            .iter()
            .filter_map(|f| counts(pick(f)))
            .fold((0, 0), |(a, b), (x, y)| (a + x, b + y));
        if counts(total) != Some(sum) {
            say(format!(
                "run {run:?}: a coverage total is not the sum of its files"
            ));
        }
    }
}

/// The report's GF-CJ1 digest: `sha256:` over its RFC 8785 canonical JSON. Refused when a number
/// is past 2^53 - 1, which canonical JSON cannot carry exactly.
pub fn digest(report: &Report) -> Result<String, String> {
    let value =
        serde_json::to_value(report).expect("a report serializes: every map has string keys");
    canonical::digest_value(&value).map_err(|e| e.0)
}

/// What a publisher may act on, once a report written by untrusted code is shown to be the one
/// GitHub says its run produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trusted {
    /// The pull request to comment on, when the run was for one.
    pub pull_request: Option<u64>,
    /// The commit the producers tested (for a pull request, GitHub's merge commit).
    pub tested_sha: String,
    /// The pull request's base, whose report the coverage change is computed against.
    pub base_sha: Option<String>,
}

/// Checks a report against what the publisher knows from GitHub itself: the repository, the run
/// that triggered it and that run's head commit. Every problem is named; any one refuses it.
pub fn trusted(
    report: &Report,
    repository: &str,
    run_id: u64,
    head_sha: &str,
) -> Result<Trusted, Vec<String>> {
    let mut problems = validate(report);
    if report.source.repository != repository {
        problems.push(format!(
            "the report names another repository than {repository}"
        ));
    }
    match (&report.execution.origin, &report.execution.ci) {
        (Origin::Ci, Some(ci)) if ci.run_id == run_id => {}
        _ => problems.push(format!("the report is not of CI run {run_id}")),
    }
    let pr = report.source.pull_request.as_ref();
    let head = pr.map_or(report.source.sha.as_str(), |p| p.head_sha.as_str());
    if head != head_sha {
        problems.push(format!("the report tested another head than {head_sha}"));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Trusted {
        pull_request: pr.map(|p| p.number),
        tested_sha: report.source.sha.clone(),
        base_sha: pr.map(|p| p.base_sha.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::judge::tests::{report, run};
    use crate::model::*;

    fn valid() -> Report {
        let scope = crate::coverage::Scope {
            name: "probe".into(),
            root: "/work/probe".into(),
            included: vec![],
            excluded: vec![],
            branches_because: "stable rustc".into(),
        };
        let cov = crate::coverage::read(
            include_bytes!("../fixtures/probe/coverage.json"),
            include_bytes!("../fixtures/probe/coverage.lcov"),
            &scope,
        )
        .unwrap()
        .coverage;
        let mut tests = run("a", RunState::Complete, &[Outcome::Passed, Outcome::Failed]);
        tests.tests[1].failed_at = Some(Location {
            path: "src/lib.rs".into(),
            line: 30,
        });
        tests.artifacts = vec![Artifact {
            name: "junit.xml".into(),
            bytes: 10,
            digest: format!("sha256:{}", "0".repeat(64)),
        }];
        let mut c = run("b", RunState::Complete, &[]);
        c.coverage = Some(cov);
        report(&[("a", true), ("b", true)], vec![tests, c])
    }

    /// One change to a valid report that must be named.
    type Mutation = Box<dyn Fn(&mut Report)>;

    fn says(r: &Report, what: &str) {
        let problems = validate(r);
        assert!(
            problems.iter().any(|p| p.contains(what)),
            "{what:?} not in {problems:?}"
        );
    }

    #[test]
    fn a_valid_report_has_no_problem_and_a_stable_digest() {
        let r = valid();
        assert_eq!(validate(&r), Vec::<String>::new());
        let d = digest(&r).unwrap();
        assert!(d.starts_with("sha256:") && d.len() == 71);
        assert_eq!(digest(&r.clone()).unwrap(), d);
        let mut other = r.clone();
        other.execution.ended_ms += 1;
        assert_ne!(digest(&other).unwrap(), d);
    }

    #[test]
    fn identity_problems_are_named() {
        let cases: Vec<(&str, Mutation)> = vec![
            ("schema is", Box::new(|r| r.schema = "x".into())),
            (
                "not owner/name",
                Box::new(|r| r.source.repository = "a/b/c".into()),
            ),
            (
                "not owner/name",
                Box::new(|r| r.source.repository = "a/..".into()),
            ),
            (
                "not owner/name",
                Box::new(|r| r.source.repository = "a/".into()),
            ),
            (
                "full lowercase commit",
                Box::new(|r| r.source.sha = "A".repeat(40)),
            ),
            (
                "pull request",
                Box::new(|r| {
                    r.source.pull_request = Some(PullRequest {
                        number: 0,
                        head_sha: "a".repeat(40),
                        base_sha: "b".repeat(40),
                    })
                }),
            ),
            (
                "pull request",
                Box::new(|r| {
                    r.source.pull_request = Some(PullRequest {
                        number: 1,
                        head_sha: "x".into(),
                        base_sha: "b".repeat(40),
                    })
                }),
            ),
            ("workspace digest", Box::new(|r| r.source.dirty = true)),
            (
                "workspace digest",
                Box::new(|r| {
                    r.source.dirty = true;
                    r.source.workspace_digest = Some("sha256:00".into())
                }),
            ),
            (
                "workspace digest",
                Box::new(|r| {
                    r.source.workspace_digest = Some(format!("sha256:{}", "0".repeat(64)))
                }),
            ),
            (
                "names its CI run",
                Box::new(|r| r.execution.origin = Origin::Ci),
            ),
            ("ended before", Box::new(|r| r.execution.ended_ms = -1)),
            ("unique slug", Box::new(|r| r.expected[1].id = "a".into())),
            ("unique slug", Box::new(|r| r.expected[0].id = "-a".into())),
            ("was not expected", Box::new(|r| r.runs[0].id = "z".into())),
            (
                "kind or producer",
                Box::new(|r| r.runs[0].producer = "other".into()),
            ),
            (
                "kind or producer",
                Box::new(|r| r.runs[0].kind = EvidenceKind::Proof),
            ),
            (
                "missing and still carries",
                Box::new(|r| r.runs[0].state = RunState::Missing),
            ),
            (
                "missing and still carries",
                Box::new(|r| {
                    r.runs[1].state = RunState::Missing;
                }),
            ),
            (
                "artifact",
                Box::new(|r| r.runs[0].artifacts[0].digest = "md5:x".into()),
            ),
            (
                "artifact",
                Box::new(|r| r.runs[0].artifacts[0].name = "/etc/x".into()),
            ),
            (
                "problem text",
                Box::new(|r| r.runs[0].problems = vec!["\u{1b}[31m".into()]),
            ),
            (
                "problem text",
                Box::new(|r| r.runs[0].problems = vec!["x".repeat(limits::DIAGNOSTIC_BYTES + 1)]),
            ),
            (
                "more than once",
                Box::new(|r| r.runs[0].tests[1].id = r.runs[0].tests[0].id.clone()),
            ),
            (
                "control character",
                Box::new(|r| r.runs[0].tests[0].name = "a\u{7}".into()),
            ),
            (
                "past the bound",
                Box::new(|r| {
                    r.runs[0].tests[0].diagnostic = Some("x".repeat(limits::DIAGNOSTIC_BYTES + 33))
                }),
            ),
            (
                "source location",
                Box::new(|r| {
                    r.runs[0].tests[1].failed_at = Some(Location {
                        path: "../x".into(),
                        line: 1,
                    })
                }),
            ),
            (
                "source location",
                Box::new(|r| {
                    r.runs[0].tests[1].defined_at = Some(Location {
                        path: "x".into(),
                        line: 0,
                    })
                }),
            ),
            (
                "canonical digest",
                Box::new(|r| r.runs[0].artifacts[0].bytes = u64::MAX),
            ),
        ];
        for (what, mutate) in cases {
            let mut r = valid();
            mutate(&mut r);
            says(&r, what);
        }
    }

    #[test]
    fn a_ci_run_is_named_by_its_own_address() {
        let mut r = valid();
        r.execution.origin = Origin::Ci;
        r.execution.ci = Some(CiRun {
            run_id: 7,
            attempt: 2,
            workflow: "pages".into(),
            job: "verify".into(),
            event: "pull_request".into(),
            url: run_url("korczis/grand-finale", 7, 2),
        });
        assert_eq!(validate(&r), Vec::<String>::new());
        r.execution.ci.as_mut().unwrap().url = "https://example.com/".into();
        says(&r, "address");
        r.execution.ci.as_mut().unwrap().url = run_url("korczis/grand-finale", 7, 0);
        r.execution.ci.as_mut().unwrap().attempt = 0;
        says(&r, "address");
        r.execution.origin = Origin::Local;
        says(&r, "names its CI run");
    }

    #[test]
    fn a_publisher_trusts_only_the_run_and_head_github_names() {
        let mut r = valid();
        r.runs[0].tests[1].outcome = Outcome::Passed;
        r.execution.origin = Origin::Ci;
        r.execution.ci = Some(CiRun {
            run_id: 7,
            attempt: 1,
            workflow: "pages".into(),
            job: "report".into(),
            event: "push".into(),
            url: run_url("korczis/grand-finale", 7, 1),
        });
        let sha = r.source.sha.clone();
        assert_eq!(
            trusted(&r, "korczis/grand-finale", 7, &sha),
            Ok(Trusted {
                pull_request: None,
                tested_sha: sha.clone(),
                base_sha: None
            })
        );
        let refused = |r: &Report, repo: &str, id: u64, head: &str, what: &str| {
            let problems = trusted(r, repo, id, head).unwrap_err();
            assert!(
                problems.iter().any(|p| p.contains(what)),
                "{what:?} not in {problems:?}"
            );
        };
        refused(&r, "someone/else", 7, &sha, "another repository");
        refused(&r, "korczis/grand-finale", 8, &sha, "not of CI run 8");
        refused(
            &r,
            "korczis/grand-finale",
            7,
            &"c".repeat(40),
            "another head",
        );
        let mut local = r.clone();
        local.execution.origin = Origin::Local;
        local.execution.ci = None;
        refused(&local, "korczis/grand-finale", 7, &sha, "not of CI run 7");
        let mut invalid = r.clone();
        invalid.schema = "other".into();
        refused(&invalid, "korczis/grand-finale", 7, &sha, "schema");
        // A pull request's head is its own head commit, not the merge commit that was tested.
        let mut pr = r.clone();
        pr.source.pull_request = Some(PullRequest {
            number: 12,
            head_sha: "d".repeat(40),
            base_sha: "b".repeat(40),
        });
        assert_eq!(
            trusted(&pr, "korczis/grand-finale", 7, &"d".repeat(40)),
            Ok(Trusted {
                pull_request: Some(12),
                tested_sha: sha.clone(),
                base_sha: Some("b".repeat(40))
            })
        );
        refused(&pr, "korczis/grand-finale", 7, &sha, "another head");
    }

    #[test]
    fn coverage_that_does_not_add_up_is_named() {
        fn cov(r: &mut Report) -> &mut Coverage {
            r.runs[1].coverage.as_mut().unwrap()
        }
        let cases: Vec<(&str, Mutation)> = vec![
            (
                "invalid path",
                Box::new(|r| cov(r).files[0].path = "/abs".into()),
            ),
            (
                "more covered",
                Box::new(|r| {
                    cov(r).files[0].functions = Measurement::Measured {
                        covered: 9,
                        total: 1,
                    }
                }),
            ),
            (
                "sorted and disjoint",
                Box::new(|r| cov(r).files[0].hit.reverse()),
            ),
            (
                "sorted and disjoint",
                Box::new(|r| cov(r).files[0].missed.insert(0, [0, 0])),
            ),
            (
                "sorted and disjoint",
                Box::new(|r| cov(r).files[0].missed.insert(0, [3, 2])),
            ),
            (
                "both hit and missed",
                // Line 5 is inside the hit range [4, 8].
                Box::new(|r| cov(r).files[0].missed[0] = [5, 5]),
            ),
            (
                "add up to the line counts",
                Box::new(|r| {
                    cov(r).files[0].lines = Measurement::Measured {
                        covered: 1,
                        total: 26,
                    }
                }),
            ),
            (
                "not sorted and unique",
                Box::new(|r| {
                    let f = cov(r).files[0].clone();
                    cov(r).files.push(f)
                }),
            ),
            (
                "not the sum",
                Box::new(|r| {
                    cov(r).regions = Measurement::NotMeasured {
                        because: "x".into(),
                    }
                }),
            ),
        ];
        for (what, mutate) in cases {
            let mut r = valid();
            mutate(&mut r);
            says(&r, what);
        }
    }

    #[test]
    fn small_checks_hold() {
        assert!(
            is_slug("rust-tests")
                && !is_slug("")
                && !is_slug("a-")
                && !is_slug("A")
                && !is_slug(&"a".repeat(65))
        );
        assert!(is_text("a\n\tb") && !is_text("a\rb"));
        assert_eq!(span(&[[1, 2], [4, 4]]), Some(3));
        assert_eq!(span(&[[2, 2], [2, 3]]), None);
    }
}
