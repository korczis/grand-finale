//! Geofences: circle, polygon with holes and route corridor, in integers (ADR 0015 decision 8).
//!
//! A geofence is `{id, kind, role, label, node?, hysteresis_m, min_dwell_s}` plus the fields its
//! kind needs: a `circle` has `center` and `radius_m`; a `polygon` has `rings` (the first is the
//! outline, any later ring a hole; rings are open, a closing point equal to the first is allowed
//! and ignored); a `corridor` has `path` (two or more points) and `half_width_m`. A field that
//! belongs to another kind is refused, so a shape means exactly one thing.
//!
//! The rings of a polygon may not touch or cross, themselves or each other: whether a place is
//! inside is read from how often the outline goes round it, so the middle of a star drawn in one
//! stroke would count as outside. AlgoGlyph's `ccw-intersection` decides it exactly on the integer
//! coordinates, in which every edge is as straight as in the local frames.
//!
//! v1 refuses a shape that spans the antimeridian or touches a pole: the geometry works in local
//! planar frames that are not valid there. This is a stated limit, and the message says so.

use super::point::{Point, LAT_MAX_E7, LON_MAX_E7};
use super::Problem;
use algoglyph_kernels::geo::{check_circle, DomainError};
use algoglyph_kernels::segments::meeting_pairs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FenceKind {
    Circle,
    Polygon,
    Corridor,
}

/// What a geofence means in a session: an area to stay in or leave (`zone`), where the session
/// starts (`start`), where it should end (`destination`) or the planned way (`route`, a corridor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FenceRole {
    Zone,
    Start,
    Destination,
    Route,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Geofence {
    pub id: String,
    pub kind: FenceKind,
    pub role: FenceRole,
    pub label: String,
    /// The workflow node this geometry belongs to, for the editor and the trace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// Extra band around the boundary, in metres, before a state may flip.
    pub hysteresis_m: u32,
    /// Seconds a position must stay inside before `dwell` (and `arrival`) is decided.
    pub min_dwell_s: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_m: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rings: Option<Vec<Vec<Point>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<Point>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_width_m: Option<u32>,
}

/// The points of a ring without a closing point equal to the first.
pub fn open_ring(ring: &[Point]) -> &[Point] {
    match ring {
        [first, .., last] if first == last => &ring[..ring.len() - 1],
        _ => ring,
    }
}

fn distinct(points: &[Point]) -> usize {
    let mut v: Vec<Point> = points.to_vec();
    v.sort();
    v.dedup();
    v.len()
}

fn problem(problems: &mut Vec<Problem>, code: &str, path: &str, message: String) {
    problems.push(Problem {
        code: code.into(),
        path: path.into(),
        message,
    });
}

const ANTIMERIDIAN: &str =
    "spans the antimeridian, which v1 does not support (ADR 0015 decision 8)";
const POLE: &str = "touches a pole, which v1 does not support (ADR 0015 decision 8)";

/// Checks the points of one ring or path: range, poles and longitude span.
fn check_points(points: &[Point], path: &str, problems: &mut Vec<Problem>) {
    if let Some(p) = points.iter().find(|p| !p.in_range()) {
        problem(
            problems,
            "fence_point_out_of_range",
            path,
            format!(
                "point {{lat_e7: {}, lon_e7: {}}} is outside ±90° latitude or ±180° longitude",
                p.lat_e7, p.lon_e7
            ),
        );
        return;
    }
    if points.iter().any(|p| p.lat_e7.abs() == LAT_MAX_E7) {
        problem(problems, "fence_pole", path, format!("the shape {POLE}"));
    }
    let (min, max) = points.iter().fold((i64::MAX, i64::MIN), |(lo, hi), p| {
        (lo.min(p.lon_e7), hi.max(p.lon_e7))
    });
    if !points.is_empty() && max - min > LON_MAX_E7 {
        problem(
            problems,
            "fence_antimeridian",
            path,
            format!("the shape {ANTIMERIDIAN}"),
        );
    }
}

/// Checks that the band of `metres` around a point in range stays clear of the poles and the
/// antimeridian, as AlgoGlyph's frames need it.
fn check_band(p: &Point, metres: u32, path: &str, problems: &mut Vec<Problem>) {
    let (code, limit) = match check_circle(&p.geo(), metres) {
        Err(DomainError::Pole) => ("fence_pole", POLE),
        Err(DomainError::Antimeridian) => ("fence_antimeridian", ANTIMERIDIAN),
        Ok(()) | Err(DomainError::OutOfRange | DomainError::Degenerate) => return,
    };
    problem(problems, code, path, format!("the shape {limit}"));
}

/// One edge of a polygon: its ring, its place among that ring's edges, and how many those are.
type Edge = (usize, usize, usize);

/// The first two edges of a polygon that share a point they should not. Neighbours in one ring
/// share their corner; a point written twice in a row makes no edge.
fn crossing(rings: &[Vec<Point>]) -> Option<(Edge, Edge)> {
    let mut segments = Vec::new();
    let mut edges = Vec::new();
    for (r, ring) in rings.iter().enumerate() {
        let mut ring = open_ring(ring).to_vec();
        ring.dedup();
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            segments.push([a.lon_e7, a.lat_e7, b.lon_e7, b.lat_e7]);
            edges.push((r, i, ring.len()));
        }
    }
    let neighbours = |(r, i, n): Edge, (s, j, _): Edge| r == s && (j == i + 1 || j + 1 == i + n);
    // Every point is in range and no two in a row are equal, so the kernel takes every edge.
    let found = meeting_pairs(&segments)
        .ok()?
        .map(|(i, j)| (edges[i], edges[j]))
        .find(|(a, b)| !neighbours(*a, *b));
    found
}

/// Every problem of one geofence; `path` names it in messages (e.g. `geofences[2]`).
pub fn check_fence(f: &Geofence, path: &str, problems: &mut Vec<Problem>) {
    if f.id.trim().is_empty() {
        problem(
            problems,
            "fence_id_empty",
            path,
            "a geofence needs an id".into(),
        );
    }
    if (f.role == FenceRole::Route) != (f.kind == FenceKind::Corridor) {
        problem(
            problems,
            "fence_role_kind",
            path,
            format!(
                "role {:?} with kind {:?}: a route is a corridor and a corridor is a route",
                f.role, f.kind
            )
            .to_lowercase(),
        );
    }
    let has = [
        ("center", f.center.is_some()),
        ("radius_m", f.radius_m.is_some()),
        ("rings", f.rings.is_some()),
        ("path", f.path.is_some()),
        ("half_width_m", f.half_width_m.is_some()),
    ];
    let needs: &[&str] = match f.kind {
        FenceKind::Circle => &["center", "radius_m"],
        FenceKind::Polygon => &["rings"],
        FenceKind::Corridor => &["path", "half_width_m"],
    };
    let kind = format!("{:?}", f.kind).to_lowercase();
    for (field, present) in has {
        let needed = needs.contains(&field);
        if needed && !present {
            problem(
                problems,
                "fence_fields_mismatch",
                path,
                format!("a {kind} needs {field}"),
            );
        } else if present && !needed {
            problem(
                problems,
                "fence_fields_mismatch",
                path,
                format!("{field} does not belong to a {kind}"),
            );
        }
    }
    match f.kind {
        FenceKind::Circle => {
            if f.radius_m == Some(0) {
                problem(
                    problems,
                    "fence_radius_zero",
                    path,
                    "a circle needs a radius above 0 m".into(),
                );
            }
            if let Some(c) = &f.center {
                check_points(std::slice::from_ref(c), path, problems);
                if c.in_range() {
                    check_band(c, f.radius_m.unwrap_or(0), path, problems);
                }
            }
        }
        FenceKind::Polygon => {
            let rings = f.rings.as_deref().unwrap_or(&[]);
            if f.rings.is_some() && rings.is_empty() {
                problem(
                    problems,
                    "fence_ring_degenerate",
                    path,
                    "a polygon needs an outline ring".into(),
                );
            }
            let before = problems.len();
            for (i, ring) in rings.iter().enumerate() {
                let ring_path = format!("{path}.rings[{i}]");
                if distinct(open_ring(ring)) < 3 {
                    problem(
                        problems,
                        "fence_ring_degenerate",
                        &ring_path,
                        "a ring needs at least 3 distinct points".into(),
                    );
                }
                check_points(ring, &ring_path, problems);
            }
            // Only rings that are sound on their own are compared.
            if problems.len() == before {
                if let Some(((r, i, _), (s, j, _))) = crossing(rings) {
                    problem(
                        problems,
                        "fence_ring_crosses",
                        &format!("{path}.rings[{r}]"),
                        format!(
                            "edge {} of ring {} meets edge {} of ring {}: an outline may not \
                             touch or cross itself or another ring, or a place inside it could \
                             count as outside",
                            i + 1,
                            r + 1,
                            j + 1,
                            s + 1
                        ),
                    );
                }
            }
        }
        FenceKind::Corridor => {
            if f.half_width_m == Some(0) {
                problem(
                    problems,
                    "fence_width_zero",
                    path,
                    "a corridor needs a half width above 0 m".into(),
                );
            }
            if let Some(points) = &f.path {
                if distinct(points) < 2 {
                    problem(
                        problems,
                        "fence_path_degenerate",
                        path,
                        "a corridor needs a path of at least 2 distinct points".into(),
                    );
                }
                check_points(points, path, problems);
                let width = f.half_width_m.unwrap_or(0);
                if points.iter().all(Point::in_range) {
                    let before = problems.len();
                    for p in points {
                        check_band(p, width, path, problems);
                        if problems.len() > before {
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// Every problem of a list of geofences, duplicates included.
pub fn check_fences(fences: &[Geofence], path: &str, problems: &mut Vec<Problem>) {
    let mut seen = std::collections::BTreeSet::new();
    for (i, f) in fences.iter().enumerate() {
        let p = format!("{path}[{i}]");
        if !f.id.trim().is_empty() && !seen.insert(f.id.as_str()) {
            problem(
                problems,
                "fence_id_duplicate",
                &p,
                format!("geofence id '{}' repeats", f.id),
            );
        }
        check_fence(f, &p, problems);
    }
}
