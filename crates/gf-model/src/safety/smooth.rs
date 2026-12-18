//! Position fixes smoothed over time with AlgoGlyph's One Euro filter (Casiez, Roussel and Vogel,
//! CHI 2012; `algoglyph_kernels::filter::one_euro`).
//!
//! The filter is a first-order low-pass whose cutoff rises with speed: slow, it smooths jitter;
//! fast, it follows. It runs on east and north offsets in metres from a fixed origin (the session's
//! first fix), never on raw degrees, so `f32` keeps centimetres within hundreds of kilometres. Its
//! arithmetic is IEEE basic operations only, so native code and WASM give the same bits.
//!
//! Smoothing never turns unknown into known: the evaluator calls [`Smoother::reset`] on an
//! unavailable, stale or revoked observation or an implausible jump, and the next fix starts the
//! filter afresh. The hysteresis and accuracy band of [`super::contain::classify`] remains the
//! first protection against a false exit; smoothing narrows the noise that reaches it.
//!
//! The parameters are contract integers with a scale, because GF-CJ1 refuses fractions:
//! `min_cutoff_mhz` and `d_cutoff_mhz` in millihertz, `beta_micro` in microhertz per metre per
//! second. The defaults ([`Smoothing::default`]: 5 mHz, 100 µHz per m/s, 50 mHz) were chosen for
//! fixes every 15 s at walking speed: on 199 seeded synthetic tracks with ±90 m noise they produced
//! no false exit while a real crossing produced exactly one. A ride may raise `beta_micro` so the
//! filter follows speed with less lag.

use super::contain::Frame;
use super::point::Point;
use algoglyph_kernels::filter::one_euro::OneEuroBank;
use serde::{Deserialize, Serialize};

/// One Euro parameters as scaled integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Smoothing {
    /// Cutoff at rest, millihertz.
    pub min_cutoff_mhz: u32,
    /// Cutoff rise per metre per second of speed, microhertz.
    pub beta_micro: u32,
    /// Cutoff of the speed estimate, millihertz.
    pub d_cutoff_mhz: u32,
}

impl Default for Smoothing {
    fn default() -> Self {
        Self {
            min_cutoff_mhz: 5,
            beta_micro: 100,
            d_cutoff_mhz: 50,
        }
    }
}

impl Smoothing {
    /// Both cutoffs must be above zero (a zero cutoff would freeze the filter).
    pub fn is_valid(&self) -> bool {
        self.min_cutoff_mhz > 0 && self.d_cutoff_mhz > 0
    }
}

/// Smooths one session's fixes.
#[derive(Clone, Debug)]
pub struct Smoother {
    bank: OneEuroBank,
    frame: Option<Frame>,
}

impl Smoother {
    pub fn new(params: Smoothing) -> Self {
        let mut bank = OneEuroBank::new();
        bank.init(
            2,
            f64::from(params.min_cutoff_mhz) / 1_000.0,
            f64::from(params.beta_micro) / 1_000_000.0,
            f64::from(params.d_cutoff_mhz) / 1_000.0,
        );
        Self { bank, frame: None }
    }

    /// Forget the history: the next fix passes through unsmoothed.
    pub fn reset(&mut self) {
        self.bank.reset();
    }

    /// The smoothed position of a fix received at `t_s` seconds (any fixed epoch).
    pub fn smooth(&mut self, t_s: i64, p: Point) -> Point {
        let frame = *self.frame.get_or_insert_with(|| Frame::at(p));
        let (x, y) = frame.to_xy(&p);
        let mut out = [0f32; 2];
        self.bank
            .filter(t_s as f64 * 1_000.0, &[x as f32, y as f32], &mut out);
        frame.from_xy(f64::from(out[0]), f64::from(out[1]))
    }
}
