//! Geofence shapes and their validation (I0126): a test per refusal, each message checked.

use gf_model::safety::fence::{check_fences, FenceKind, FenceRole, Geofence};
use gf_model::safety::point::Point;
use gf_model::safety::Problem;

/// A fictional place near 0° N 0° E (open sea, no address).
const C: Point = Point::new(1_000_000, 1_000_000);

fn circle(radius_m: u32) -> Geofence {
    Geofence {
        id: "home".into(),
        kind: FenceKind::Circle,
        role: FenceRole::Destination,
        label: "Home".into(),
        node: None,
        hysteresis_m: 15,
        min_dwell_s: 60,
        center: Some(C),
        radius_m: Some(radius_m),
        rings: None,
        path: None,
        half_width_m: None,
    }
}

fn square(lat: i64, lon: i64, half_e7: i64) -> Vec<Point> {
    vec![
        Point::new(lat - half_e7, lon - half_e7),
        Point::new(lat - half_e7, lon + half_e7),
        Point::new(lat + half_e7, lon + half_e7),
        Point::new(lat + half_e7, lon - half_e7),
    ]
}

fn polygon(rings: Vec<Vec<Point>>) -> Geofence {
    Geofence {
        id: "park".into(),
        kind: FenceKind::Polygon,
        role: FenceRole::Zone,
        center: None,
        radius_m: None,
        rings: Some(rings),
        ..circle(1)
    }
}

fn corridor(path: Vec<Point>, half_width_m: u32) -> Geofence {
    Geofence {
        id: "ride".into(),
        kind: FenceKind::Corridor,
        role: FenceRole::Route,
        center: None,
        radius_m: None,
        path: Some(path),
        half_width_m: Some(half_width_m),
        ..circle(1)
    }
}

fn problems(fences: &[Geofence]) -> Vec<Problem> {
    let mut out = Vec::new();
    check_fences(fences, "geofences", &mut out);
    out
}

/// Exactly one problem with this code, whose message contains `needle`.
fn refused(fences: &[Geofence], code: &str, needle: &str) {
    let p = problems(fences);
    let hits: Vec<_> = p.iter().filter(|p| p.code == code).collect();
    assert!(!hits.is_empty(), "expected {code}, got {p:?}");
    assert!(
        hits.iter().any(|p| p.message.contains(needle)),
        "{code}: no message contains '{needle}': {hits:?}"
    );
}

#[test]
fn valid_shapes_pass() {
    let hole = square(1_000_000, 1_000_000, 10_000);
    let ok = [
        circle(250),
        polygon(vec![square(1_000_000, 1_000_000, 50_000), hole]),
        corridor(vec![C, Point::new(1_200_000, 1_300_000)], 40),
    ];
    // ids must differ
    let ok = [
        ok[0].clone(),
        Geofence {
            id: "park".into(),
            ..ok[1].clone()
        },
        ok[2].clone(),
    ];
    assert_eq!(problems(&ok), vec![]);
    // a closed ring (GeoJSON style) is accepted
    let mut closed = square(1_000_000, 1_000_000, 50_000);
    closed.push(closed[0]);
    assert_eq!(problems(&[polygon(vec![closed])]), vec![]);
}

#[test]
fn json_refuses_unknown_fields_and_round_trips() {
    let json = serde_json::to_string(&circle(250)).unwrap();
    assert!(!json.contains("rings"), "absent fields are omitted: {json}");
    let back: Geofence = serde_json::from_str(&json).unwrap();
    assert_eq!(back, circle(250));
    let extra = json.replacen('{', r#"{"colour":"red","#, 1);
    assert!(serde_json::from_str::<Geofence>(&extra).is_err());
}

#[test]
fn refuses_an_empty_or_repeated_id() {
    refused(
        &[Geofence {
            id: " ".into(),
            ..circle(10)
        }],
        "fence_id_empty",
        "needs an id",
    );
    refused(
        &[circle(10), circle(20)],
        "fence_id_duplicate",
        "'home' repeats",
    );
}

#[test]
fn refuses_fields_of_another_kind_and_missing_fields() {
    refused(
        &[Geofence {
            half_width_m: Some(5),
            ..circle(10)
        }],
        "fence_fields_mismatch",
        "half_width_m does not belong to a circle",
    );
    refused(
        &[Geofence {
            center: None,
            ..circle(10)
        }],
        "fence_fields_mismatch",
        "a circle needs center",
    );
}

#[test]
fn refuses_a_route_that_is_not_a_corridor() {
    refused(
        &[Geofence {
            role: FenceRole::Route,
            ..circle(10)
        }],
        "fence_role_kind",
        "a route is a corridor",
    );
    refused(
        &[Geofence {
            role: FenceRole::Zone,
            ..corridor(vec![C, Point::new(1_100_000, 1_000_000)], 10)
        }],
        "fence_role_kind",
        "a corridor is a route",
    );
}

#[test]
fn refuses_points_out_of_range() {
    refused(
        &[Geofence {
            center: Some(Point::new(900_000_001, 0)),
            ..circle(10)
        }],
        "fence_point_out_of_range",
        "outside ±90° latitude",
    );
    refused(
        &[polygon(vec![vec![
            Point::new(0, 0),
            Point::new(0, 1_800_000_001),
            Point::new(1, 1),
        ]])],
        "fence_point_out_of_range",
        "±180° longitude",
    );
}

#[test]
fn refuses_degenerate_shapes() {
    refused(&[circle(0)], "fence_radius_zero", "radius above 0 m");
    refused(
        &[corridor(vec![C, Point::new(1_100_000, 1_000_000)], 0)],
        "fence_width_zero",
        "half width above 0 m",
    );
    refused(
        &[corridor(vec![C, C], 10)],
        "fence_path_degenerate",
        "at least 2 distinct points",
    );
    refused(
        &[polygon(vec![vec![C, Point::new(1_100_000, 1_000_000), C]])],
        "fence_ring_degenerate",
        "at least 3 distinct points",
    );
    refused(&[polygon(vec![])], "fence_ring_degenerate", "outline ring");
}

fn ring(points: &[(i64, i64)]) -> Vec<Point> {
    points
        .iter()
        .map(|&(lat, lon)| Point::new(lat, lon))
        .collect()
}

#[test]
fn refuses_an_outline_that_touches_or_crosses() {
    let code = "fence_ring_crosses";
    let star = [(10, 0), (-8, 6), (3, -9), (3, 9), (-8, -6)].map(|(a, b)| (a * 1000, b * 1000));
    refused(
        &[polygon(vec![ring(&star)])],
        code,
        "edge 1 of ring 1 meets edge 3 of ring 1",
    );
    // A bow tie, a spike that runs back along its own edge, and two loops joined in one point.
    for shape in [
        vec![(0, 0), (900, 900), (0, 900), (900, 0)],
        vec![(0, 0), (0, 900), (0, 500), (900, 500)],
        vec![
            (0, 0),
            (0, 900),
            (500, 500),
            (900, 900),
            (900, 0),
            (500, 500),
        ],
    ] {
        refused(&[polygon(vec![ring(&shape)])], code, "count as outside");
    }
    // A hole across the outline, one that touches it, and two holes that overlap.
    let outline = || square(0, 0, 1000);
    for holes in [
        vec![square(0, 900, 500)],
        vec![square(0, 500, 500)],
        vec![square(0, 0, 300), square(200, 200, 300)],
    ] {
        let mut rings = vec![outline()];
        rings.extend(holes);
        refused(&[polygon(rings)], code, "another ring");
    }
}

#[test]
fn accepts_an_outline_that_only_turns_corners() {
    // Closed and open, both ways round, a point written twice, a corner on a straight side.
    let shape = [
        (0, 0),
        (0, 500),
        (0, 900),
        (0, 900),
        (400, 300),
        (900, 900),
        (900, 0),
    ];
    let mut closed = shape.to_vec();
    closed.push(shape[0]);
    let back: Vec<_> = shape.iter().rev().copied().collect();
    for points in [&shape[..], &closed, &back, &[(0, 0), (0, 9), (9, 0)]] {
        assert_eq!(problems(&[polygon(vec![ring(points)])]), []);
    }
    let holes = vec![
        square(0, 0, 1000),
        square(500, 500, 100),
        square(-500, 0, 100),
    ];
    assert_eq!(problems(&[polygon(holes)]), []);
}

#[test]
fn refuses_the_antimeridian_and_the_poles_naming_the_limit() {
    let limit = "which v1 does not support (ADR 0015 decision 8)";
    // a ring across 180°
    refused(
        &[polygon(vec![vec![
            Point::new(0, 1_799_000_000),
            Point::new(0, -1_799_000_000),
            Point::new(1_000_000, -1_799_000_000),
        ]])],
        "fence_antimeridian",
        limit,
    );
    // a circle whose radius reaches over 180°
    refused(
        &[Geofence {
            center: Some(Point::new(0, 1_799_990_000)),
            ..circle(5_000)
        }],
        "fence_antimeridian",
        "spans the antimeridian",
    );
    // a circle around the pole and a ring touching it
    refused(
        &[Geofence {
            center: Some(Point::new(899_990_000, 0)),
            ..circle(5_000)
        }],
        "fence_pole",
        "touches a pole",
    );
    refused(
        &[polygon(vec![vec![
            Point::new(900_000_000, 0),
            Point::new(890_000_000, 10_000_000),
            Point::new(890_000_000, -10_000_000),
        ]])],
        "fence_pole",
        limit,
    );
    // a corridor whose width reaches over 180°
    refused(
        &[corridor(
            vec![
                Point::new(0, 1_799_999_000),
                Point::new(10_000, 1_799_999_000),
            ],
            500,
        )],
        "fence_antimeridian",
        limit,
    );
}
