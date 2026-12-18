//! `grand-finale safety` (I0119): every recorded case of every session replays to its recorded
//! trace and digest, a changed session is refused, and what went wrong is said.

use gf_model::safety::evaluate::SafetyTrace;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/safety")
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .arg("safety")
        .args(args)
        .current_dir(fixtures().join("../.."))
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn cases() -> Vec<PathBuf> {
    let list = |d: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(d).unwrap();
        entries.map(|e| e.unwrap().path()).collect()
    };
    let folders = list(&fixtures()).into_iter().filter(|p| p.is_dir());
    let files = folders.flat_map(|d| list(&d));
    files
        .filter(|p| p.to_string_lossy().ends_with(".scenario.json"))
        .collect()
}

#[test]
fn every_case_replays_to_its_recorded_trace_and_digest() {
    let all = cases();
    for session in ["motorcycle-ride", "walk-home"] {
        assert!(all.iter().any(|p| p.parent().unwrap().ends_with(session)));
    }
    for p in &all {
        let name = p.to_str().unwrap();
        let o = run(&["simulate", name, "--json"]);
        assert!(o.status.success(), "{name}: {}", err(&o));
        let got: Value = serde_json::from_str(&out(&o)).unwrap();
        let file = name.replace(".scenario.json", ".trace.json");
        let recorded: SafetyTrace =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(got["trace"], serde_json::to_value(&recorded).unwrap());
        assert_eq!(got["trace_digest"], recorded.digest(), "{name}");
        assert_eq!(got["failures"], serde_json::json!([]), "{name}");
    }
    let o = run(&["check"]);
    assert!(o.status.success(), "{}", out(&o));
    assert!(out(&o).contains(&format!("{} case(s), 0 failed", all.len())));
}

#[test]
fn the_ride_is_told_in_the_terminal() {
    let o = run(&[
        "simulate",
        "fixtures/safety/motorcycle-ride/route-deviation.scenario.json",
    ]);
    let text = out(&o);
    for s in [
        "geo.deviation",
        "geo.return",
        "to partner at 2027-06-12T11:10:00Z",
        "SIMULATED safety alert",
        "simulated: nothing was sent",
        "phase: resolved",
        "trace sha256:",
    ] {
        assert!(text.contains(s), "{s} missing in\n{text}");
    }
}

#[test]
fn a_changed_session_is_not_replayed_and_a_mistake_is_said() {
    let dir = std::env::temp_dir().join(format!("gf-cli-safety-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("ride")).unwrap();
    let ride = fixtures().join("motorcycle-ride/route-deviation.scenario.json");
    let ride = ride.to_str().unwrap();
    let text = std::fs::read_to_string(fixtures().join("motorcycle-ride.session.json")).unwrap();
    let mut session: Value = serde_json::from_str(&text).unwrap();
    session["geofences"][0]["half_width_m"] = 100_000.into();
    let changed = dir.join("ride.session.json");
    std::fs::write(&changed, session.to_string()).unwrap();

    let o = run(&["simulate", ride, "--session", changed.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let text = out(&o);
    assert!(text.contains("session.draft") && text.contains("phase: draft"));
    assert!(text.contains("EXPECTATION FAILED") && !text.contains("SIMULATED"));

    std::fs::copy(ride, dir.join("ride/route-deviation.scenario.json")).unwrap();
    let o = run(&["check", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("1 case(s), 1 failed"), "{}", out(&o));

    session["id"] = "another-ride".into();
    std::fs::write(&changed, session.to_string()).unwrap();
    std::fs::write(dir.join("broken.json"), "{").unwrap();
    let path = |n: &str| dir.join(n).to_str().unwrap().to_string();
    for (args, why) in [
        (vec!["simulate".to_string()], "needs a scenario"),
        (
            vec!["simulate".into(), ride.into(), "--session".into()],
            "--session needs a file",
        ),
        (vec!["simulate".into(), path("broken.json")], "broken.json"),
        (
            vec![
                "simulate".into(),
                ride.into(),
                "--session".into(),
                path("broken.json"),
            ],
            "broken.json",
        ),
        (
            vec![
                "simulate".into(),
                ride.into(),
                "--session".into(),
                path("ride.session.json"),
            ],
            "scenario_session",
        ),
        (vec!["check".into(), path("ride")], "no safety cases"),
        (vec!["check".into(), path("missing")], "missing"),
    ] {
        let o = run(&args.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(o.status.code(), Some(1), "{args:?}");
        assert!(err(&o).contains(why), "{args:?}: {}", err(&o));
    }
    assert_eq!(
        run(&[]).status.code(),
        Some(2),
        "no subcommand is a usage error"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
