//! AlgoGlyph's One Euro smoothing before a geofence decision (I0128): a noisy track that stays
//! inside a fence never exits once smoothed, while the same noise on a real crossing exits exactly
//! once; a reset forgets the history.

use gf_model::safety::contain::{decide, Frame, Side};
use gf_model::safety::fence::{FenceKind, FenceRole, Geofence};
use gf_model::safety::point::Point;
use gf_model::safety::smooth::{Smoother, Smoothing};

/// A fictional centre near 0.1° N 0.1° E (open sea, no address).
const C: Point = Point::new(1_000_000, 1_000_000);
/// Fixes every 15 s, each with ±90 m of noise per axis and a claimed accuracy of 10 m.
const EVERY_S: i64 = 15;
const NOISE_M: f64 = 90.0;
const ACCURACY_M: u32 = 10;

fn zone() -> Geofence {
    Geofence {
        id: "home".into(),
        kind: FenceKind::Circle,
        role: FenceRole::Zone,
        label: "Home".into(),
        node: None,
        hysteresis_m: 15,
        min_dwell_s: 0,
        center: Some(C),
        radius_m: Some(200),
        rings: None,
        path: None,
        half_width_m: None,
    }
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

/// 80 fixes: one track resting 150 m north of the centre (inside), one walking out from the 21st
/// fix at 1.4 m/s to 450 m north (outside), both with the same noise.
fn tracks(seed: u64) -> (Vec<Point>, Vec<Point>) {
    let frame = Frame::at(C);
    let mut rng = Lcg(seed);
    let (mut rest, mut cross) = (Vec::new(), Vec::new());
    for i in 0..80i64 {
        let nx = (rng.unit() * 2.0 - 1.0) * NOISE_M;
        let ny = (rng.unit() * 2.0 - 1.0) * NOISE_M;
        rest.push(frame.from_xy(nx, 150.0 + ny));
        let walked = ((i - 20).max(0) as f64 * 1.4 * EVERY_S as f64).min(300.0);
        cross.push(frame.from_xy(nx, 150.0 + walked + ny));
    }
    (rest, cross)
}

/// Inside-to-outside transitions; unknown keeps the last known side.
fn exits(track: &[Point], smoothing: Option<Smoothing>) -> usize {
    let fence = zone();
    let mut smoother = smoothing.map(Smoother::new);
    let (mut last, mut count) = (None, 0);
    for (i, p) in track.iter().enumerate() {
        let p = match smoother.as_mut() {
            Some(s) => s.smooth(i as i64 * EVERY_S, *p),
            None => *p,
        };
        match decide(&fence, &p, ACCURACY_M).0 {
            Side::Unknown => {}
            side => {
                if side == Side::Outside && last == Some(Side::Inside) {
                    count += 1;
                }
                last = Some(side);
            }
        }
    }
    count
}

#[test]
fn smoothing_removes_false_exits_and_keeps_the_real_one() {
    for seed in [5, 9, 11, 42] {
        let (rest, cross) = tracks(seed);
        assert!(
            exits(&rest, None) > 0,
            "seed {seed}: raw noise alone must cross the band, or the test proves nothing"
        );
        assert_eq!(exits(&rest, Some(Smoothing::default())), 0, "seed {seed}");
        assert_eq!(exits(&cross, Some(Smoothing::default())), 1, "seed {seed}");
    }
}

#[test]
fn the_first_fix_and_the_first_after_a_reset_pass_through() {
    let frame = Frame::at(C);
    let mut s = Smoother::new(Smoothing::default());
    let a = frame.from_xy(10.0, 20.0);
    assert_eq!(s.smooth(0, a), a);
    let b = frame.from_xy(300.0, -200.0);
    let smoothed = s.smooth(15, b);
    assert_ne!(smoothed, b, "a jump is damped");
    // the same timestamp repeats the last output
    assert_eq!(s.smooth(15, frame.from_xy(-500.0, 0.0)), smoothed);
    s.reset();
    assert_eq!(
        s.smooth(30, b),
        b,
        "after a reset the fix is taken as it is"
    );
}

#[test]
fn the_parameters_are_scaled_integers_and_zero_cutoffs_are_refused() {
    let d = Smoothing::default();
    assert_eq!(
        (d.min_cutoff_mhz, d.beta_micro, d.d_cutoff_mhz),
        (5, 100, 50)
    );
    assert!(d.is_valid());
    assert!(!Smoothing {
        min_cutoff_mhz: 0,
        ..d
    }
    .is_valid());
    assert!(!Smoothing {
        d_cutoff_mhz: 0,
        ..d
    }
    .is_valid());
    let json = serde_json::to_string(&d).unwrap();
    assert_eq!(
        json,
        r#"{"min_cutoff_mhz":5,"beta_micro":100,"d_cutoff_mhz":50}"#
    );
}
