//! Every exception in a use case's decision table is an engine run (`registry/exceptions.toml`):
//! the use case's own scenario with a small change and the end it must reach. The generator
//! replays each one, so a page cannot claim what the engine does not do.

use super::{parse_scenario, run_scenario, Plan};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunFile {
    pub run: Vec<Run>,
}

/// One run: a scenario, what is changed in it, and the end it must reach.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub use_case: String,
    /// The exception's condition exactly as the English registry text says it.
    pub row: String,
    #[serde(default)]
    without: Vec<Map<String, Value>>,
    #[serde(default)]
    with: Vec<Value>,
    until: Option<String>,
    coordinators: Option<Value>,
    policy: Option<Policy>,
    expect: Value,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Policy {
    id: String,
    source: String,
}

/// One use case as this module needs it: its id, its scenario and the conditions of its rows.
pub struct Table<'a> {
    pub id: &'a str,
    pub scenario: &'a str,
    pub rows: Vec<&'a str>,
}

/// How the last cycle of each run ended, by (use case, row), each end once and in the order of the
/// registry. Every claim that is not backed is a problem.
pub type Ends = BTreeMap<(String, String), Vec<String>>;

pub fn replay(root: &Path, runs: &[Run], tables: &[Table]) -> (Ends, Vec<String>) {
    let mut ends = Ends::new();
    let mut problems = Vec::new();
    for r in runs {
        let name = format!("registry/exceptions.toml: {} / {}", r.use_case, r.row);
        let Some(t) = tables.iter().find(|t| t.id == r.use_case) else {
            problems.push(format!("{name}: no such use case"));
            continue;
        };
        if !t.rows.contains(&r.row.as_str()) {
            problems.push(format!("{name}: no such exception in use_cases.toml"));
            continue;
        }
        match end_of(root, t.scenario, r) {
            Ok(end) => {
                let seen = ends.entry((r.use_case.clone(), r.row.clone())).or_default();
                if !seen.contains(&end) {
                    seen.push(end);
                }
            }
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    for t in tables {
        for row in &t.rows {
            if !runs.iter().any(|r| r.use_case == t.id && &r.row == row) {
                problems.push(format!(
                    "registry/use_cases.toml: {} claims '{row}', and no run in exceptions.toml proves it",
                    t.id
                ));
            }
        }
    }
    (ends, problems)
}

/// Run one exception and say how its last cycle ended.
fn end_of(root: &Path, scenario: &str, r: &Run) -> Result<String, String> {
    let read = |file: String| -> Result<Value, String> {
        let text = std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))
    };
    let mut s = read(format!("fixtures/scenarios/{scenario}.scenario.json"))?;
    let mut plan = read(format!(
        "fixtures/plans/{}.plan.json",
        s["plan"].as_str().unwrap_or_default()
    ))?;
    let events = s["events"]
        .as_array_mut()
        .ok_or("the scenario has no events")?;
    for w in &r.without {
        let before = events.len();
        events.retain(|e| !w.iter().all(|(k, v)| e.get(k) == Some(v)));
        if events.len() == before {
            return Err(format!("`without` {} matches no event", json!(w)));
        }
    }
    // Where the run's own events start: each of them must happen, or it would prove nothing. One
    // of the scenario's may not, because what the run adds can end the cycle before it.
    let own = events.len();
    events.extend(r.with.iter().cloned());
    if let Some(u) = &r.until {
        s["until"] = json!(u);
    }
    if let Some(c) = &r.coordinators {
        s["coordinators"] = c.clone();
    }
    s["expect"] = r.expect.clone();
    if let Some(p) = &r.policy {
        let found = plan["policies"]
            .as_array_mut()
            .and_then(|all| all.iter_mut().find(|x| x["id"] == json!(p.id)))
            .ok_or_else(|| format!("the plan has no policy {}", p.id))?;
        found["source"] = json!(p.source);
    }
    let mut plan: Plan = serde_json::from_value(plan).map_err(|e| e.to_string())?;
    if r.policy.is_some() {
        // A changed policy is a changed plan, so its synthetic principal signs it again.
        let key = gf_model::crypto::test_signing_key(&plan.principal.verifier);
        plan = gf_model::validate::authorize(plan, &key);
    }
    let out = run_scenario(&plan, &parse_scenario(&s.to_string())?);
    if !out.failures.is_empty() {
        return Err(format!(
            "the engine ends otherwise: {}",
            out.failures.join("; ")
        ));
    }
    let lost = |i: usize| {
        let tag = format!("event {i}:");
        out.unmaterialized.iter().find(|u| u.starts_with(&tag))
    };
    if let Some(u) = (own..own + r.with.len()).find_map(lost) {
        return Err(format!("the run's own event never happened: {u}"));
    }
    out.trace
        .cycles
        .last()
        .map(|c| c.result.clone())
        .ok_or_else(|| "no cycle opened".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(extra: &str) -> Run {
        let text = format!(
            "use_case = \"archive-handover\"\nrow = \"Only one friend confirms\"\n{extra}\n"
        );
        toml::from_str(&text).unwrap()
    }

    /// The problems of one run over one table with one row.
    fn refused(r: Run) -> Vec<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let table = Table {
            id: "archive-handover",
            scenario: "family-archive-handover",
            rows: vec!["Only one friend confirms"],
        };
        replay(root, &[r], &[table]).1
    }

    const ONE_FRIEND: &str = r#"without = [{ do = "attest", friend = "friend.ben" }]"#;

    #[test]
    fn a_claim_the_engine_keeps_is_accepted_and_reports_its_end() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let r = run(&format!("{ONE_FRIEND}\nexpect = {{ state = \"paused\" }}"));
        let table = Table {
            id: "archive-handover",
            scenario: "family-archive-handover",
            rows: vec!["Only one friend confirms"],
        };
        let (ends, problems) = replay(root, &[r.clone(), r], &[table]);
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(ends.into_values().collect::<Vec<_>>(), [["paused"]]);
    }

    #[test]
    fn a_claim_the_engine_does_not_keep_is_refused() {
        let p = refused(run(&format!(
            "{ONE_FRIEND}\nexpect = {{ state = \"effected\" }}"
        )));
        assert!(p[0].contains("ends otherwise"), "{p:?}");
    }

    #[test]
    fn a_run_that_changes_nothing_or_never_happens_is_refused() {
        let p = refused(run(
            "without = [{ do = \"attest\", friend = \"friend.nobody\" }]\nexpect = { state = \"paused\" }",
        ));
        assert!(p[0].contains("matches no event"), "{p:?}");
        let p = refused(run(
            "with = [{ cycle = 5, after = \"1d\", do = \"confirm\", channel = \"ch.git\" }]\nexpect = { state = \"effected\" }",
        ));
        assert!(p[0].contains("never happened"), "{p:?}");
        let p = refused(run(
            "policy = { id = \"policy.none\", source = \"\" }\nexpect = { state = \"paused\" }",
        ));
        assert!(p[0].contains("no policy policy.none"), "{p:?}");
    }

    #[test]
    fn a_row_without_a_run_and_a_run_without_a_row_are_refused() {
        let mut r = run(&format!("{ONE_FRIEND}\nexpect = {{ state = \"paused\" }}"));
        r.row = "Nobody confirms".into();
        let p = refused(r.clone());
        assert!(p[0].contains("no such exception"), "{p:?}");
        assert!(
            p[1].contains("no run in exceptions.toml proves it"),
            "{p:?}"
        );
        r.use_case = "nobody".into();
        assert!(refused(r)[0].contains("no such use case"));
    }
}
