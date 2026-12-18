//! Geofences as GeoJSON (RFC 7946), a projection for map editors (ADR 0015 decision 8).
//!
//! The contract stays integer: a [`Geofence`] holds positions in 10^-7 degrees and whole metres,
//! because GF-CJ1 refuses fractions. GeoJSON is what a map draws and edits, so each fence becomes a
//! `Feature` and a list of fences a `FeatureCollection`:
//!
//! - a circle is a `Point` at its centre, with `radius_m` in the properties;
//! - a polygon is a `Polygon` whose rings are closed on export (GeoJSON requires it) and opened on
//!   import, outline first, then holes;
//! - a corridor is a `LineString` along its path, with `half_width_m` in the properties.
//!
//! Every other field travels in `properties` under its contract name, and an unknown property is
//! refused, as in the contract itself. So is a size field of another kind (`radius_m` on a polygon
//! or a corridor, `half_width_m` on a circle or a polygon), and a circle or a corridor without its
//! own. Coordinates are `[longitude, latitude]`.
//!
//! The round trip is exact. A coordinate is exported as the double nearest to `e7 / 10^7`, and
//! serde_json writes the shortest decimal that parses back to the same double. On import it is
//! multiplied by 10^7 and rounded. For |e7| ≤ 1.8·10^9 < 2^31, the product is within a few units in
//! the last place of an integer of at most 31 bits, so it is far closer than 0.5 to `e7` and the
//! rounding gives `e7` back. A position drawn on a map with more than 7 decimals is rounded to the
//! nearest 10^-7 degree (about 1 cm).

use super::fence::{open_ring, FenceKind, Geofence};
use super::point::{Point, E7};
use super::Problem;
use serde_json::{json, Map, Value};

fn coord(p: &Point) -> Value {
    json!([p.lon_e7 as f64 / E7, p.lat_e7 as f64 / E7])
}

fn closed(ring: &[Point]) -> Vec<Value> {
    let open = open_ring(ring);
    let mut out: Vec<Value> = open.iter().map(coord).collect();
    if let Some(first) = open.first() {
        out.push(coord(first));
    }
    out
}

/// One fence as a GeoJSON `Feature`.
pub fn to_geojson(fence: &Geofence) -> Value {
    let geometry = match fence.kind {
        FenceKind::Circle => fence
            .center
            .map(|c| json!({"type": "Point", "coordinates": coord(&c)})),
        FenceKind::Polygon => fence.rings.as_ref().map(|rings| {
            let rings: Vec<Value> = rings.iter().map(|r| Value::Array(closed(r))).collect();
            json!({"type": "Polygon", "coordinates": rings})
        }),
        FenceKind::Corridor => fence.path.as_ref().map(|path| {
            let line: Vec<Value> = path.iter().map(coord).collect();
            json!({"type": "LineString", "coordinates": line})
        }),
    };
    let mut properties = serde_json::to_value(fence).expect("a geofence serializes");
    if let Value::Object(map) = &mut properties {
        for shape in ["center", "rings", "path"] {
            map.remove(shape);
        }
    }
    json!({
        "type": "Feature",
        "geometry": geometry.unwrap_or(Value::Null),
        "properties": properties,
    })
}

/// Every fence as a GeoJSON `FeatureCollection`.
pub fn fences_to_geojson(fences: &[Geofence]) -> Value {
    let features: Vec<Value> = fences.iter().map(to_geojson).collect();
    json!({"type": "FeatureCollection", "features": features})
}

fn problem(code: &str, path: &str, message: impl Into<String>) -> Problem {
    Problem {
        code: code.into(),
        path: path.into(),
        message: message.into(),
    }
}

/// `[lon, lat]` in degrees to a point, refusing anything but two finite numbers in range.
fn point(v: &Value, path: &str) -> Result<Point, Problem> {
    let bad = || {
        problem(
            "geojson_coordinates",
            path,
            "a position is [longitude, latitude] in degrees",
        )
    };
    let pair = v.as_array().filter(|a| a.len() == 2).ok_or_else(bad)?;
    let (lon, lat) = (
        pair[0].as_f64().ok_or_else(bad)?,
        pair[1].as_f64().ok_or_else(bad)?,
    );
    if !(lon.is_finite() && lat.is_finite() && lon.abs() <= 180.0 && lat.abs() <= 90.0) {
        return Err(bad());
    }
    let round = |d: f64| (d * E7).round() as i64;
    Ok(Point::new(round(lat), round(lon)))
}

fn points(v: &Value, path: &str) -> Result<Vec<Point>, Problem> {
    let list = v
        .as_array()
        .ok_or_else(|| problem("geojson_coordinates", path, "expected a list of positions"))?;
    list.iter()
        .enumerate()
        .map(|(i, p)| point(p, &format!("{path}[{i}]")))
        .collect()
}

/// The size field a kind carries in `properties`, and the kind it belongs to: a circle has its
/// `radius_m`, a corridor its `half_width_m`, and a polygon none (its size is its rings).
const SIZE_FIELDS: [(&str, &str); 2] = [("radius_m", "circle"), ("half_width_m", "corridor")];

/// A Feature's properties carry the size field of its own kind and of no other. `radius_m` on a
/// polygon or `half_width_m` on a circle is refused here, at import, where the map editor can still
/// name the Feature, and so is a circle or a corridor without its own size.
fn check_size_fields(kind: &str, props: &Map<String, Value>, path: &str) -> Result<(), Problem> {
    for (field, owner) in SIZE_FIELDS {
        let message = match (props.contains_key(field), owner == kind) {
            (true, false) => format!("{field} belongs to a '{owner}' fence, not to a '{kind}' one"),
            (false, true) => format!("a '{kind}' fence carries its {field} in properties"),
            _ => continue,
        };
        return Err(problem(
            "geojson_kind_fields",
            &format!("{path}.properties.{field}"),
            message,
        ));
    }
    Ok(())
}

/// One GeoJSON `Feature` back to a fence. The geometry must match `properties.kind`, and the
/// properties carry the size field of that kind and of no other ([`check_size_fields`]); the shape
/// itself is checked by the fence validation ([`super::fence::check_fences`]).
pub fn from_geojson(feature: &Value, path: &str) -> Result<Geofence, Problem> {
    if feature.get("type").and_then(Value::as_str) != Some("Feature") {
        return Err(problem(
            "geojson_not_feature",
            path,
            "expected a GeoJSON Feature",
        ));
    }
    let mut props: Map<String, Value> = match feature.get("properties") {
        Some(Value::Object(m)) => m.clone(),
        _ => {
            return Err(problem(
                "geojson_properties",
                &format!("{path}.properties"),
                "a fence Feature carries its contract fields in properties",
            ))
        }
    };
    for shape in ["center", "rings", "path"] {
        if props.contains_key(shape) {
            return Err(problem(
                "geojson_properties",
                &format!("{path}.properties.{shape}"),
                format!("{shape} comes from the geometry, never from properties"),
            ));
        }
    }
    let kind = props.get("kind").and_then(Value::as_str).unwrap_or("");
    let geometry = feature.get("geometry").unwrap_or(&Value::Null);
    let gtype = geometry.get("type").and_then(Value::as_str).unwrap_or("");
    let coords = geometry.get("coordinates").unwrap_or(&Value::Null);
    let gpath = format!("{path}.geometry.coordinates");
    let shape = match (kind, gtype) {
        ("circle", "Point") => ("center", json!(point(coords, &gpath)?)),
        ("polygon", "Polygon") => {
            let rings = coords.as_array().ok_or_else(|| {
                problem("geojson_coordinates", &gpath, "expected a list of rings")
            })?;
            let mut out = Vec::with_capacity(rings.len());
            for (i, ring) in rings.iter().enumerate() {
                let pts = points(ring, &format!("{gpath}[{i}]"))?;
                out.push(open_ring(&pts).to_vec());
            }
            ("rings", json!(out))
        }
        ("corridor", "LineString") => ("path", json!(points(coords, &gpath)?)),
        _ => {
            return Err(problem(
                "geojson_geometry_kind",
                &format!("{path}.geometry"),
                format!("a '{kind}' fence is not drawn as a '{gtype}' geometry"),
            ))
        }
    };
    check_size_fields(kind, &props, path)?;
    props.insert(shape.0.into(), shape.1);
    serde_json::from_value(Value::Object(props)).map_err(|e| {
        problem(
            "geojson_properties",
            &format!("{path}.properties"),
            e.to_string(),
        )
    })
}

/// A GeoJSON `FeatureCollection` back to fences, in order.
pub fn fences_from_geojson(collection: &Value) -> Result<Vec<Geofence>, Problem> {
    if collection.get("type").and_then(Value::as_str) != Some("FeatureCollection") {
        return Err(problem(
            "geojson_not_feature",
            "",
            "expected a GeoJSON FeatureCollection",
        ));
    }
    let features = collection
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| problem("geojson_not_feature", "features", "expected a list"))?;
    features
        .iter()
        .enumerate()
        .map(|(i, f)| from_geojson(f, &format!("features[{i}]")))
        .collect()
}
