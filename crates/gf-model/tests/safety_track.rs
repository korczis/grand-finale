//! Geofence events from an observation log (I0129): synthetic tracks produce exactly the expected
//! enter, exit, dwell, arrival, deviation and ambiguous events; noise within the hysteresis band
//! never flips a side; inadmissible entries are refused with their reason; replay is deterministic
//! and the trace carries no position.

mod support;

use gf_model::crypto::test_signing_key;
use gf_model::safety::contain::{Frame, Side};
use gf_model::safety::fence::{FenceKind, FenceRole, Geofence};
use gf_model::safety::observe::GeoEntry;
use gf_model::safety::point::Point;
use gf_model::safety::session::SafetySession;
use gf_model::safety::track::*;
use gf_model::time::{format_instant, parse_instant};
use support::{draft, fix_entry, signed};

/// The centre of every synthetic fence (open sea near 0.1° N 0.1° E, no address).
const C: Point = Point::new(1_000_000, 1_000_000);
const EVERY_S: i64 = 15;
/// Walking speed: 1.4 m/s, one fix every 15 s.
const STEP_M: f64 = 21.0;

fn at(x: f64, y: f64) -> Point {
    Frame::at(C).from_xy(x, y)
}

fn circle(id: &str, role: FenceRole, radius_m: u32, min_dwell_s: u32) -> Geofence {
    Geofence {
        id: id.into(),
        kind: FenceKind::Circle,
        role,
        label: id.into(),
        node: None,
        hysteresis_m: 15,
        min_dwell_s,
        center: Some(C),
        radius_m: Some(radius_m),
        rings: None,
        path: None,
        half_width_m: None,
    }
}

fn session_with(fences: Vec<Geofence>) -> SafetySession {
    let mut s = draft();
    s.geofences = fences;
    signed(s)
}

/// One fix per position, every 15 s from the start, by the phone.
fn entries(s: &SafetySession, track: &[(f64, f64)], accuracy_m: u32) -> Vec<GeoEntry> {
    track
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            fix_entry(
                s,
                "phone",
                i as u64 + 1,
                (i as i64 + 1) * EVERY_S,
                at(x, y),
                accuracy_m,
            )
        })
        .collect()
}

/// From `from` to `to` in walking steps, both ends included.
fn walk(from: (f64, f64), to: (f64, f64)) -> Vec<(f64, f64)> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let n = ((dx * dx + dy * dy).sqrt() / STEP_M).ceil().max(1.0) as usize;
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            (from.0 + t * dx, from.1 + t * dy)
        })
        .collect()
}

fn stay(p: (f64, f64), n: usize) -> Vec<(f64, f64)> {
    vec![p; n]
}

fn offset(s: &SafetySession, secs: i64) -> String {
    format_instant(parse_instant(&s.start).unwrap() + secs)
}

fn kinds(t: &GeoTrace) -> Vec<(GeoEventKind, Option<&str>)> {
    t.events
        .iter()
        .map(|e| (e.kind, e.fence.as_deref()))
        .collect()
}

/// Evaluate at the host time of the last entry, before any fix could go stale.
fn until_last(s: &SafetySession, log: &[GeoEntry]) -> GeoTrace {
    geo_evaluate(s, log, &log.last().expect("a log").at).unwrap()
}

fn walk_home(s: &SafetySession) -> Vec<GeoEntry> {
    let mut track = walk((0.0, 300.0), (0.0, 0.0));
    track.extend(stay((0.0, 0.0), 20));
    entries(s, &track, 5)
}

#[test]
fn walking_home_enters_dwells_and_arrives() {
    let s = signed(draft());
    let t = until_last(&s, &walk_home(&s));
    use GeoEventKind::*;
    assert_eq!(
        kinds(&t),
        vec![
            (Enter, Some("home")),
            (Dwell, Some("home")),
            (Arrival, Some("home"))
        ]
    );
    let enter = parse_instant(&t.events[0].at).unwrap();
    let dwell = parse_instant(&t.events[1].at).unwrap();
    assert!(
        dwell - enter >= 60 && dwell - enter < 60 + EVERY_S,
        "{enter} {dwell}"
    );
    assert_eq!(t.events[1].at, t.events[2].at);
    assert!(t.events.iter().all(|e| e.margin_m.unwrap() > 0));
    assert_eq!(t.fences[0].known, Side::Inside);
    assert_eq!(t.admitted, 36, "16 walking fixes and 20 at home");
}

#[test]
fn a_destination_without_dwell_arrives_on_entering() {
    let s = session_with(vec![circle("home", FenceRole::Destination, 60, 0)]);
    let t = until_last(&s, &walk_home(&s));
    use GeoEventKind::*;
    assert_eq!(
        kinds(&t),
        vec![(Enter, Some("home")), (Arrival, Some("home"))]
    );
    assert_eq!(t.events[0].at, t.events[1].at);
}

#[test]
fn leaving_a_zone_exits_once_after_the_band() {
    let s = session_with(vec![circle("park", FenceRole::Zone, 200, 0)]);
    let mut track = stay((0.0, 50.0), 10);
    track.extend(walk((0.0, 50.0), (0.0, 600.0)));
    track.extend(stay((0.0, 600.0), 10));
    let t = until_last(&s, &entries(&s, &track, 5));
    use GeoEventKind::*;
    assert_eq!(
        kinds(&t),
        vec![
            (Enter, Some("park")),
            (Ambiguous, Some("park")),
            (Exit, Some("park"))
        ]
    );
    assert!(t.events[2].margin_m.unwrap() <= -20);
    assert_eq!(t.fences[0].known, Side::Outside);
}

#[test]
fn leaving_a_route_is_a_deviation() {
    let route = Geofence {
        id: "route".into(),
        kind: FenceKind::Corridor,
        role: FenceRole::Route,
        label: "Route".into(),
        node: None,
        hysteresis_m: 10,
        min_dwell_s: 0,
        center: None,
        radius_m: None,
        rings: None,
        path: Some(vec![C, at(1_500.0, 0.0)]),
        half_width_m: Some(40),
    };
    let s = session_with(vec![route]);
    let mut track = walk((0.0, 0.0), (600.0, 0.0));
    track.extend(walk((600.0, 0.0), (600.0, 250.0)));
    track.extend(stay((600.0, 250.0), 5));
    let t = until_last(&s, &entries(&s, &track, 5));
    use GeoEventKind::*;
    assert_eq!(
        kinds(&t),
        vec![
            (Enter, Some("route")),
            (Ambiguous, Some("route")),
            (Deviation, Some("route"))
        ]
    );
}

struct Lcg(u64);

impl Lcg {
    fn unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn noise_within_the_band_never_flips_a_side() {
    // band = hysteresis 15 m + accuracy 10 m = 25 m; the noise at the boundary is ±20 m
    let s = session_with(vec![circle("park", FenceRole::Zone, 200, 0)]);
    for seed in 1..=20 {
        let mut rng = Lcg(seed);
        let mut track = stay((0.0, 0.0), 5);
        track.extend(walk((0.0, 0.0), (0.0, 200.0)));
        track.extend((0..40).map(|_| (0.0, 200.0 + (rng.unit() * 2.0 - 1.0) * 20.0)));
        track.extend(walk((0.0, 200.0), (0.0, 0.0)));
        let t = until_last(&s, &entries(&s, &track, 10));
        use GeoEventKind::*;
        assert_eq!(
            kinds(&t),
            vec![(Enter, Some("park")), (Ambiguous, Some("park"))],
            "seed {seed}"
        );
        assert_eq!(t.fences[0].known, Side::Inside);
    }
}

#[test]
fn inadmissible_entries_are_refused_with_their_reason() {
    let s = signed(draft());
    let far = at(0.0, 500.0);
    let key = test_signing_key("phone");
    let first = fix_entry(&s, "phone", 1, 60, far, 5);
    let mut duplicate_seq = fix_entry(&s, "phone", 1, 61, far, 5);
    duplicate_seq.observation.nonce = "other".into();
    let mut reused_nonce = first.clone();
    reused_nonce.seq = 2;
    reused_nonce.at = offset(&s, 70);
    let mut replayed_seq = fix_entry(&s, "phone", 3, 75, far, 5);
    replayed_seq.observation.seq = 1;
    replayed_seq.observation = replayed_seq.observation.clone().signed(&key);
    let before_start = fix_entry(&s, "phone", 4, -10, far, 5);
    let out_of_order = fix_entry(&s, "phone", 5, 30, far, 5);
    let mut other_session = fix_entry(&s, "phone", 6, 90, far, 5);
    other_session.observation.session = "another-walk".into();
    other_session.observation = other_session.observation.clone().signed(&key);
    let not_yet = fix_entry(&s, "phone", 7, 900, far, 5);
    let mut bad_time = fix_entry(&s, "phone", 8, 95, far, 5);
    bad_time.at = "soon".into();
    let log = vec![
        not_yet,
        first,
        duplicate_seq,
        reused_nonce,
        replayed_seq,
        before_start,
        out_of_order,
        other_session,
        bad_time,
    ];
    let t = geo_evaluate(&s, &log, &offset(&s, 100)).unwrap();
    assert_eq!(t.admitted, 1);
    let refused: Vec<(u64, &str)> = t
        .events
        .iter()
        .map(|e| {
            assert_eq!(e.kind, GeoEventKind::Refused);
            (e.seq.unwrap(), e.code.as_deref().unwrap())
        })
        .collect();
    assert_eq!(
        refused,
        vec![
            (1, "geo_duplicate_entry"),
            (2, "geo_duplicate_nonce"),
            (3, "geo_replayed_seq"),
            (4, "geo_outside_session"),
            (5, "geo_out_of_order"),
            (6, "geo_replay_session"),
            (8, "geo_entry_instant"),
        ]
    );
}

#[test]
fn the_session_expires_and_nothing_after_it_counts() {
    let s = signed(draft());
    let expiry = parse_instant(&s.expiry).unwrap() - parse_instant(&s.start).unwrap();
    let log = vec![
        fix_entry(&s, "phone", 1, 60, at(0.0, 500.0), 5),
        fix_entry(&s, "phone", 2, expiry + 30, C, 5),
    ];
    let t = geo_evaluate(&s, &log, &offset(&s, expiry + 60)).unwrap();
    let last = t.events.last().unwrap();
    assert_eq!(
        (last.kind, last.seq, last.at.as_str()),
        (GeoEventKind::Expired, None, s.expiry.as_str())
    );
    // the fix at 60 s went stale at 240 s, then the late fix is refused
    use GeoEventKind::*;
    assert_eq!(
        t.events.iter().map(|e| e.kind).collect::<Vec<_>>(),
        vec![Stale, Refused, Expired]
    );
    assert_eq!(t.events[0].at, offset(&s, 240));
    assert_eq!(t.events[1].code.as_deref(), Some("geo_outside_session"));
}

#[test]
fn replay_is_deterministic_and_the_trace_holds_no_position() {
    let s = signed(draft());
    let log = walk_home(&s);
    let now = offset(&s, 3600);
    let a = geo_evaluate(&s, &log, &now).unwrap();
    let b = geo_evaluate(&s, &log, &now).unwrap();
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(json, serde_json::to_string(&b).unwrap());
    assert_eq!(serde_json::from_str::<GeoTrace>(&json).unwrap(), a);
    assert!(
        !json.contains("lat_e7") && !json.contains("lon_e7"),
        "{json}"
    );
    assert_eq!(a.schema, GEO_TRACE_SCHEMA);
    // the log in any order gives the same trace
    let mut shuffled = log.clone();
    shuffled.reverse();
    assert_eq!(geo_evaluate(&s, &shuffled, &now).unwrap(), a);
    // an earlier now sees a prefix of the same events
    for k in [0, 10, 18, 25] {
        let earlier = offset(&s, (k as i64 + 1) * EVERY_S);
        let p = geo_evaluate(&s, &log, &earlier).unwrap();
        assert_eq!(p.events[..], a.events[..p.events.len()], "at {earlier}");
    }
}

#[test]
fn an_invalid_session_or_now_is_refused() {
    let s = draft();
    assert!(
        geo_evaluate(&s, &[], "2027-03-01T15:10:00Z").is_err(),
        "unsigned"
    );
    let s = signed(draft());
    assert_eq!(geo_evaluate(&s, &[], "later").unwrap_err().code, "geo_now");
    let t = geo_evaluate(&s, &[], "2027-03-01T15:02:00Z").unwrap();
    assert_eq!((t.events.len(), t.admitted), (0, 0));
    assert_eq!(t.fences[0].known, Side::Unknown);
    assert_eq!(t.fences[0].since, None);
}
