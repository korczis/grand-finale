//! Inside, outside or unknown, given accuracy (ADR 0015 decision 3).
//!
//! [`margin_m`] is the signed distance from a position to a geofence's boundary in metres, positive
//! inside. The geometry is AlgoGlyph's (`algoglyph_kernels::geo`): great-circle distance for a
//! circle, even-odd containment with the nearest edge for a polygon with holes, and the nearest
//! segment for a corridor. This module reads the shape from the contract and the result back.
//!
//! [`classify`] turns a margin into a side. A position is inside or outside only when it clears the
//! boundary by more than the fence's hysteresis plus the fix's accuracy; anything within that band
//! is `Unknown`, never an exit. The local frames are accurate for geofence-sized shapes; v1 refuses
//! shapes across the antimeridian or a pole, where they would not be.

use super::fence::{FenceKind, Geofence};
use super::point::Point;
use algoglyph_kernels::geo;
pub use algoglyph_kernels::geo::whole_m;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Inside,
    Outside,
    Unknown,
}

impl From<geo::Side> for Side {
    fn from(side: geo::Side) -> Self {
        match side {
            geo::Side::Inside => Self::Inside,
            geo::Side::Outside => Self::Outside,
            geo::Side::Unknown => Self::Unknown,
        }
    }
}

/// A local planar frame: metres east (`x`) and north (`y`) of an origin.
#[derive(Debug, Clone, Copy)]
pub struct Frame(geo::Frame);

impl Frame {
    pub fn at(origin: Point) -> Self {
        Self(geo::Frame::at(origin.geo()))
    }

    /// Metres east and north of the origin.
    pub fn to_xy(&self, p: &Point) -> (f64, f64) {
        self.0.to_xy(&p.geo())
    }

    /// The position `x` metres east and `y` metres north of the origin, rounded to 10^-7 degrees.
    pub fn from_xy(&self, x: f64, y: f64) -> Point {
        self.0.from_xy(x, y).into()
    }
}

fn points(list: &[Point]) -> Vec<geo::Point> {
    list.iter().map(Point::geo).collect()
}

/// Signed distance from `p` to the fence boundary in metres, positive inside. A fence missing its
/// shape fields (refused by validation) reads as infinitely far outside.
pub fn margin_m(fence: &Geofence, p: &Point) -> f64 {
    let p = &p.geo();
    match fence.kind {
        FenceKind::Circle => match (fence.center, fence.radius_m) {
            (Some(c), Some(r)) => geo::circle_margin_m(&c.geo(), r, p),
            _ => f64::NEG_INFINITY,
        },
        FenceKind::Polygon => fence.rings.as_deref().map_or(f64::NEG_INFINITY, |rings| {
            let rings: Vec<_> = rings.iter().map(|r| points(r)).collect();
            geo::polygon_margin_m(&rings, p)
        }),
        FenceKind::Corridor => match (&fence.path, fence.half_width_m) {
            (Some(path), Some(w)) => geo::corridor_margin_m(&points(path), w, p),
            _ => f64::NEG_INFINITY,
        },
    }
}

/// Inside or outside only beyond the band of hysteresis plus accuracy; within it, unknown.
pub fn classify(margin_m: f64, hysteresis_m: u32, accuracy_m: u32) -> Side {
    geo::classify(margin_m, hysteresis_m, accuracy_m).into()
}

/// The side of `p` for `fence` given the fix's accuracy, with the whole-metre margin.
pub fn decide(fence: &Geofence, p: &Point, accuracy_m: u32) -> (Side, i64) {
    let m = margin_m(fence, p);
    (classify(m, fence.hysteresis_m, accuracy_m), whole_m(m))
}
