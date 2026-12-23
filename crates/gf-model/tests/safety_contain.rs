//! Inside, outside or unknown (I0127): containment does not depend on where a ring starts or which
//! way it runs, a hole is outside, and a fix whose accuracy and hysteresis band straddles the
//! boundary is always unknown.

use algoglyph_kernels::geo::trig::{cos, sin};
use gf_model::safety::contain::*;
use gf_model::safety::fence::{FenceKind, FenceRole, Geofence};
use gf_model::safety::point::Point;

/// A fictional centre near 0.1° N 0.1° E (open sea, no address).
const C: Point = Point::new(1_000_000, 1_000_000);

fn fence(kind: FenceKind) -> Geofence {
    Geofence {
        id: "f".into(),
        kind,
        role: if kind == FenceKind::Corridor {
            FenceRole::Route
        } else {
            FenceRole::Zone
        },
        label: "F".into(),
        node: None,
        hysteresis_m: 15,
        min_dwell_s: 0,
        center: None,
        radius_m: None,
        rings: None,
        path: None,
        half_width_m: None,
    }
}

fn circle(radius_m: u32) -> Geofence {
    Geofence {
        center: Some(C),
        radius_m: Some(radius_m),
        ..fence(FenceKind::Circle)
    }
}

fn polygon(rings: Vec<Vec<Point>>) -> Geofence {
    Geofence {
        rings: Some(rings),
        ..fence(FenceKind::Polygon)
    }
}

fn square(half_e7: i64) -> Vec<Point> {
    vec![
        Point::new(C.lat_e7 - half_e7, C.lon_e7 - half_e7),
        Point::new(C.lat_e7 - half_e7, C.lon_e7 + half_e7),
        Point::new(C.lat_e7 + half_e7, C.lon_e7 + half_e7),
        Point::new(C.lat_e7 + half_e7, C.lon_e7 - half_e7),
    ]
}

/// `m` metres north of the centre.
fn north(m: f64) -> Point {
    Frame::at(C).from_xy(0.0, m)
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
fn a_circle_decides_by_great_circle_distance() {
    let f = circle(100);
    let (side, m) = decide(&f, &north(50.0), 10);
    assert_eq!((side, m), (Side::Inside, 50));
    let (side, m) = decide(&f, &north(160.0), 10);
    assert_eq!((side, m), (Side::Outside, -60));
    // 20 m from the edge with 10 m accuracy and 15 m hysteresis: within the 25 m band
    assert_eq!(decide(&f, &north(80.0), 10).0, Side::Unknown);
    assert_eq!(decide(&f, &north(120.0), 10).0, Side::Unknown);
}

#[test]
fn a_hole_is_outside_and_the_ring_around_it_inside() {
    // outline ±0.005° (about 556 m), hole ±0.001° (about 111 m)
    let f = polygon(vec![square(50_000), square(10_000)]);
    let (side, m) = decide(&f, &C, 5);
    assert_eq!(side, Side::Outside, "the centre is in the hole ({m} m)");
    assert!((-112..=-110).contains(&m), "{m}");
    let (side, m) = decide(&f, &north(333.0), 5);
    assert_eq!(side, Side::Inside, "{m}");
    assert_eq!(decide(&f, &north(900.0), 5).0, Side::Outside);
}

#[test]
fn a_corridor_is_its_half_width_around_the_path() {
    let path = vec![C, Frame::at(C).from_xy(2_000.0, 0.0)];
    let f = Geofence {
        path: Some(path),
        half_width_m: Some(60),
        ..fence(FenceKind::Corridor)
    };
    let east = |x: f64, y: f64| Frame::at(C).from_xy(x, y);
    assert_eq!(decide(&f, &east(1_000.0, 10.0), 5), (Side::Inside, 50));
    assert_eq!(decide(&f, &east(1_000.0, 130.0), 5), (Side::Outside, -70));
    assert_eq!(decide(&f, &east(1_000.0, 55.0), 5).0, Side::Unknown);
    // beyond the end of the path the distance is to the end point
    assert_eq!(decide(&f, &east(2_100.0, 0.0), 5), (Side::Outside, -40));
}

#[test]
fn a_frame_round_trips_to_the_same_integer_position() {
    let frame = Frame::at(C);
    let mut rng = Lcg(3);
    for _ in 0..2_000 {
        let p = frame.from_xy(
            rng.unit() * 4_000.0 - 2_000.0,
            rng.unit() * 4_000.0 - 2_000.0,
        );
        let (x, y) = frame.to_xy(&p);
        assert_eq!(frame.from_xy(x, y), p);
    }
}

#[test]
fn containment_is_invariant_under_ring_rotation_and_reversal() {
    let mut rng = Lcg(11);
    let frame = Frame::at(C);
    for _ in 0..200 {
        // a random star-shaped ring of 5 to 12 points, 150 to 800 m from the centre
        let n = 5 + (rng.unit() * 8.0) as usize;
        let ring: Vec<Point> = (0..n)
            .map(|k| {
                let a = (k as f64 + rng.unit() * 0.8) * core::f64::consts::TAU / n as f64;
                let r = 150.0 + rng.unit() * 650.0;
                frame.from_xy(r * cos(a), r * sin(a))
            })
            .collect();
        let shift = 1 + (rng.unit() * (n - 1) as f64) as usize;
        let mut rotated = ring.clone();
        rotated.rotate_left(shift);
        let mut reversed = ring.clone();
        reversed.reverse();
        let (a, b, c) = (
            polygon(vec![ring]),
            polygon(vec![rotated]),
            polygon(vec![reversed]),
        );
        for _ in 0..50 {
            let p = frame.from_xy(rng.unit() * 1_800.0 - 900.0, rng.unit() * 1_800.0 - 900.0);
            let (ma, mb, mc) = (margin_m(&a, &p), margin_m(&b, &p), margin_m(&c, &p));
            assert!(
                (ma - mb).abs() < 1e-6 && (ma - mc).abs() < 1e-6,
                "{ma} {mb} {mc}"
            );
            if ma.abs() > 0.01 {
                assert_eq!(ma > 0.0, mb > 0.0);
                assert_eq!(ma > 0.0, mc > 0.0);
            }
        }
    }
}

#[test]
fn a_straddling_fix_is_always_unknown() {
    let mut rng = Lcg(29);
    let shapes = [
        circle(200),
        polygon(vec![square(20_000)]),
        Geofence {
            path: Some(vec![C, Frame::at(C).from_xy(800.0, 600.0)]),
            half_width_m: Some(50),
            ..fence(FenceKind::Corridor)
        },
    ];
    let mut unknown = 0;
    for f in &shapes {
        for _ in 0..3_000 {
            let p =
                Frame::at(C).from_xy(rng.unit() * 1_200.0 - 300.0, rng.unit() * 1_200.0 - 300.0);
            let accuracy = (rng.unit() * 60.0) as u32;
            let m = margin_m(f, &p);
            let band = f64::from(f.hysteresis_m + accuracy);
            let side = classify(m, f.hysteresis_m, accuracy);
            if m.abs() <= band {
                assert_eq!(side, Side::Unknown, "margin {m}, band {band}");
                unknown += 1;
            } else {
                assert_ne!(side, Side::Unknown);
                assert_eq!(side == Side::Inside, m > 0.0);
            }
        }
    }
    assert!(unknown > 100, "the sample reached the band {unknown} times");
}

#[test]
fn whole_metres_round_half_away_from_zero_and_saturate() {
    assert_eq!(whole_m(2.5), 3);
    assert_eq!(whole_m(-2.5), -3);
    assert_eq!(whole_m(-0.4), 0);
    assert_eq!(whole_m(f64::NEG_INFINITY), i64::MIN);
    assert_eq!(whole_m(f64::NAN), 0);
    // a fence without its shape reads as far outside
    assert_eq!(decide(&fence(FenceKind::Circle), &C, 0).0, Side::Outside);
    assert_eq!(decide(&fence(FenceKind::Polygon), &C, 0).0, Side::Outside);
    assert_eq!(decide(&fence(FenceKind::Corridor), &C, 0).0, Side::Outside);
    assert_eq!(
        decide(&polygon(vec![]), &C, 0).0,
        Side::Outside,
        "a polygon without rings"
    );
}
