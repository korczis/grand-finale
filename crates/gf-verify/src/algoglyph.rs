//! AlgoGlyph conformance (`grand-finale.algorithm-conformance/v1`): for each plan fixture and each
//! architecture node that calls an AlgoGlyph algorithm, whether the engine's answer agrees with
//! AlgoGlyph's own, at a pinned AlgoGlyph revision. Read as untrusted data.
//!
//! One row is one test, `algoglyph:<algorithm>:<node>::<fixture>`. Several nodes call the same
//! algorithm on the same plan, so a row is keyed on the node, and (fixture, node) is unique.
//!
//! | verdict          | requires                          | becomes                       |
//! |------------------|-----------------------------------|-------------------------------|
//! | `agrees`         | `checks` ≥ 1, no failure          | passed                        |
//! | `disagrees`      | `checks` ≥ 1, at least a failure  | failed, the failures as text  |
//! | `not_run`        | `checks` = 0, a reason            | not run: the run is partial   |
//! | `not_applicable` | `checks` = 0, a reason            | skipped, with its reason      |
//!
//! A row that breaks its verdict's requirement is never read as what it claims: it becomes not
//! run, named in the problems, and the run is partial. `not_applicable` must come from the fixture
//! alone (the producer's own contract); this adapter cannot see the fixture and does not judge it.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::limits;
use crate::model::{Attempt, Location, Outcome, RunState, TestCase};
use crate::paths;

/// The adapter version.
pub const ADAPTER: &str = "algorithm-conformance/1";

/// The only repository whose answers this adapter reads as AlgoGlyph's.
pub const REPOSITORY: &str = "korczis/algoglyph";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Conformance {
    schema: String,
    algoglyph: Pin,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    repository: String,
    revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    fixture: String,
    algorithm: String,
    node: String,
    verdict: Verdict,
    checks: u64,
    failures: Vec<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    Agrees,
    Disagrees,
    NotRun,
    NotApplicable,
}

/// The rows as tests, the AlgoGlyph revision they were judged at, and the run's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub revision: String,
    pub state: RunState,
    pub cases: Vec<TestCase>,
    pub problems: Vec<String>,
}

/// Why a conformance result was refused as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    Json(String),
    Schema(String),
    Repository(String),
    Revision(String),
    TooManyRows,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::Json(e) => write!(f, "not a conformance result: {e}"),
            Refusal::Schema(s) => {
                write!(f, "schema {s:?}, not grand-finale.algorithm-conformance/v1")
            }
            Refusal::Repository(r) => write!(f, "answers of {r:?}, not of {REPOSITORY}"),
            Refusal::Revision(r) => write!(f, "revision {r:?} is not a full 40-hex commit"),
            Refusal::TooManyRows => write!(f, "more than {} rows", limits::CASES),
        }
    }
}

fn full_sha(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A fixture path's name: `fixtures/plans/away.plan.json` is `away`.
fn fixture_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.strip_suffix(".json").unwrap_or(file);
    stem.strip_suffix(".plan").unwrap_or(stem).to_string()
}

/// Why a row breaks its verdict's requirement, if it does.
fn broken(r: &Row) -> Option<String> {
    let reasoned = r.failures.iter().any(|f| !f.trim().is_empty());
    match r.verdict {
        Verdict::Agrees if r.checks == 0 => Some("agrees after judging no question".into()),
        Verdict::Agrees if !r.failures.is_empty() => Some("agrees and names a failure".into()),
        Verdict::Disagrees if r.checks == 0 => Some("disagrees after judging no question".into()),
        Verdict::Disagrees if !reasoned => Some("disagrees without saying where".into()),
        Verdict::NotRun | Verdict::NotApplicable if r.checks != 0 => Some(format!(
            "says it judged nothing, yet counts {} question(s)",
            r.checks
        )),
        Verdict::NotRun | Verdict::NotApplicable if !reasoned => {
            Some("judged nothing and gives no reason".into())
        }
        _ => None,
    }
}

/// Reads one conformance result.
pub fn read(json: &[u8]) -> Result<Read, Refusal> {
    if json.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(json.len()));
    }
    let c: Conformance = serde_json::from_slice(json).map_err(|e| Refusal::Json(e.to_string()))?;
    if c.schema != "grand-finale.algorithm-conformance/v1" {
        return Err(Refusal::Schema(c.schema));
    }
    if c.algoglyph.repository != REPOSITORY {
        return Err(Refusal::Repository(limits::bounded(
            &c.algoglyph.repository,
            limits::NAME_BYTES,
        )));
    }
    if !full_sha(&c.algoglyph.revision) {
        return Err(Refusal::Revision(limits::bounded(
            &c.algoglyph.revision,
            limits::NAME_BYTES,
        )));
    }
    if c.rows.len() > limits::CASES {
        return Err(Refusal::TooManyRows);
    }
    let mut state = RunState::Complete;
    let mut problems = vec![];
    let mut seen = BTreeSet::new();
    let mut cases = Vec::with_capacity(c.rows.len());
    for r in c.rows {
        let fixture = fixture_name(&r.fixture);
        let id = limits::bounded(
            &format!("algoglyph:{}:{}::{fixture}", r.algorithm, r.node),
            limits::NAME_BYTES,
        );
        if !seen.insert((r.fixture.clone(), r.node.clone())) {
            state = RunState::Partial;
            problems.push(format!("{id} appears more than once"));
            continue;
        }
        let said = limits::bounded(&r.failures.join("\n"), limits::DIAGNOSTIC_BYTES);
        let (outcome, reason, diagnostic) = match broken(&r) {
            Some(why) => {
                state = RunState::Partial;
                problems.push(format!("{id} was refused: {why}"));
                (Outcome::NotRun, Some(format!("refused: {why}")), None)
            }
            None => match r.verdict {
                Verdict::Agrees => (Outcome::Passed, None, None),
                Verdict::Disagrees => (Outcome::Failed, None, Some(said)),
                Verdict::NotRun => {
                    state = RunState::Partial;
                    (Outcome::NotRun, Some(said), None)
                }
                Verdict::NotApplicable => (Outcome::Skipped, Some(said), None),
            },
        };
        cases.push(TestCase {
            id,
            suite: limits::bounded(&r.algorithm, limits::NAME_BYTES),
            name: limits::bounded(&format!("{} on {fixture}", r.node), limits::NAME_BYTES),
            outcome,
            attempts: vec![Attempt {
                outcome,
                duration_ms: 0,
            }],
            reason,
            diagnostic,
            defined_at: paths::relative(&r.fixture).map(|path| Location { path, line: 1 }),
            failed_at: None,
        });
    }
    Ok(Read {
        revision: c.algoglyph.revision,
        state,
        cases,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn doc(rows: Value) -> Vec<u8> {
        json!({
            "schema": "grand-finale.algorithm-conformance/v1",
            "algoglyph": {"repository": REPOSITORY, "revision": "a".repeat(40)},
            "rows": rows,
        })
        .to_string()
        .into_bytes()
    }

    fn row(node: &str, verdict: &str, checks: u64, failures: &[&str]) -> Value {
        json!({"fixture": "fixtures/plans/away.plan.json", "algorithm": "dijkstra", "node": node,
               "verdict": verdict, "checks": checks, "failures": failures})
    }

    #[test]
    fn the_real_output_reads_as_incomplete_never_green() {
        let r = read(include_bytes!("../fixtures/algoglyph/conformance.json")).unwrap();
        assert_eq!(r.revision.len(), 40);
        let count = |o| r.cases.iter().filter(|c| c.outcome == o).count();
        assert_eq!(r.cases.len(), 40);
        assert_eq!(
            (
                count(Outcome::Passed),
                count(Outcome::NotRun),
                count(Outcome::Skipped)
            ),
            (14, 24, 2)
        );
        // Not run rows leave the run partial: missing evidence is never a pass.
        assert_eq!(r.state, RunState::Partial);
        assert!(r.problems.is_empty());
        let skipped = r
            .cases
            .iter()
            .find(|c| c.outcome == Outcome::Skipped)
            .unwrap();
        assert!(skipped.reason.as_deref().unwrap().contains("no effect"));
        assert!(skipped.id.starts_with("algoglyph:dijkstra:"));
        // Three nodes call dijkstra on one plan; the ids still never collide.
        let ids: BTreeSet<_> = r.cases.iter().map(|c| &c.id).collect();
        assert_eq!(ids.len(), r.cases.len());
    }

    #[test]
    fn each_verdict_becomes_its_own_outcome() {
        let r = read(&doc(json!([
            row("soonest", "agrees", 3, &[]),
            row("routes", "disagrees", 2, &["route 1 differs", "<b>x</b>"]),
            row(
                "second-opinion",
                "not_applicable",
                0,
                &["the plan has no effect"]
            ),
        ])))
        .unwrap();
        assert_eq!(r.state, RunState::Complete);
        let o: Vec<_> = r.cases.iter().map(|c| c.outcome).collect();
        assert_eq!(o, [Outcome::Passed, Outcome::Failed, Outcome::Skipped]);
        assert_eq!(r.cases[0].id, "algoglyph:dijkstra:soonest::away");
        assert_eq!(r.cases[0].name, "soonest on away");
        assert_eq!(
            r.cases[0].defined_at.as_ref().unwrap().path,
            "fixtures/plans/away.plan.json"
        );
        // Producer text is kept as text; the renderers escape it.
        assert_eq!(
            r.cases[1].diagnostic.as_deref(),
            Some("route 1 differs\n<b>x</b>")
        );
        let not_run = read(&doc(json!([row("order", "not_run", 0, &["no oracle"])]))).unwrap();
        assert_eq!(not_run.state, RunState::Partial);
        assert_eq!(not_run.cases[0].reason.as_deref(), Some("no oracle"));
    }

    #[test]
    fn a_row_that_breaks_its_verdict_is_refused_not_believed() {
        let cases = [
            (
                row("a", "agrees", 0, &[]),
                "agrees after judging no question",
            ),
            (row("b", "agrees", 1, &["x"]), "agrees and names a failure"),
            (
                row("c", "disagrees", 0, &["x"]),
                "disagrees after judging no question",
            ),
            (
                row("d", "disagrees", 1, &[" "]),
                "disagrees without saying where",
            ),
            (row("e", "not_run", 2, &["x"]), "yet counts 2 question(s)"),
            (
                row("f", "not_applicable", 0, &[]),
                "judged nothing and gives no reason",
            ),
            (
                row("g", "not_run", 0, &[""]),
                "judged nothing and gives no reason",
            ),
        ];
        for (bad, why) in cases {
            let r = read(&doc(json!([bad]))).unwrap();
            assert_eq!(r.state, RunState::Partial, "{why}");
            assert_eq!(r.cases[0].outcome, Outcome::NotRun, "{why}");
            assert!(r.problems[0].contains(why), "{:?}", r.problems);
            assert!(r.cases[0]
                .reason
                .as_deref()
                .unwrap()
                .starts_with("refused: "));
        }
    }

    #[test]
    fn a_node_twice_on_one_fixture_is_named_and_counted_once() {
        let r = read(&doc(json!([
            row("soonest", "agrees", 1, &[]),
            row("soonest", "disagrees", 1, &["x"]),
        ])))
        .unwrap();
        assert_eq!(r.cases.len(), 1);
        assert_eq!(r.state, RunState::Partial);
        assert_eq!(
            r.problems,
            ["algoglyph:dijkstra:soonest::away appears more than once"]
        );
    }

    #[test]
    fn what_is_not_a_conformance_result_is_refused() {
        assert!(matches!(read(b"{}"), Err(Refusal::Json(_))));
        let big = vec![b' '; limits::INPUT_BYTES + 1];
        assert_eq!(read(&big), Err(Refusal::TooLarge(limits::INPUT_BYTES + 1)));
        let with = |schema: &str, repo: &str, rev: &str| {
            json!({"schema": schema, "algoglyph": {"repository": repo, "revision": rev}, "rows": []})
                .to_string()
                .into_bytes()
        };
        let sha = "a".repeat(40);
        let schema = "grand-finale.algorithm-conformance/v1";
        assert_eq!(
            read(&with("x", REPOSITORY, &sha)),
            Err(Refusal::Schema("x".into()))
        );
        assert_eq!(
            read(&with(schema, "someone/else", &sha)),
            Err(Refusal::Repository("someone/else".into()))
        );
        for rev in ["main", &"A".repeat(40), &"a".repeat(39)] {
            assert_eq!(
                read(&with(schema, REPOSITORY, rev)),
                Err(Refusal::Revision(rev.to_string()))
            );
        }
        let unknown = doc(json!([row("a", "maybe", 1, &[])]));
        assert!(matches!(read(&unknown), Err(Refusal::Json(_))));
        let many = doc(Value::Array(vec![
            row("a", "agrees", 1, &[]);
            limits::CASES + 1
        ]));
        assert_eq!(read(&many), Err(Refusal::TooManyRows));
        for r in [
            Refusal::TooLarge(1),
            Refusal::Json("j".into()),
            Refusal::Schema("s".into()),
            Refusal::Repository("r".into()),
            Refusal::Revision("v".into()),
            Refusal::TooManyRows,
        ] {
            assert!(!r.to_string().is_empty());
        }
    }

    #[test]
    fn a_fixture_is_named_by_its_file() {
        assert_eq!(fixture_name("fixtures/plans/away.plan.json"), "away");
        assert_eq!(fixture_name("x.json"), "x");
        assert_eq!(fixture_name("plain"), "plain");
    }
}
