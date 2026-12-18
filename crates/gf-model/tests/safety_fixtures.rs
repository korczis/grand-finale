//! I0114, I0139: the fixture sessions validate, and every scenario replays to its recorded trace
//! and holds its expectations and the rules no case may break.

use gf_model::safety::alert::check_alert;
use gf_model::safety::evaluate::SafetyTrace;
use gf_model::safety::lifecycle::Phase;
use gf_model::safety::scenario::{amended, run_scenario, signed_fixture, SafetyScenario};
use gf_model::safety::session::SafetySession;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/safety")
}

fn read<T: serde::de::DeserializeOwned>(p: &Path) -> T {
    let text = std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn files(d: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(suffix))
        .collect();
    v.sort();
    v
}

fn session(name: &str) -> SafetySession {
    read(&dir().join(format!("{name}.session.json")))
}

fn scenarios(name: &str) -> Vec<SafetyScenario> {
    files(&dir().join(name), ".scenario.json")
        .iter()
        .map(|p| read(p))
        .collect()
}

fn recorded(name: &str, id: &str) -> SafetyTrace {
    read(&dir().join(name).join(format!("{id}.trace.json")))
}

#[test]
fn every_fixture_session_is_signed_and_valid() {
    for p in files(&dir(), ".session.json") {
        let s: SafetySession = read(&p);
        assert!(
            s.validate().is_empty(),
            "{}: {:?}",
            p.display(),
            s.validate()
        );
        assert_eq!(signed_fixture(s.clone()), s, "{}", p.display());
    }
}

#[test]
fn every_scenario_replays_to_its_recorded_trace() {
    for p in files(&dir(), ".session.json") {
        let name = p.file_name().unwrap().to_str().unwrap();
        let name = name.strip_suffix(".session.json").unwrap();
        let s = session(name);
        let all = scenarios(name);
        assert!(!all.is_empty(), "{name} has no scenarios");
        for sc in &all {
            let (trace, failures) = run_scenario(&s, sc).unwrap();
            assert_eq!(failures, Vec::<String>::new(), "{name}/{}", sc.id);
            assert_eq!(trace, recorded(name, &sc.id), "{name}/{}", sc.id);
            assert_eq!(run_scenario(&s, sc).unwrap().0, trace);
            for a in &trace.alerts {
                check_alert(&amended(&s, sc), a).unwrap();
            }
        }
        // every recorded trace has its scenario
        assert_eq!(files(&dir().join(name), ".trace.json").len(), all.len());
    }
}

#[test]
fn the_walk_home_has_the_ten_cases() {
    let ids: Vec<String> = scenarios("walk-home").into_iter().map(|s| s.id).collect();
    assert_eq!(
        ids,
        [
            "arrival-too-inaccurate",
            "arrives-and-confirms",
            "arrives-without-confirming",
            "conflicting-guardians",
            "delayed-check-in",
            "expiry",
            "gps-unavailable",
            "late-sample-after-expiry",
            "revoked-permission",
            "unauthorized-recipient",
        ]
    );
}

/// The moment each phase began, `HH:MM`.
fn timeline(t: &SafetyTrace) -> Vec<(String, Phase)> {
    t.transitions
        .iter()
        .map(|x| (x.at[11..16].to_string(), x.to))
        .collect()
}

#[test]
fn the_walk_home_timeline_reminds_at_15_45_and_escalates_at_15_50() {
    let t = recorded("walk-home", "arrives-without-confirming");
    assert_eq!(
        timeline(&t),
        vec![
            ("15:00".into(), Phase::Active),
            ("15:40".into(), Phase::CheckinPending),
            ("15:45".into(), Phase::Attention),
            ("15:50".into(), Phase::Escalating),
        ]
    );
    assert!(t.events.iter().any(|e| e.rule == "geo.arrival"));
}

#[test]
fn an_uncertain_state_is_never_shown_as_arrival_or_danger() {
    for id in [
        "arrival-too-inaccurate",
        "gps-unavailable",
        "revoked-permission",
    ] {
        let t = recorded("walk-home", id);
        assert!(t.events.iter().all(|e| e.rule != "geo.arrival"), "{id}");
        assert_ne!(t.phase, Phase::Resolved, "{id}");
        for a in &t.alerts {
            let text = a.render();
            assert!(text.contains("unknown"), "{id}: {text}");
            assert!(
                !text.contains("danger") || text.contains("if you believe"),
                "{id}: {text}"
            );
        }
    }
    // an unknown position pauses the session until a deadline, never alerts by itself
    let t = recorded("walk-home", "gps-unavailable");
    assert_eq!(timeline(&t)[1], ("15:20".into(), Phase::PausedUnknown));
    assert!(t
        .alerts
        .iter()
        .all(|a| a.raised_at.as_str() >= "2027-03-01T15:45:00Z"));
    // an inaccurate fix says how inaccurate it is
    let t = recorded("walk-home", "arrival-too-inaccurate");
    let parent = t.alerts.iter().find(|a| a.recipient == "parent").unwrap();
    assert!(
        parent.render().contains("within 150 m"),
        "{}",
        parent.render()
    );
}
