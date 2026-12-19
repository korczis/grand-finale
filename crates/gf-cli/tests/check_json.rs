//! `grand-finale check --json` and `safety check --json` (I0432): the result as
//! grand-finale.scenario-check/v1, one row per case, for the verification report.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(args: &[&str]) -> (i32, Value) {
    let dir = tempdir();
    let out = dir.join("check.json");
    let status = Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .args(
            args.iter()
                .map(|a| a.replace("{out}", out.to_str().unwrap())),
        )
        .current_dir(root())
        .output()
        .unwrap()
        .status;
    let v = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    (status.code().unwrap(), v)
}

fn tempdir() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "gf-check-json-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn every_scenario_is_a_row_with_its_file() {
    let (code, v) = check(&["check", "fixtures/scenarios", "--json", "{out}"]);
    assert_eq!(code, 0);
    assert_eq!(v["schema"], "grand-finale.scenario-check/v1");
    assert_eq!(v["set"], "scenarios");
    let cases = v["cases"].as_array().unwrap();
    let files = std::fs::read_dir(root().join("fixtures/scenarios")).unwrap();
    let n = files
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .to_string_lossy()
                .ends_with(".scenario.json")
        })
        .count();
    assert_eq!(cases.len(), n);
    assert!(cases
        .iter()
        .all(|c| c["ok"] == true && c["failures"].as_array().unwrap().is_empty()));
    assert!(cases[0]["file"]
        .as_str()
        .unwrap()
        .starts_with("fixtures/scenarios/"));
}

#[test]
fn the_flag_may_come_first_and_safety_cases_are_rows_too() {
    let (code, v) = check(&["safety", "check", "--json", "{out}", "fixtures/safety"]);
    assert_eq!(code, 0);
    assert_eq!(v["set"], "safety");
    let cases = v["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    assert!(cases
        .iter()
        .all(|c| c["id"].as_str().unwrap().contains('/') && c["ok"] == true));
}

#[test]
fn a_scenario_without_an_expectation_is_a_failed_row() {
    let dir = tempdir().join("no-expect");
    let scenarios = dir.join("scenarios");
    std::fs::create_dir_all(&scenarios).unwrap();
    let plans = dir.join("plans");
    std::fs::create_dir_all(&plans).unwrap();
    let mut s: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("fixtures/scenarios/silent-release.scenario.json"))
            .unwrap(),
    )
    .unwrap();
    s.as_object_mut().unwrap().remove("expect");
    std::fs::write(scenarios.join("bare.scenario.json"), s.to_string()).unwrap();
    let plan = format!("{}.plan.json", s["plan"].as_str().unwrap());
    std::fs::copy(root().join("fixtures/plans").join(&plan), plans.join(&plan)).unwrap();
    let (code, v) = check(&["check", scenarios.to_str().unwrap(), "--json", "{out}"]);
    assert_eq!(code, 1);
    assert_eq!(v["cases"][0]["ok"], false);
    assert_eq!(
        v["cases"][0]["failures"],
        serde_json::json!(["no expectation declared"])
    );
}
