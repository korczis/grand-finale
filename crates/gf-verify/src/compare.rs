//! A head report against its base: patch coverage, the coverage change and the test changes.
//!
//! - **Patch coverage** counts the changed lines (`git diff --unified=0 <base> <head>`) that the
//!   head's coverage calls executable, and how many of them ran. A changed line no coverage scope
//!   holds is listed as unmeasured, never counted as covered or missed.
//! - **The coverage change** is computed only against a report of the exact base commit with the
//!   same scope; anything else is `unavailable`, with the reason, never a guess from another
//!   commit.
//! - **Test changes** compare outcomes by test id.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::limits;
use crate::model::{Coverage, Measurement, Outcome, Report};
use crate::paths;

/// Changed lines of the head, by repository-relative path.
pub type Changes = BTreeMap<String, BTreeSet<u32>>;

/// Why a diff was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    Hunk(usize),
    Path(usize),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => write!(
                f,
                "a diff of {n} bytes, over the {} byte bound",
                limits::INPUT_BYTES
            ),
            Refusal::Hunk(line) => write!(
                f,
                "diff line {line}: a hunk header that is not `@@ -a,b +c,d @@`"
            ),
            Refusal::Path(line) => write!(
                f,
                "diff line {line}: a path that is not repository-relative"
            ),
        }
    }
}

/// The head-side lines a `git diff --unified=0 --no-color --no-ext-diff` adds or changes.
pub fn changed_lines(diff: &str) -> Result<Changes, Refusal> {
    if diff.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(diff.len()));
    }
    let mut out = Changes::new();
    let mut current: Option<String> = None;
    // `+++ ` names a file only in a file's header: an added line `++ x` also reads `+++ x`.
    let mut header = false;
    for (i, line) in diff.lines().enumerate() {
        if line.starts_with("diff --git ") {
            header = true;
            current = None;
        } else if let Some(path) = line.strip_prefix("+++ ").filter(|_| header) {
            current = match path {
                "/dev/null" => None,
                p => {
                    let p = p.strip_prefix("b/").unwrap_or(p);
                    Some(paths::relative(p).ok_or(Refusal::Path(i + 1))?)
                }
            };
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            header = false;
            let added = rest
                .split(' ')
                .nth(1)
                .and_then(|s| s.strip_prefix('+'))
                .ok_or(Refusal::Hunk(i + 1))?;
            let (start, count) = match added.split_once(',') {
                Some((s, c)) => (s.parse::<u32>(), c.parse::<u32>()),
                None => (added.parse::<u32>(), Ok(1)),
            };
            let (Ok(start), Ok(count)) = (start, count) else {
                return Err(Refusal::Hunk(i + 1));
            };
            if let Some(path) = &current {
                let lines = out.entry(path.clone()).or_default();
                lines.extend((0..count).filter_map(|k| start.checked_add(k)));
            }
        }
    }
    out.retain(|_, lines| !lines.is_empty());
    Ok(out)
}

/// Changed lines measured by a coverage report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Patch {
    /// Changed executable lines: covered of total.
    pub lines: Measurement,
    /// Changed executable lines no test ran, by file.
    pub missed: BTreeMap<String, Vec<u32>>,
    /// Changed files the coverage scope does not hold (not Rust, or left out of the scope).
    pub unmeasured: Vec<String>,
}

fn contains(ranges: &[[u32; 2]], n: u32) -> bool {
    ranges
        .binary_search_by(|[a, b]| {
            if n < *a {
                std::cmp::Ordering::Greater
            } else if n > *b {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Patch coverage of `changes` under `coverage`.
pub fn patch(coverage: &Coverage, changes: &Changes) -> Patch {
    let (mut covered, mut total) = (0u64, 0u64);
    let mut missed = BTreeMap::new();
    let mut unmeasured = Vec::new();
    for (path, lines) in changes {
        let Ok(at) = coverage
            .files
            .binary_search_by(|f| f.path.as_str().cmp(path))
        else {
            unmeasured.push(path.clone());
            continue;
        };
        let f = &coverage.files[at];
        let mut not_run = Vec::new();
        for &n in lines {
            if contains(&f.hit, n) {
                covered += 1;
                total += 1;
            } else if contains(&f.missed, n) {
                total += 1;
                not_run.push(n);
            }
        }
        if !not_run.is_empty() {
            missed.insert(path.clone(), not_run);
        }
    }
    Patch {
        lines: Measurement::Measured { covered, total },
        missed,
        unmeasured,
    }
}

/// A metric's counts before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Change {
    pub metric: String,
    pub base: Measurement,
    pub head: Measurement,
}

/// The coverage change, or why it cannot be given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Delta {
    Available {
        changes: Vec<Change>,
        files: Vec<FileChange>,
    },
    Unavailable {
        because: String,
    },
}

/// One file whose line counts changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FileChange {
    pub path: String,
    /// Absent when the file is new or gone.
    pub base: Option<Measurement>,
    pub head: Option<Measurement>,
}

/// Tests whose outcome differs between base and head.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TestChanges {
    /// Failed or errored on the head and not on the base.
    pub newly_failing: Vec<String>,
    /// Failed or errored on the base, passed or flaky on the head.
    pub fixed: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

/// A head report against a base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Comparison {
    pub base_sha: String,
    pub head_sha: String,
    pub coverage: Delta,
    pub tests: TestDelta,
}

/// The test changes, or why they cannot be given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TestDelta {
    Available(TestChanges),
    Unavailable { because: String },
}

fn coverages(r: &Report) -> Vec<(&str, &Coverage)> {
    r.runs
        .iter()
        .filter_map(|run| run.coverage.as_ref().map(|c| (run.id.as_str(), c)))
        .collect()
}

fn delta(base: &Coverage, head: &Coverage) -> Delta {
    if (&base.scope, &base.included, &base.excluded)
        != (&head.scope, &head.included, &head.excluded)
    {
        return Delta::Unavailable {
            because: "the base was measured with another scope".into(),
        };
    }
    let changes = [
        ("lines", &base.lines, &head.lines),
        ("functions", &base.functions, &head.functions),
        ("regions", &base.regions, &head.regions),
        ("branches", &base.branches, &head.branches),
    ]
    .into_iter()
    .map(|(m, b, h)| Change {
        metric: m.into(),
        base: b.clone(),
        head: h.clone(),
    })
    .collect();
    let lines = |c: &Coverage| -> BTreeMap<String, Measurement> {
        c.files
            .iter()
            .map(|f| (f.path.clone(), f.lines.clone()))
            .collect()
    };
    let (b, h) = (lines(base), lines(head));
    let paths: BTreeSet<&String> = b.keys().chain(h.keys()).collect();
    let files = paths
        .into_iter()
        .filter(|p| b.get(*p) != h.get(*p))
        .map(|p| FileChange {
            path: p.clone(),
            base: b.get(p).cloned(),
            head: h.get(p).cloned(),
        })
        .collect();
    Delta::Available { changes, files }
}

/// Compares `head` with `base`, where `base_sha` is the exact commit the head's change starts from
/// (a pull request's base, a push's parent). `base` is the newest report known for that commit.
pub fn compare(base: Option<&Report>, head: &Report, base_sha: &str) -> Comparison {
    let usable = match base {
        None => Err(format!("no report exists for the base commit {base_sha}")),
        Some(b) if b.source.sha != base_sha => Err(format!(
            "the only base report is for {}, not the base commit {base_sha}",
            b.source.sha
        )),
        Some(b) if b.source.dirty => Err("the base report is of a dirty tree".to_string()),
        Some(b) => Ok(b),
    };
    let (coverage, tests) = match usable {
        Err(because) => (
            Delta::Unavailable {
                because: because.clone(),
            },
            TestDelta::Unavailable { because },
        ),
        Ok(b) => {
            let coverage = match (coverages(b).as_slice(), coverages(head).as_slice()) {
                ([(bid, bc)], [(hid, hc)]) if bid == hid => delta(bc, hc),
                _ => Delta::Unavailable {
                    because: "base and head do not each hold one coverage run of the same id"
                        .into(),
                },
            };
            (coverage, TestDelta::Available(test_changes(b, head)))
        }
    };
    Comparison {
        base_sha: base_sha.into(),
        head_sha: head.source.sha.clone(),
        coverage,
        tests,
    }
}

fn test_changes(base: &Report, head: &Report) -> TestChanges {
    let outcomes = |r: &Report| -> BTreeMap<String, Outcome> {
        r.runs
            .iter()
            .flat_map(|run| run.tests.iter().map(|t| (t.id.clone(), t.outcome)))
            .collect()
    };
    let (bo, ho) = (outcomes(base), outcomes(head));
    let failing = |o: &Outcome| matches!(o, Outcome::Failed | Outcome::Errored);
    let passing = |o: &Outcome| matches!(o, Outcome::Passed | Outcome::Flaky);
    let mut tests = TestChanges::default();
    for (id, h) in &ho {
        let b = bo.get(id);
        if b.is_none() {
            tests.added.push(id.clone());
        }
        if failing(h) && !b.is_some_and(failing) {
            tests.newly_failing.push(id.clone());
        }
        if b.is_some_and(failing) && passing(h) {
            tests.fixed.push(id.clone());
        }
    }
    tests.removed = bo
        .keys()
        .filter(|id| !ho.contains_key(*id))
        .cloned()
        .collect();
    tests
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::judge::tests::{report, run};
    use crate::model::{FileCoverage, RunState};

    const DIFF: &str = "diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -4,0 +5,2 @@ pub fn sign(n: i64) -> &'static str {
+++ an added line that reads like a header
+x
@@ -10 +12 @@ fn a()
-old
+new
@@ -20,3 +22,0 @@ fn b()
-gone
diff --git a/README.md b/README.md
--- a/README.md
+++ b/README.md
@@ -1 +1 @@
-a
+b
diff --git a/old.rs b/old.rs
deleted file mode 100644
--- a/old.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-x
-y
";

    #[test]
    fn a_diff_gives_the_head_lines_it_adds() {
        let c = changed_lines(DIFF).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c["src/lib.rs"], BTreeSet::from([5, 6, 12]));
        assert_eq!(c["README.md"], BTreeSet::from([1]));
    }

    #[test]
    fn a_diff_that_cannot_be_read_is_refused() {
        assert_eq!(
            changed_lines("diff --git a/x b/x\n+++ b/../x\n"),
            Err(Refusal::Path(2))
        );
        assert_eq!(changed_lines("@@ -1 @@\n"), Err(Refusal::Hunk(1)));
        assert_eq!(changed_lines("@@ -1 +a,1 @@\n"), Err(Refusal::Hunk(1)));
        let big = "x".repeat(limits::INPUT_BYTES + 1);
        assert_eq!(
            changed_lines(&big),
            Err(Refusal::TooLarge(limits::INPUT_BYTES + 1))
        );
        for r in [Refusal::TooLarge(1), Refusal::Hunk(1), Refusal::Path(1)] {
            assert!(!r.to_string().is_empty());
        }
    }

    fn file(path: &str, hit: Vec<[u32; 2]>, missed: Vec<[u32; 2]>) -> FileCoverage {
        let n = |r: &Vec<[u32; 2]>| r.iter().map(|[a, b]| u64::from(b - a + 1)).sum::<u64>();
        FileCoverage {
            path: path.into(),
            lines: Measurement::Measured {
                covered: n(&hit),
                total: n(&hit) + n(&missed),
            },
            functions: Measurement::Measured {
                covered: 0,
                total: 0,
            },
            regions: Measurement::Measured {
                covered: 0,
                total: 0,
            },
            missed,
            hit,
        }
    }

    fn coverage(files: Vec<FileCoverage>) -> Coverage {
        let m = |c, t| Measurement::Measured {
            covered: c,
            total: t,
        };
        Coverage {
            scope: "s".into(),
            included: vec![],
            excluded: vec![],
            lines: m(0, 0),
            functions: m(0, 0),
            regions: m(0, 0),
            branches: Measurement::NotMeasured {
                because: "b".into(),
            },
            files,
        }
    }

    #[test]
    fn patch_coverage_counts_only_executable_changed_lines() {
        let c = coverage(vec![file(
            "src/lib.rs",
            vec![[4, 5], [12, 12]],
            vec![[6, 6]],
        )]);
        let changes = changed_lines(DIFF).unwrap();
        let p = patch(&c, &changes);
        assert_eq!(
            p.lines,
            Measurement::Measured {
                covered: 2,
                total: 3
            }
        );
        assert_eq!(
            p.missed,
            BTreeMap::from([("src/lib.rs".to_string(), vec![6])])
        );
        assert_eq!(p.unmeasured, ["README.md"]);
        // A changed line that is not executable (a comment, a brace) counts nowhere.
        let only_comment = Changes::from([("src/lib.rs".to_string(), BTreeSet::from([100]))]);
        assert_eq!(
            patch(&c, &only_comment).lines,
            Measurement::Measured {
                covered: 0,
                total: 0
            }
        );
    }

    fn with_coverage(
        sha: char,
        files: Vec<FileCoverage>,
        outcomes: &[crate::model::Outcome],
    ) -> Report {
        let mut tests = run("a", RunState::Complete, outcomes);
        tests.coverage = Some(coverage(files));
        let mut r = report(&[("a", true)], vec![tests]);
        r.source.sha = sha.to_string().repeat(40);
        r
    }

    #[test]
    fn the_change_is_given_only_against_the_exact_base() {
        use crate::model::Outcome::*;
        let base = with_coverage(
            'b',
            vec![
                file("a.rs", vec![[1, 1]], vec![[2, 2]]),
                file("gone.rs", vec![], vec![[1, 1]]),
            ],
            &[Passed, Failed, Passed],
        );
        let head = with_coverage(
            'c',
            vec![
                file("a.rs", vec![[1, 2]], vec![]),
                file("new.rs", vec![[1, 1]], vec![]),
            ],
            &[Failed, Passed],
        );
        let b = "b".repeat(40);
        let c = compare(Some(&base), &head, &b);
        let v = serde_json::to_value(&c.coverage).unwrap();
        assert_eq!(v["state"], "available");
        assert_eq!(v["changes"].as_array().unwrap().len(), 4);
        let paths: Vec<&str> = v["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, ["a.rs", "gone.rs", "new.rs"]);
        assert!(v["files"][1]["head"].is_null());
        assert_eq!(
            c.tests,
            TestDelta::Available(TestChanges {
                newly_failing: vec!["nextest:a::t0".into()],
                fixed: vec!["nextest:a::t1".into()],
                added: vec![],
                removed: vec!["nextest:a::t2".into()],
            })
        );
        let mut grown = head.clone();
        grown.runs[0]
            .tests
            .push(run("a", RunState::Complete, &[Passed, Passed, Passed, Failed]).tests[3].clone());
        let t = serde_json::to_value(compare(Some(&base), &grown, &b).tests).unwrap();
        assert_eq!(t["state"], "available");
        assert_eq!(t["added"], serde_json::json!(["nextest:a::t3"]));
        assert_eq!(
            t["newly_failing"],
            serde_json::json!(["nextest:a::t0", "nextest:a::t3"])
        );
    }

    #[test]
    fn without_the_exact_base_the_change_is_unavailable_with_its_reason() {
        let head = with_coverage('c', vec![], &[]);
        // Both halves are unavailable, for the same reason.
        let because = |c: Comparison| {
            let v = serde_json::to_value(&c).unwrap();
            assert_eq!(
                (&v["coverage"]["state"], &v["tests"]["state"]),
                (&"unavailable".into(), &"unavailable".into())
            );
            assert_eq!(v["coverage"]["because"], v["tests"]["because"]);
            v["tests"]["because"].as_str().unwrap().to_string()
        };
        assert!(because(compare(None, &head, &"b".repeat(40))).starts_with("no report exists"));
        let other = with_coverage('d', vec![], &[]);
        assert!(
            because(compare(Some(&other), &head, &"b".repeat(40))).contains("not the base commit")
        );
        let mut dirty = with_coverage('b', vec![], &[]);
        dirty.source.dirty = true;
        assert_eq!(
            because(compare(Some(&dirty), &head, &"b".repeat(40))),
            "the base report is of a dirty tree"
        );
        let mut scoped = with_coverage('b', vec![], &[]);
        scoped.runs[0].coverage.as_mut().unwrap().scope = "other".into();
        let c = compare(Some(&scoped), &head, &"b".repeat(40));
        assert_eq!(
            c.coverage,
            Delta::Unavailable {
                because: "the base was measured with another scope".into()
            }
        );
        let mut none = with_coverage('b', vec![], &[]);
        none.runs[0].coverage = None;
        let c = compare(Some(&none), &head, &"b".repeat(40));
        assert!(matches!(c.coverage, Delta::Unavailable { .. }));
        assert!(matches!(c.tests, TestDelta::Available(_)));
    }
}
