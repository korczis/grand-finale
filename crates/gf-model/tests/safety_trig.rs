//! Safety Sessions tests of gf-model, one file per slice; this one: the engine's own
//! trigonometry and haversine distance (I0125).
//!
//! The reference values are hard-coded (computed once with a correctly rounding libm), so the test
//! never compares against the platform it happens to run on.

use gf_model::safety::point::{distance_m, distance_whole_m, Point};
use gf_model::safety::trig::{asin, atan, atan2, cos, sin, MAX_ERROR};

fn close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= MAX_ERROR,
        "{what}: got {got:e}, want {want:e}, error {:e}",
        (got - want).abs()
    );
}

#[test]
fn sin_and_cos_match_the_reference_table() {
    let table: &[(f64, f64, f64)] = &[
        (0.0, 0.0, 1.0),
        (0.5, 0.479_425_538_604_203, 0.877_582_561_890_372_8),
        (1.0, 0.841_470_984_807_896_5, 0.540_302_305_868_139_8),
        (2.0, 0.909_297_426_825_681_7, -0.416_146_836_547_142_4),
        (3.0, 0.141_120_008_059_867_2, -0.989_992_496_600_445_4),
        (-1.2, -0.932_039_085_967_226_3, 0.362_357_754_476_673_6),
        (6.0, -0.279_415_498_198_925_86, 0.960_170_286_650_366),
        (10.0, -0.544_021_110_889_369_8, -0.839_071_529_076_452_4),
    ];
    for &(x, s, c) in table {
        close(sin(x), s, &format!("sin({x})"));
        close(cos(x), c, &format!("cos({x})"));
    }
}

#[test]
fn inverse_functions_match_the_reference_table() {
    for &(x, want) in &[
        (0.2, 0.197_395_559_849_880_78),
        (0.5, 0.463_647_609_000_806_15),
        (1.0, core::f64::consts::FRAC_PI_4),
        (2.0, 1.107_148_717_794_090_6),
        (-3.0, -1.249_045_772_398_254_4),
    ] {
        close(atan(x), want, &format!("atan({x})"));
    }
    for &(x, want) in &[
        (0.1, 0.100_167_421_161_559_8),
        (0.5, 0.523_598_775_598_298_8),
        (0.9, 1.119_769_514_998_634_2),
        (-0.7, -0.775_397_496_610_753),
        (1.0, core::f64::consts::FRAC_PI_2),
    ] {
        close(asin(x), want, &format!("asin({x})"));
    }
    close(atan2(1.0, -1.0), 2.356_194_490_192_345, "atan2(1, -1)");
    close(atan2(-1.0, -1.0), -2.356_194_490_192_345, "atan2(-1, -1)");
    close(atan2(1.0, 0.0), core::f64::consts::FRAC_PI_2, "atan2(1, 0)");
    close(
        atan2(-1.0, 0.0),
        -core::f64::consts::FRAC_PI_2,
        "atan2(-1, 0)",
    );
    close(atan2(0.0, 0.0), 0.0, "atan2(0, 0)");
    assert!(atan(f64::NAN).is_nan());
}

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
fn sin_squared_plus_cos_squared_is_one() {
    let mut rng = Lcg(0x5eed);
    for _ in 0..10_000 {
        let x = rng.unit() * 200.0 - 100.0;
        let (s, c) = (sin(x), cos(x));
        assert!((s * s + c * c - 1.0).abs() < 4.0 * MAX_ERROR, "x = {x}");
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
    assert_eq!(
        distance_whole_m(&Point::new(0, 0), &Point::new(10_000_000, 0)),
        111_195
    );
    assert!(!Point::new(900_000_001, 0).in_range());
    assert!(!Point::new(0, -1_800_000_001).in_range());
}
