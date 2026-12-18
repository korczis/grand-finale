//! What the geography cannot show stays unknown (I0130): a stale fix, an unavailable signal, a
//! revoked permission and an implausible jump each become their own event, at a boundary too, and
//! never an exit.

mod support;

use gf_model::safety::contain::{Frame, Side};
use gf_model::safety::fence::{FenceKind, FenceRole, Geofence};
use gf_model::safety::observe::{GeoEntry, ObservationKind};
use gf_model::safety::point::Point;
use gf_model::safety::session::SafetySession;
use gf_model::safety::track::{geo_evaluate, GeoEventKind, GeoTrace};
use gf_model::time::{format_instant, parse_instant};
use support::{draft, fix_entry, observation_entry, signed};
use GeoEventKind::*;

/// The centre of the zone (open sea near 0.1° N 0.1° E, no address).
const C: Point = Point::new(1_000_000, 1_000_000);

fn at(x: f64, y: f64) -> Point {
    Frame::at(C).from_xy(x, y)
}

/// A 200 m zone; the draft session allows fixes up to 180 s old and 15 m/s.
fn session() -> SafetySession {
    let mut s = draft();
    s.geofences = vec![Geofence {
        id: "park".into(),
        kind: FenceKind::Circle,
        role: FenceRole::Zone,
        label: "Park".into(),
        node: None,
        hysteresis_m: 15,
        min_dwell_s: 0,
        center: Some(C),
        radius_m: Some(200),
        rings: None,
        path: None,
        half_width_m: None,
    }];
    signed(s)
}

fn offset(s: &SafetySession, secs: i64) -> String {
    format_instant(parse_instant(&s.start).unwrap() + secs)
}

/// Inside, then walking to the boundary and standing on it: 15 fixes every 15 s; the smoothed
/// position is in the band from the 13th.
fn to_the_boundary(s: &SafetySession) -> Vec<GeoEntry> {
    (0..=14)
        .map(|k| {
            let y = (20.0 * k as f64).min(200.0);
            fix_entry(s, "phone", k + 1, (k as i64 + 1) * 15, at(0.0, y), 5)
        })
        .collect()
}

fn kinds(t: &GeoTrace) -> Vec<GeoEventKind> {
    t.events.iter().map(|e| e.kind).collect()
}

fn never_exits(t: &GeoTrace) {
    assert!(!kinds(t).contains(&Exit), "{:?}", kinds(t));
    assert_eq!(t.fences[0].known, Side::Inside);
    assert_eq!(t.fences[0].latest, Side::Unknown);
}

#[test]
fn a_fix_gone_stale_at_the_boundary_is_stale_not_an_exit() {
    let s = session();
    let log = to_the_boundary(&s);
    let last = 15 * 15;
    let t = geo_evaluate(&s, &log, &offset(&s, last + 600)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, Ambiguous, Stale]);
    let stale = t.events.last().unwrap();
    assert_eq!(
        (stale.seq, stale.at.clone()),
        (None, offset(&s, last + 180))
    );
    never_exits(&t);
    // exactly at the bound it is not stale yet
    let t = geo_evaluate(&s, &log, &offset(&s, last + 180)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, Ambiguous]);
}

#[test]
fn a_session_with_no_fix_goes_stale_from_its_start() {
    let s = session();
    let t = geo_evaluate(&s, &[], &offset(&s, 600)).unwrap();
    assert_eq!(kinds(&t), vec![Stale]);
    assert_eq!(t.events[0].at, offset(&s, 180));
    assert_eq!(t.fences[0].known, Side::Unknown);
}

#[test]
fn a_gap_is_reported_once_and_the_next_fix_decides_afresh() {
    let s = session();
    let mut log = to_the_boundary(&s);
    // silence for 10 minutes, then a clear fix outside: stale, then an exit on evidence
    log.push(fix_entry(&s, "phone", 16, 15 * 15 + 600, at(0.0, 600.0), 5));
    log.push(fix_entry(&s, "phone", 17, 15 * 15 + 615, at(0.0, 600.0), 5));
    let t = geo_evaluate(&s, &log, &offset(&s, 15 * 15 + 615)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, Ambiguous, Stale, Exit]);
    assert_eq!(t.fences[0].known, Side::Outside);
}

#[test]
fn an_unavailable_signal_at_the_boundary_is_unavailable_not_an_exit() {
    let s = session();
    let mut log = to_the_boundary(&s);
    log.push(observation_entry(
        &s,
        "phone",
        16,
        16 * 15,
        ObservationKind::Unavailable,
        None,
    ));
    let t = geo_evaluate(&s, &log, &offset(&s, 17 * 15)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, Ambiguous, Unavailable]);
    assert_eq!(t.events[2].observer.as_deref(), Some("phone"));
    never_exits(&t);
}

#[test]
fn a_revoked_permission_at_the_boundary_is_revoked_not_an_exit() {
    let s = session();
    let mut log = to_the_boundary(&s);
    log.push(observation_entry(
        &s,
        "phone",
        16,
        16 * 15,
        ObservationKind::PermissionRevoked,
        None,
    ));
    let t = geo_evaluate(&s, &log, &offset(&s, 17 * 15)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, Ambiguous, PermissionRevoked]);
    never_exits(&t);
}

#[test]
fn an_implausible_jump_is_rejected_not_an_exit() {
    let s = session();
    let log = vec![
        fix_entry(&s, "phone", 1, 15, at(0.0, 0.0), 5),
        // 2 km in 15 s: 133 m/s against a bound of 15 m/s
        fix_entry(&s, "phone", 2, 30, at(0.0, 2_000.0), 5),
    ];
    let t = geo_evaluate(&s, &log, &offset(&s, 30)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, ImplausibleJump]);
    assert_eq!(t.events[1].speed_mps, Some(133));
    never_exits(&t);
    // the next plausible fix inside continues the stay without a new enter
    let mut log = log;
    log.push(fix_entry(&s, "phone", 3, 45, at(0.0, 10.0), 5));
    let t = geo_evaluate(&s, &log, &offset(&s, 45)).unwrap();
    assert_eq!(kinds(&t), vec![Enter, ImplausibleJump]);
    assert_eq!(t.fences[0].latest, Side::Inside);
}

#[test]
fn a_jump_is_judged_net_of_both_accuracies() {
    let s = session();
    let log = vec![
        fix_entry(&s, "phone", 1, 15, at(0.0, 1_000.0), 100),
        // 400 m in 15 s, but 200 m of it is accuracy: 13 m/s, plausible
        fix_entry(&s, "phone", 2, 30, at(0.0, 1_400.0), 100),
        // 600 m in 15 s from the last accepted fix, 105 m of accuracy: 33 m/s, rejected
        fix_entry(&s, "phone", 3, 45, at(0.0, 2_000.0), 5),
        // judged against the last accepted fix, not the rejected one: plausible
        fix_entry(&s, "phone", 4, 45, at(0.0, 1_450.0), 5),
        // the same host second, 50 m away with 10 m of accuracy: 40 m/s
        fix_entry(&s, "phone", 5, 45, at(0.0, 1_500.0), 5),
    ];
    let t = geo_evaluate(&s, &log, &offset(&s, 45)).unwrap();
    let jumps: Vec<(u64, i64)> = t
        .events
        .iter()
        .map(|e| {
            assert_eq!(e.kind, ImplausibleJump);
            (e.seq.unwrap(), e.speed_mps.unwrap())
        })
        .collect();
    assert_eq!(jumps, vec![(3, 33), (5, 40)]);
}
