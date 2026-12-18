//! I0114, I0139, I0115, I0141: the fixture sessions validate, and every scenario replays to its recorded trace
//! and holds its expectations and the rules no case may break.

use gf_model::safety::alert::{check_alert, AlertEvent, Certainty};
use gf_model::safety::evaluate::SafetyTrace;
use gf_model::safety::lifecycle::Phase;
use gf_model::safety::moments::{moments, raised_by};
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

/// I0181: every alert and every phase change of every recorded trace is in exactly one moment, in
/// order, and the last moment is in the phase the trace ended in.
#[test]
fn the_moments_leave_out_only_routine() {
    for p in files(&dir(), ".session.json") {
        let name = p.file_name().unwrap().to_str().unwrap();
        let name = name.strip_suffix(".session.json").unwrap();
        for sc in scenarios(name) {
            let at = format!("{name}/{}", sc.id);
            let t = recorded(name, &sc.id);
            let m = moments(&t);
            let told: Vec<_> = m.iter().flat_map(|m| &m.told).collect();
            assert_eq!(told.len(), t.alerts.len(), "{at}");
            for (told, alert) in told.iter().zip(&t.alerts) {
                assert_eq!(told.recipient, alert.recipient, "{at}");
                assert_eq!(told.event, alert.event, "{at}");
                assert_eq!(told.position.is_some(), alert.location.is_some(), "{at}");
            }
            for x in &t.transitions {
                let same =
                    |m: &&gf_model::safety::moments::Moment| m.at == x.at && m.rule == x.rule;
                assert_eq!(m.iter().filter(same).count(), 1, "{at}: {}", x.rule);
            }
            assert!(m.windows(2).all(|w| w[0].at <= w[1].at), "{at}");
            assert_eq!(m.last().unwrap().phase, t.phase, "{at}");
            let heard = m.iter().filter(|m| m.rule == "heartbeat.accepted").count();
            assert_eq!(heard, 0, "{at}");
        }
    }
    let rules: std::collections::BTreeSet<_> = AlertEvent::ALL.map(raised_by).into();
    assert_eq!(rules.len(), AlertEvent::ALL.len());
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

#[test]
fn the_motorcycle_ride_has_its_nine_outcomes() {
    let all = scenarios("motorcycle-ride");
    let ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "false-positive-cancellation",
            "late-return",
            "lost-connectivity",
            "missed-check-in",
            "no-observer-available",
            "normal-completion",
            "position-unavailable",
            "possible-incident",
            "route-deviation",
        ]
    );
    let s = session("motorcycle-ride");
    assert_eq!(s.checkin.heartbeat_s, Some(15 * 60));
    assert_eq!(s.deadlines.escalate_after_s, 10 * 60);
}

#[test]
fn lost_connectivity_reads_unknown_and_never_accident() {
    for id in ["lost-connectivity", "no-observer-available"] {
        let t = recorded("motorcycle-ride", id);
        let reached: Vec<Phase> = timeline(&t).into_iter().map(|x| x.1).collect();
        assert_eq!(reached[1], Phase::PausedUnknown, "{id}");
        assert!(!t.alerts.is_empty(), "{id}");
        for a in &t.alerts {
            assert_eq!(a.event, AlertEvent::ContactLost, "{id}");
            assert_eq!(a.certainty, Certainty::Unknown, "{id}");
            let text = a.render();
            assert!(text.contains("The cause is unknown."), "{id}: {text}");
            for word in ["accident", "crash", "incident", "injur"] {
                assert!(!text.to_lowercase().contains(word), "{id}: {text}");
            }
        }
    }
}

#[test]
fn the_ride_location_goes_only_to_the_partner() {
    for sc in scenarios("motorcycle-ride") {
        let t = recorded("motorcycle-ride", &sc.id);
        for a in t.alerts.iter().filter(|a| a.recipient != "partner") {
            assert_eq!(a.location, None, "{}", sc.id);
        }
    }
    let t = recorded("motorcycle-ride", "route-deviation");
    let told = t.alerts.iter().find(|a| a.recipient == "partner").unwrap();
    assert_eq!(told.location.as_ref().unwrap().at, "2027-06-12T11:10:00Z");
    // an incident stays a candidate, whatever the detector reports
    let t = recorded("motorcycle-ride", "possible-incident");
    for a in &t.alerts {
        assert_eq!(a.certainty, Certainty::Unconfirmed);
        assert!(a.render().contains("incident candidate"));
    }
}
