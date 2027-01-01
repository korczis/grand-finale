//! I0135: a withdrawn location permission stays withdrawn, no alert carries a position after the
//! session, and an entry that is refused later changes no alert raised before it.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::alert::{check_alert, compose, AlertEvent, LastFix};
use gf_model::safety::evaluate::{safety_evaluate, Item, SafetyEntry, SafetyTrace, SessionEvent};
use gf_model::safety::lifecycle::Phase;
use gf_model::safety::observe::ObservationKind;
use gf_model::safety::point::Point;
use gf_model::safety::session::SafetySession;
use gf_model::safety::signal::{SafetySignal, SignalKind, SAFETY_SIGNAL_SCHEMA};
use gf_model::time::{format_instant, parse_instant};
use support::*;

const MINUTE: i64 = 60;

fn geo(
    s: &SafetySession,
    seq: u64,
    minute: i64,
    kind: ObservationKind,
    fix: Option<(Point, u32)>,
) -> SafetyEntry {
    let e = observation_entry(s, "phone", seq, minute * MINUTE, kind, fix);
    SafetyEntry {
        seq: e.seq,
        at: e.at,
        item: Item::Geo(e.observation),
    }
}

fn here() -> Option<(Point, u32)> {
    Some((Point::new(1_200_000, 1_000_000), 10))
}

fn run(s: &SafetySession, log: &[SafetyEntry], minute: i64) -> SafetyTrace {
    let now = parse_instant(&s.start).unwrap() + minute * MINUTE;
    safety_evaluate(s, log, &format_instant(now)).unwrap()
}

fn located(t: &SafetyTrace) -> usize {
    t.alerts.iter().filter(|a| a.location.is_some()).count()
}

#[test]
fn a_fix_after_the_permission_was_withdrawn_is_in_no_alert() {
    let s = signed(draft());
    let fix = |seq, minute| geo(&s, seq, minute, ObservationKind::Fix, here());
    // The reader of this test sees that the alerts do carry a position while it is allowed.
    assert!(located(&run(&s, &[fix(0, 15), fix(1, 20)], 60)) > 0);
    let revoked = geo(&s, 1, 18, ObservationKind::PermissionRevoked, None);
    let t = run(&s, &[fix(0, 15), revoked, fix(2, 20)], 60);
    assert!(t.alerts.iter().any(|a| a.event == AlertEvent::Overdue));
    assert_eq!(located(&t), 0);
}

/// Leaving a route or reaching home tells where somebody is as surely as a position does.
#[test]
fn nothing_about_a_place_is_told_after_the_permission_was_withdrawn() {
    let at_home = Some((Point::new(1_000_000, 1_000_000), 10));
    let s = signed(draft());
    let fix = |seq, minute| geo(&s, seq, minute, ObservationKind::Fix, at_home);
    let arrived = |t: &SafetyTrace| t.events.iter().any(|e| e.rule == "geo.arrival");
    assert!(arrived(&run(&s, &[fix(1, 20), fix(2, 22)], 23)));
    let revoked = geo(&s, 0, 18, ObservationKind::PermissionRevoked, None);
    let t = run(&s, &[revoked, fix(1, 20), fix(2, 22)], 23);
    assert!(!arrived(&t));
    assert_eq!(t.phase, Phase::PausedUnknown);
    let refused = |e: &&SessionEvent| e.code.as_deref() == Some("geo_permission_revoked");
    assert_eq!(t.events.iter().filter(refused).count(), 2);
}

#[test]
fn a_repeated_entry_number_takes_no_position_from_an_earlier_alert() {
    let s = signed(draft());
    let first = geo(&s, 0, 0, ObservationKind::Fix, here());
    let sos = SafetyEntry {
        seq: 1,
        at: format_instant(parse_instant(&s.start).unwrap() + MINUTE),
        item: Item::Signal(
            SafetySignal {
                schema: SAFETY_SIGNAL_SCHEMA.into(),
                session: s.id.clone(),
                session_digest: s.digest(),
                kind: SignalKind::Sos,
                from: "child".into(),
                seq: 1,
                challenge: None,
                sensor: None,
                sensor_time: s.start.clone(),
                signature: String::new(),
            }
            .signed(&test_signing_key("child")),
        ),
    };
    let before = run(&s, &[first.clone(), sos.clone()], 1);
    assert!(located(&before) > 0);
    let again = geo(&s, 0, 2, ObservationKind::Fix, here());
    let after = run(&s, &[first, sos, again], 2);
    assert!(after
        .events
        .iter()
        .any(|e| e.code.as_deref() == Some("geo_duplicate_entry")));
    assert_eq!(after.alerts[..before.alerts.len()], before.alerts[..]);
}

#[test]
fn a_position_is_only_in_an_alert_of_its_session_and_after_it() {
    let s = signed(draft());
    let expiry = parse_instant(&s.expiry).unwrap();
    let fix = LastFix {
        point: Point::new(1_200_000, 1_000_000),
        accuracy_m: 10,
        at: expiry - MINUTE,
    };
    let alert = |now| compose(&s, "parent", AlertEvent::Overdue, now, None, Some(fix)).unwrap();
    let last = alert(expiry);
    assert!(last.location.is_some());
    check_alert(&s, &last).unwrap();
    assert!(alert(expiry + 1).location.is_none());
    assert!(alert(fix.at - 1).location.is_none());
    let start = parse_instant(&s.start).unwrap();
    let early = LastFix {
        at: start - 1,
        ..fix
    };
    let told = compose(&s, "parent", AlertEvent::Overdue, start, None, Some(early)).unwrap();
    assert!(told.location.is_none());
    for (raised, fixed) in [
        (format_instant(expiry + 1), format_instant(fix.at)),
        (format_instant(fix.at - 1), format_instant(fix.at)),
        (format_instant(expiry), format_instant(start - 1)),
        (format_instant(expiry), "soon".into()),
    ] {
        let mut forged = last.clone();
        forged.raised_at = raised;
        forged.location.as_mut().unwrap().at = fixed;
        let refused = check_alert(&s, &forged).unwrap_err();
        assert_eq!(refused.code, "alert_location_scope");
    }
}
