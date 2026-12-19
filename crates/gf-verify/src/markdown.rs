//! The report as GitHub Markdown: the job summary and the pull request comment.
//!
//! Every text that came from a producer (a test name, a diagnostic, a path) is escaped as text: any
//! character other than a letter, a digit, a space and `.,:;/()-'` becomes an HTML entity, so
//! nothing in it can open a link, an image, a mention, a table cell, a code span or HTML. A source
//! link is built here from the repository, the tested commit and a validated relative path.

use std::fmt::Write;

use crate::compare::{Comparison, Delta, Patch, TestDelta};
use crate::judge::Judgement;
use crate::model::{Completeness, EvidenceKind, Location, Measurement, Outcome, Report, RunState};

/// The marker the publisher finds its own comment by; one comment per pull request is updated.
pub const MARKER: &str = "<!-- grand-finale-verification -->";

/// How many failed tests and missed lines are listed before "and N more".
pub const LIST: usize = 20;

/// `text` with every character that could mean something to Markdown or HTML as an entity.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_alphanumeric() || " .,:;/()-'".contains(c) {
            out.push(c);
        } else if c == '\n' || c == '\t' {
            out.push(' ');
        } else {
            let _ = write!(out, "&#{};", c as u32);
        }
    }
    out
}

/// A link to `at` in the repository at the tested commit, its path percent-encoded so that no
/// character of it can end the link.
pub fn source_link(repository: &str, sha: &str, at: &Location) -> String {
    let mut path = String::new();
    for b in at.path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            path.push(b as char);
        } else {
            let _ = write!(path, "%{b:02X}");
        }
    }
    format!(
        "https://github.com/{repository}/blob/{sha}/{path}#L{}",
        at.line
    )
}

fn measured(m: &Measurement) -> String {
    match m {
        Measurement::Measured { covered, total: 0 } => format!("{covered} of 0"),
        Measurement::Measured { covered, total } => {
            // Integer arithmetic: tenths of a percent, rounded down, never above what was covered.
            let tenths = covered * 1000 / total;
            format!("{covered} of {total} ({}.{} %)", tenths / 10, tenths % 10)
        }
        Measurement::NotMeasured { because } => format!("not measured: {}", escape(because)),
    }
}

fn verdict(c: Completeness) -> &'static str {
    match c {
        Completeness::Passed => "Passed: every expected producer completed and nothing failed",
        Completeness::Failed => "Failed: a test, scenario or proof failed, or a producer broke",
        Completeness::Incomplete => "Incomplete: expected evidence is missing; this is not a pass",
    }
}

fn state(s: RunState) -> &'static str {
    match s {
        RunState::Complete => "complete",
        RunState::Partial => "partial",
        RunState::Broken => "broken",
        RunState::Cancelled => "cancelled",
        RunState::TimedOut => "timed out",
        RunState::Missing => "missing",
    }
}

fn kind(k: EvidenceKind) -> &'static str {
    match k {
        EvidenceKind::Test => "tests",
        EvidenceKind::Coverage => "coverage",
        EvidenceKind::Proof => "proofs",
        EvidenceKind::Compile => "compile check",
        EvidenceKind::Scenario => "scenarios",
        EvidenceKind::Benchmark => "benchmark",
    }
}

fn more(out: &mut String, shown: usize, all: usize) {
    if all > shown {
        let _ = writeln!(out, "- and {} more", all - shown);
    }
}

/// The summary of one report, with its judgement and, for a change, its comparison and patch
/// coverage. `report_url` is where the full report is served, when it is.
pub fn summary(
    report: &Report,
    judgement: &Judgement,
    digest: &str,
    comparison: Option<(&Comparison, &Patch)>,
    report_url: Option<&str>,
) -> String {
    let mut out = String::new();
    let s = &report.source;
    let _ = writeln!(
        out,
        "{MARKER}\n## Verification: {}\n",
        verdict(judgement.completeness)
    );
    let short = &s.sha[..s.sha.len().min(12)];
    let _ = writeln!(
        out,
        "Commit [`{short}`](https://github.com/{}/commit/{}){}.",
        s.repository,
        s.sha,
        if s.dirty {
            ", with uncommitted changes: not a report of that commit"
        } else {
            ""
        }
    );
    let _ = writeln!(out, "Report digest `{digest}`.\n");
    let _ = writeln!(
        out,
        "| Evidence | Producer | State | Result |\n|---|---|---|---|"
    );
    for e in &report.expected {
        let runs: Vec<_> = report.runs.iter().filter(|r| r.id == e.id).collect();
        let st = runs.first().map_or("missing", |r| state(r.state));
        let result = runs
            .first()
            .filter(|r| r.state != RunState::Missing)
            .map(|r| match r.kind {
                EvidenceKind::Coverage => r
                    .coverage
                    .as_ref()
                    .map_or("none".into(), |c| format!("lines {}", measured(&c.lines))),
                EvidenceKind::Proof => {
                    let accepted = r
                        .proofs
                        .iter()
                        .filter(|p| p.state == crate::model::ProofState::Accepted)
                        .count();
                    format!("{accepted} of {} theorems accepted", r.proofs.len())
                }
                EvidenceKind::Compile => format!(
                    "exit {}",
                    r.exit_code.map_or("none".into(), |c| c.to_string())
                ),
                _ => {
                    let n = |o: Outcome| r.tests.iter().filter(|t| t.outcome == o).count();
                    format!(
                        "{} passed, {} flaky, {} failed, {} errored, {} skipped, {} not run",
                        n(Outcome::Passed),
                        n(Outcome::Flaky),
                        n(Outcome::Failed),
                        n(Outcome::Errored),
                        n(Outcome::Skipped),
                        n(Outcome::NotRun)
                    )
                }
            })
            .unwrap_or_else(|| "no output reached the collector".into());
        let _ = writeln!(
            out,
            "| {} ({}){} | {} | {st} | {result} |",
            escape(&e.id),
            kind(e.kind),
            if e.mandatory { "" } else { ", optional" },
            escape(&e.producer)
        );
    }
    if !judgement.missing.is_empty() || !judgement.incomplete.is_empty() {
        let _ = writeln!(out, "\n### Missing or incomplete evidence\n");
        for id in &judgement.missing {
            let _ = writeln!(out, "- {}: no run", escape(id));
        }
        for (id, st) in &judgement.incomplete {
            let _ = writeln!(out, "- {}: {}", escape(id), state(*st));
        }
    }
    if !judgement.failed.is_empty() || !judgement.broken.is_empty() {
        let _ = writeln!(out, "\n### Failures\n");
        for id in &judgement.broken {
            let _ = writeln!(out, "- {}: the producer broke before testing", escape(id));
        }
        for id in judgement.failed.iter().take(LIST) {
            let test = report
                .runs
                .iter()
                .flat_map(|r| &r.tests)
                .find(|t| &t.id == id);
            let at = test.and_then(|t| t.failed_at.as_ref().or(t.defined_at.as_ref()));
            match at {
                Some(at) => {
                    let _ = writeln!(
                        out,
                        "- [{}]({})",
                        escape(id),
                        source_link(&s.repository, &s.sha, at)
                    );
                }
                None => {
                    let _ = writeln!(out, "- {}", escape(id));
                }
            }
        }
        more(
            &mut out,
            LIST.min(judgement.failed.len()),
            judgement.failed.len(),
        );
    }
    if !judgement.flaky.is_empty() {
        let _ = writeln!(
            out,
            "\n{} test(s) passed only on a retry: {}",
            judgement.flaky.len(),
            judgement
                .flaky
                .iter()
                .take(LIST)
                .map(|i| escape(i))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if let Some((c, p)) = comparison {
        let _ = writeln!(
            out,
            "\n### Against the base `{}`\n",
            &c.base_sha[..c.base_sha.len().min(12)]
        );
        let _ = writeln!(
            out,
            "Patch coverage: changed executable lines {}.",
            measured(&p.lines)
        );
        let all: usize = p.missed.values().map(Vec::len).sum();
        let mut shown = 0;
        for (path, lines) in &p.missed {
            for line in lines {
                if shown < LIST {
                    let at = Location {
                        path: path.clone(),
                        line: *line,
                    };
                    let _ = writeln!(
                        out,
                        "- not run: [{}:{line}]({})",
                        escape(path),
                        source_link(&s.repository, &s.sha, &at)
                    );
                    shown += 1;
                }
            }
        }
        more(&mut out, shown, all);
        if !p.unmeasured.is_empty() {
            let _ = writeln!(
                out,
                "\nChanged files no coverage scope measures: {}.",
                p.unmeasured.len()
            );
        }
        match &c.coverage {
            Delta::Available { changes, .. } => {
                for ch in changes {
                    let _ = writeln!(
                        out,
                        "- {}: {} before, {} now",
                        ch.metric,
                        measured(&ch.base),
                        measured(&ch.head)
                    );
                }
            }
            Delta::Unavailable { because } => {
                let _ = writeln!(out, "\nCoverage change unavailable: {}.", escape(because));
            }
        }
        match &c.tests {
            TestDelta::Available(t) => {
                let _ = writeln!(
                    out,
                    "\nTests: {} newly failing, {} fixed, {} added, {} removed.",
                    t.newly_failing.len(),
                    t.fixed.len(),
                    t.added.len(),
                    t.removed.len()
                );
                for id in t.newly_failing.iter().take(LIST) {
                    let _ = writeln!(out, "- newly failing: {}", escape(id));
                }
            }
            TestDelta::Unavailable { because } => {
                let _ = writeln!(out, "\nTest changes unavailable: {}.", escape(because));
            }
        }
    }
    let _ = writeln!(
        out,
        "\nTests, coverage, proofs and scenarios are kept apart: a proof is about the formal model, a scenario replays synthetic events, and none of them is an observation of a real delivery."
    );
    if let Some(url) = report_url {
        let _ = writeln!(out, "\n[The full report]({url})");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{Change, TestChanges};
    use crate::judge::judge;
    use crate::judge::tests::{report, run};
    use crate::model::*;
    use std::collections::BTreeMap;

    fn full() -> Report {
        let mut tests = run(
            "rust-tests",
            RunState::Complete,
            &[Outcome::Passed, Outcome::Failed, Outcome::Flaky],
        );
        tests.tests[1].name = "<img src=x onerror=alert(1)> @owner [x](y) | `c`".into();
        tests.tests[1].id = format!("nextest:s::{}", tests.tests[1].name);
        tests.tests[1].failed_at = Some(Location {
            path: "src/a (b).rs".into(),
            line: 7,
        });
        let mut cov = run("rust-coverage", RunState::Complete, &[]);
        cov.kind = EvidenceKind::Coverage;
        cov.coverage = Some(Coverage {
            scope: "s".into(),
            included: vec![],
            excluded: vec![],
            lines: Measurement::Measured {
                covered: 2,
                total: 3,
            },
            functions: Measurement::Measured {
                covered: 0,
                total: 0,
            },
            regions: Measurement::Measured {
                covered: 0,
                total: 0,
            },
            branches: Measurement::NotMeasured {
                because: "stable rustc".into(),
            },
            files: vec![],
        });
        let mut proofs = run("proofs", RunState::Complete, &[]);
        proofs.kind = EvidenceKind::Proof;
        proofs.proofs = vec![Proof {
            invariant: "INV-001".into(),
            theorem: "t".into(),
            state: ProofState::Accepted,
            gaps: vec![],
        }];
        let mut msrv = run("msrv", RunState::Broken, &[]);
        msrv.kind = EvidenceKind::Compile;
        msrv.exit_code = Some(101);
        let mut empty_cov = run("other-coverage", RunState::Partial, &[]);
        empty_cov.kind = EvidenceKind::Coverage;
        let mut no_exit = run("no-exit", RunState::Complete, &[]);
        no_exit.kind = EvidenceKind::Compile;
        no_exit.exit_code = None;
        let mut r = report(
            &[
                ("rust-tests", true),
                ("rust-coverage", true),
                ("proofs", true),
                ("msrv", true),
                ("other-coverage", true),
                ("no-exit", false),
                ("browser", true),
            ],
            vec![tests, cov, proofs, msrv, empty_cov, no_exit],
        );
        let kinds = [
            EvidenceKind::Test,
            EvidenceKind::Coverage,
            EvidenceKind::Proof,
            EvidenceKind::Compile,
            EvidenceKind::Coverage,
            EvidenceKind::Compile,
            EvidenceKind::Test,
        ];
        for (e, k) in r.expected.iter_mut().zip(kinds) {
            e.kind = k;
        }
        r
    }

    #[test]
    fn producer_text_is_escaped_and_links_are_built_from_validated_parts() {
        let r = full();
        let j = judge(&r);
        let md = summary(
            &r,
            &j,
            "sha256:00",
            None,
            Some("https://korczis.github.io/grand-finale/overeni/"),
        );
        assert!(md.starts_with(MARKER));
        assert!(md.contains("Failed: a test"));
        assert!(!md.contains("<img") && !md.contains("@owner") && !md.contains("| `c`"));
        assert!(md.contains("&#60;img"));
        assert!(md.contains(&format!(
            "https://github.com/korczis/grand-finale/blob/{}/src/a%20%28b%29.rs#L7",
            "a".repeat(40)
        )));
        assert!(md.contains("lines 2 of 3 (66.6 %)"));
        assert!(md.contains("1 of 1 theorems accepted"));
        assert!(md.contains("| msrv (compile check) | nextest | broken | exit 101 |"));
        assert!(
            md.contains("| no-exit (compile check), optional | nextest | complete | exit none |")
        );
        assert!(md.contains("other-coverage (coverage) | nextest | partial | none |"));
        assert!(
            md.contains("| browser (tests) | missing | no output reached the collector |")
                || md.contains(
                    "browser (tests) | nextest | missing | no output reached the collector |"
                )
        );
        assert!(md.contains("- browser: no run") && md.contains("- other-coverage: partial"));
        assert!(md.contains("- msrv: the producer broke before testing"));
        assert!(md.contains("passed only on a retry"));
        assert!(md.contains("[The full report](https://korczis.github.io/grand-finale/overeni/)"));
    }

    #[test]
    fn many_failures_are_cut_and_a_dirty_tree_is_said() {
        let outcomes = vec![Outcome::Failed; LIST + 3];
        let mut r = report(
            &[("a", true)],
            vec![run("a", RunState::Complete, &outcomes)],
        );
        r.runs[0].tests[0].defined_at = Some(Location {
            path: "t.rs".into(),
            line: 2,
        });
        r.source.dirty = true;
        let md = summary(&r, &judge(&r), "d", None, None);
        assert!(md.contains("- and 3 more"));
        assert!(md.contains("with uncommitted changes"));
        assert!(md.contains("/t.rs#L2"));
        let passing = report(
            &[("a", true)],
            vec![run("a", RunState::Complete, &[Outcome::Passed])],
        );
        assert!(
            summary(&passing, &judge(&passing), "d", None, None).contains("Passed: every expected")
        );
        let empty = report(&[("a", true)], vec![]);
        assert!(summary(&empty, &judge(&empty), "d", None, None)
            .contains("Incomplete: expected evidence is missing"));
    }

    #[test]
    fn the_change_is_shown_or_its_absence_explained() {
        let r = report(
            &[("a", true)],
            vec![run("a", RunState::Complete, &[Outcome::Passed])],
        );
        let missed: BTreeMap<String, Vec<u32>> =
            BTreeMap::from([("src/x.rs".to_string(), (1..=(LIST as u32 + 2)).collect())]);
        let patch = Patch {
            lines: Measurement::Measured {
                covered: 1,
                total: 23,
            },
            missed,
            unmeasured: vec!["README.md".into()],
        };
        let available = Comparison {
            base_sha: "b".repeat(40),
            head_sha: "a".repeat(40),
            coverage: Delta::Available {
                changes: vec![Change {
                    metric: "lines".into(),
                    base: Measurement::Measured {
                        covered: 1,
                        total: 2,
                    },
                    head: Measurement::Measured {
                        covered: 2,
                        total: 2,
                    },
                }],
                files: vec![],
            },
            tests: TestDelta::Available(TestChanges {
                newly_failing: vec!["x".into()],
                ..Default::default()
            }),
        };
        let md = summary(&r, &judge(&r), "d", Some((&available, &patch)), None);
        assert!(md.contains("Patch coverage: changed executable lines 1 of 23 (4.3 %)"));
        assert!(
            md.contains("- and 2 more")
                && md.contains("Changed files no coverage scope measures: 1.")
        );
        assert!(md.contains("- lines: 1 of 2 (50.0 %) before, 2 of 2 (100.0 %) now"));
        assert!(md.contains("1 newly failing") && md.contains("- newly failing: x"));
        let unavailable = Comparison {
            coverage: Delta::Unavailable {
                because: "no report exists".into(),
            },
            tests: TestDelta::Unavailable {
                because: "no report exists".into(),
            },
            ..available
        };
        let empty = Patch {
            lines: Measurement::Measured {
                covered: 0,
                total: 0,
            },
            missed: BTreeMap::new(),
            unmeasured: vec![],
        };
        let md = summary(&r, &judge(&r), "d", Some((&unavailable, &empty)), None);
        assert!(
            md.contains("lines 0 of 0")
                && md.contains("Coverage change unavailable: no report exists.")
        );
        assert!(md.contains("Test changes unavailable"));
    }

    #[test]
    fn every_state_and_kind_has_words() {
        for s in [
            RunState::Complete,
            RunState::Partial,
            RunState::Broken,
            RunState::Cancelled,
            RunState::TimedOut,
            RunState::Missing,
        ] {
            assert!(!state(s).is_empty());
        }
        for k in [
            EvidenceKind::Test,
            EvidenceKind::Coverage,
            EvidenceKind::Proof,
            EvidenceKind::Compile,
            EvidenceKind::Scenario,
            EvidenceKind::Benchmark,
        ] {
            assert!(!kind(k).is_empty());
        }
        assert_eq!(escape("a\nb\t<"), "a b &#60;");
        assert_eq!(
            measured(&Measurement::NotMeasured {
                because: "x|y".into()
            }),
            "not measured: x&#124;y"
        );
    }
}
