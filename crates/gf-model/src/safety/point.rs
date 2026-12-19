//! Integer positions, as every signed contract carries them.
//!
//! A position is `{lat_e7, lon_e7}`: degrees times 10^7 (about 1 cm), the integers GF-CJ1 can sign.
//! The geometry is AlgoGlyph's (`algoglyph_kernels::geo`, rule `project.algorithms-live-in-algoglyph`):
//! the haversine distance on a sphere, from IEEE basic operations only, so it is bit-identical in
//! native code and in WASM. The sphere differs from the WGS 84 ellipsoid by up to about 0.5 %,
//! which is far inside a GPS fix's own accuracy at geofence scale.

use algoglyph_kernels::geo;
pub use algoglyph_kernels::geo::point::{E7, LAT_MAX_E7, LON_MAX_E7};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub lat_e7: i64,
    pub lon_e7: i64,
}

impl Point {
    pub const fn new(lat_e7: i64, lon_e7: i64) -> Self {
        Self { lat_e7, lon_e7 }
    }

    /// Latitude within ±90° and longitude within ±180°.
    pub fn in_range(&self) -> bool {
        self.geo().in_range()
    }

    /// The same position as the kernel's type.
    pub(super) const fn geo(&self) -> geo::Point {
        geo::Point::new(self.lat_e7, self.lon_e7)
    }
}

impl From<geo::Point> for Point {
    fn from(p: geo::Point) -> Self {
        Self::new(p.lat_e7, p.lon_e7)
    }
}

/// Great-circle distance in metres (haversine), deterministic across platforms.
pub fn distance_m(a: &Point, b: &Point) -> f64 {
    geo::distance_m(&a.geo(), &b.geo())
}
