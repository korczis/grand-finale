//! The distance between two of the contract's positions (I0125). The trigonometry under it and its
//! reference table are AlgoGlyph's and are tested there (I0228).

use gf_model::safety::point::{distance_m, Point};

/// A seeded linear congruential generator: deterministic, no dependency.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 11
    }

    fn unit(&mut self) -> f64 {
        self.next() as f64 / (1u64 << 53) as f64
    }

    fn point(&mut self) -> Point {
        let lat = (self.unit() * 2.0 - 1.0) * 850_000_000.0;
        let lon = (self.unit() * 2.0 - 1.0) * 1_800_000_000.0;
        Point::new(lat as i64, lon as i64)
    }
}

#[test]
fn distance_is_zero_to_itself_symmetric_and_obeys_the_triangle_inequality() {
    let mut rng = Lcg(42);
    for _ in 0..5_000 {
        let (a, b, c) = (rng.point(), rng.point(), rng.point());
        assert!(a.in_range() && b.in_range() && c.in_range());
        assert_eq!(distance_m(&a, &a), 0.0, "{a:?}");
        assert_eq!(distance_m(&a, &b), distance_m(&b, &a), "{a:?} {b:?}");
        let (ab, bc, ac) = (distance_m(&a, &b), distance_m(&b, &c), distance_m(&a, &c));
        assert!(ac <= ab + bc + 1e-6, "{a:?} {b:?} {c:?}");
    }
}

#[test]
fn distance_matches_known_lengths() {
    // One degree of latitude on the mean sphere: 2πR/360 = 111 195.08 m.
    let one_degree = distance_m(&Point::new(0, 0), &Point::new(10_000_000, 0));
    assert!((one_degree - 111_195.08).abs() < 0.01, "{one_degree}");
    // Pole to pole is half the circumference.
    let half = distance_m(&Point::new(-900_000_000, 0), &Point::new(900_000_000, 0));
    assert!(
        (half - core::f64::consts::PI * 6_371_008.8).abs() < 1e-6,
        "{half}"
    );
    // Across the antimeridian the short way: 0.2° of longitude on the equator.
    let across = distance_m(
        &Point::new(0, 1_799_000_000),
        &Point::new(0, -1_799_000_000),
    );
    assert!((across - 22_239.02).abs() < 0.01, "{across}");
    assert!(!Point::new(900_000_001, 0).in_range());
    assert!(!Point::new(0, -1_800_000_001).in_range());
}
