//! Inside, outside or unknown, given accuracy (ADR 0015 decision 3).
//!
//! [`margin_m`] is the signed distance from a position to a geofence's boundary in metres, positive
//! inside: a circle uses great-circle distance to its centre; a polygon tests even-odd containment
//! over all its rings (so a hole is outside) and the distance to the nearest edge in a local planar
//! frame centred on the outline's bounding box; a corridor takes, for each path segment, the
//! distance in a frame centred on that segment, and subtracts the nearest from the half width.
//!
//! [`classify`] turns a margin into a side. A position is inside or outside only when it clears the
//! boundary by more than the fence's hysteresis plus the fix's accuracy; anything within that band
//! is `Unknown`, never an exit. The local frames (equirectangular, scaled by the cosine of the
//! frame's latitude) are accurate for geofence-sized shapes; v1 refuses shapes across the
//! antimeridian or a pole, where they would not be.

use super::fence::{open_ring, FenceKind, Geofence};
use super::point::{distance_m, dlon_e7, Point, DEG, E7, EARTH_RADIUS_M};
use super::trig::cos;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Inside,
    Outside,
    Unknown,
}

/// A local planar frame: metres east (`x`) and north (`y`) of an origin.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    origin: Point,
    cos_lat: f64,
}

impl Frame {
    pub fn at(origin: Point) -> Self {
        Self {
            origin,
            cos_lat: cos(origin.lat_rad()),
        }
    }

    pub fn origin(&self) -> Point {
        self.origin
    }

    /// Metres east and north of the origin.
    pub fn to_xy(&self, p: &Point) -> (f64, f64) {
        let x = dlon_e7(&self.origin, p) as f64 / E7 * DEG * EARTH_RADIUS_M * self.cos_lat;
        let y = (p.lat_e7 - self.origin.lat_e7) as f64 / E7 * DEG * EARTH_RADIUS_M;
        (x, y)
    }

    /// The position `x` metres east and `y` metres north of the origin, rounded to 10^-7 degrees.
    pub fn from_xy(&self, x: f64, y: f64) -> Point {
        let round = |v: f64| (v + 0.5).floor() as i64;
        let dlat = round(y / (DEG * EARTH_RADIUS_M) * E7);
        let dlon = round(x / (DEG * EARTH_RADIUS_M * self.cos_lat) * E7);
        Point::new(self.origin.lat_e7 + dlat, self.origin.lon_e7 + dlon)
    }
}

/// Distance from `p` to the segment `a`–`b` in the plane.
fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (cx * cx + cy * cy).sqrt()
}

/// The centre of a ring's bounding box: a frame origin that does not depend on where the ring
/// starts or which way it runs.
fn bbox_centre(ring: &[Point]) -> Point {
    let (mut lat0, mut lat1, mut lon0, mut lon1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    for p in ring {
        lat0 = lat0.min(p.lat_e7);
        lat1 = lat1.max(p.lat_e7);
        lon0 = lon0.min(p.lon_e7);
        lon1 = lon1.max(p.lon_e7);
    }
    Point::new(lat0 + (lat1 - lat0) / 2, lon0 + (lon1 - lon0) / 2)
}

fn polygon_margin(rings: &[Vec<Point>], p: &Point) -> f64 {
    let Some(outline) = rings.first() else {
        return f64::NEG_INFINITY;
    };
    let frame = Frame::at(bbox_centre(open_ring(outline)));
    let q = frame.to_xy(p);
    let mut inside = false;
    let mut nearest = f64::INFINITY;
    for ring in rings {
        let pts: Vec<(f64, f64)> = open_ring(ring).iter().map(|v| frame.to_xy(v)).collect();
        let n = pts.len();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            if (a.1 > q.1) != (b.1 > q.1) {
                let x = a.0 + (q.1 - a.1) * (b.0 - a.0) / (b.1 - a.1);
                if q.0 < x {
                    inside = !inside;
                }
            }
            nearest = nearest.min(segment_distance(q, a, b));
        }
    }
    if inside {
        nearest
    } else {
        -nearest
    }
}

fn corridor_margin(path: &[Point], half_width_m: u32, p: &Point) -> f64 {
    let mut nearest = f64::INFINITY;
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mid = Point::new(
            a.lat_e7 + (b.lat_e7 - a.lat_e7) / 2,
            a.lon_e7 + dlon_e7(&a, &b) / 2,
        );
        let frame = Frame::at(mid);
        nearest = nearest.min(segment_distance(
            frame.to_xy(p),
            frame.to_xy(&a),
            frame.to_xy(&b),
        ));
    }
    f64::from(half_width_m) - nearest
}

/// Signed distance from `p` to the fence boundary in metres, positive inside. A fence missing its
/// shape fields (refused by validation) reads as infinitely far outside.
pub fn margin_m(fence: &Geofence, p: &Point) -> f64 {
    match fence.kind {
        FenceKind::Circle => match (fence.center, fence.radius_m) {
            (Some(c), Some(r)) => f64::from(r) - distance_m(&c, p),
            _ => f64::NEG_INFINITY,
        },
        FenceKind::Polygon => fence
            .rings
            .as_deref()
            .map_or(f64::NEG_INFINITY, |r| polygon_margin(r, p)),
        FenceKind::Corridor => match (&fence.path, fence.half_width_m) {
            (Some(path), Some(w)) => corridor_margin(path, w, p),
            _ => f64::NEG_INFINITY,
        },
    }
}

/// Inside or outside only beyond the band of hysteresis plus accuracy; within it, unknown.
pub fn classify(margin_m: f64, hysteresis_m: u32, accuracy_m: u32) -> Side {
    let band = f64::from(hysteresis_m) + f64::from(accuracy_m);
    if margin_m > band {
        Side::Inside
    } else if margin_m < -band {
        Side::Outside
    } else {
        Side::Unknown
    }
}

/// A trace-facing margin: whole metres, rounded half away from zero; infinities saturate.
pub fn whole_m(margin_m: f64) -> i64 {
    if margin_m.is_nan() {
        return 0;
    }
    let r = if margin_m >= 0.0 {
        (margin_m + 0.5).floor()
    } else {
        -((-margin_m + 0.5).floor())
    };
    r.clamp(i64::MIN as f64, i64::MAX as f64) as i64
}

/// The side of `p` for `fence` given the fix's accuracy, with the whole-metre margin.
pub fn decide(fence: &Geofence, p: &Point, accuracy_m: u32) -> (Side, i64) {
    let m = margin_m(fence, p);
    (classify(m, fence.hysteresis_m, accuracy_m), whole_m(m))
}
