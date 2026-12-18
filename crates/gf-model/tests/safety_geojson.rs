//! Geofences as GeoJSON (I0131): every kind round-trips exactly through text, polygon rings are
//! closed on export and opened on import, and a mismatched kind, a shape in properties, a size field
//! of another kind or a missing one, an unknown property or a bad coordinate is refused.

use gf_model::safety::fence::{check_fences, FenceKind, FenceRole, Geofence};
use gf_model::safety::geojson::*;
use gf_model::safety::point::Point;
use serde_json::{json, Value};

fn base(id: &str, kind: FenceKind, role: FenceRole) -> Geofence {
    Geofence {
        id: id.into(),
        kind,
        role,
        label: id.to_uppercase(),
        node: None,
        hysteresis_m: 15,
        min_dwell_s: 60,
        center: None,
        radius_m: None,
        rings: None,
        path: None,
        half_width_m: None,
    }
}

/// Fictional shapes near 0.1° N 0.1° E (open sea, no address).
fn fences() -> Vec<Geofence> {
    let p = Point::new;
    vec![
        Geofence {
            center: Some(p(1_000_000, 1_000_000)),
            radius_m: Some(60),
            node: Some("home".into()),
            ..base("home", FenceKind::Circle, FenceRole::Destination)
        },
        Geofence {
            rings: Some(vec![
                vec![
                    p(1_010_000, 1_010_000),
                    p(1_010_000, 1_030_000),
                    p(1_030_000, 1_030_000),
                    p(1_030_000, 1_010_000),
                ],
                vec![
                    p(1_015_000, 1_015_000),
                    p(1_015_000, 1_020_000),
                    p(1_020_000, 1_020_000),
                ],
            ]),
            ..base("park", FenceKind::Polygon, FenceRole::Zone)
        },
        Geofence {
            path: Some(vec![
                p(1_000_000, 1_000_000),
                p(1_004_321, 1_006_789),
                p(1_009_999, 1_012_345),
            ]),
            half_width_m: Some(40),
            ..base("route", FenceKind::Corridor, FenceRole::Route)
        },
    ]
}

fn through_text(v: &Value) -> Value {
    serde_json::from_str(&serde_json::to_string(v).unwrap()).unwrap()
}

#[test]
fn every_kind_round_trips_exactly_through_text() {
    let fences = fences();
    let mut problems = Vec::new();
    check_fences(&fences, "geofences", &mut problems);
    assert_eq!(problems, vec![]);
    let back = fences_from_geojson(&through_text(&fences_to_geojson(&fences))).unwrap();
    assert_eq!(back, fences);
}

#[test]
fn the_projection_is_geojson_with_closed_rings_and_lon_lat_order() {
    let g = fences_to_geojson(&fences());
    assert_eq!(g["type"], "FeatureCollection");
    let circle = &g["features"][0];
    assert_eq!(circle["type"], "Feature");
    assert_eq!(
        circle["geometry"],
        json!({"type": "Point", "coordinates": [0.1, 0.1]})
    );
    assert_eq!(circle["properties"]["radius_m"], 60);
    assert_eq!(circle["properties"]["kind"], "circle");
    assert!(circle["properties"].get("center").is_none());
    let outline = g["features"][1]["geometry"]["coordinates"][0]
        .as_array()
        .unwrap();
    assert_eq!(outline.len(), 5, "four corners and the closing repeat");
    assert_eq!(outline[0], outline[4]);
    assert_eq!(g["features"][2]["geometry"]["type"], "LineString");
    assert_eq!(
        g["features"][2]["geometry"]["coordinates"][1],
        json!([0.1006789, 0.1004321])
    );
}

#[test]
fn an_open_ring_is_accepted_and_extra_decimals_round_to_the_contract() {
    let f = json!({
        "type": "Feature",
        "geometry": {"type": "Polygon", "coordinates": [[[0.1, 0.1], [0.11, 0.1], [0.11, 0.11]]]},
        "properties": {"id": "p", "kind": "polygon", "role": "zone", "label": "P",
                       "hysteresis_m": 10, "min_dwell_s": 0}
    });
    let fence = from_geojson(&f, "f").unwrap();
    assert_eq!(fence.rings.as_ref().unwrap()[0].len(), 3);
    let c = json!({
        "type": "Feature",
        "geometry": {"type": "Point", "coordinates": [0.123456789, -0.00000004]},
        "properties": {"id": "c", "kind": "circle", "role": "zone", "label": "C",
                       "hysteresis_m": 10, "min_dwell_s": 0, "radius_m": 50}
    });
    assert_eq!(
        from_geojson(&c, "f").unwrap().center,
        Some(Point::new(0, 1_234_568))
    );
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 11
    }
    fn within(&mut self, max: i64) -> i64 {
        (self.next() % (2 * max as u64 + 1)) as i64 - max
    }
}

#[test]
fn any_contract_position_round_trips_exactly() {
    let mut rng = Lcg(17);
    let mut path: Vec<Point> = (0..20_000)
        .map(|_| Point::new(rng.within(900_000_000), rng.within(1_800_000_000)))
        .collect();
    path.extend([
        Point::new(900_000_000, 1_800_000_000),
        Point::new(-900_000_000, -1_800_000_000),
        Point::new(1, -1),
        Point::new(0, 0),
    ]);
    let f = Geofence {
        path: Some(path),
        half_width_m: Some(1),
        ..base("r", FenceKind::Corridor, FenceRole::Route)
    };
    let back = from_geojson(&through_text(&to_geojson(&f)), "f").unwrap();
    assert_eq!(back, f);
}

fn refused(feature: Value, code: &str) {
    let e = from_geojson(&feature, "f").unwrap_err();
    assert_eq!(e.code, code, "{}", e.message);
}

#[test]
fn malformed_features_are_refused() {
    let good = to_geojson(&fences()[0]);
    let with = |path: &[&str], v: Value| {
        let mut f = good.clone();
        let mut at = &mut f;
        for k in &path[..path.len() - 1] {
            at = &mut at[*k];
        }
        at[path[path.len() - 1]] = v;
        f
    };
    refused(
        with(&["type"], json!("FeatureCollection")),
        "geojson_not_feature",
    );
    refused(with(&["properties"], json!(null)), "geojson_properties");
    refused(
        with(&["properties", "center"], json!({"lat_e7": 0, "lon_e7": 0})),
        "geojson_properties",
    );
    refused(
        with(&["properties", "colour"], json!("red")),
        "geojson_properties",
    );
    refused(
        with(&["properties", "kind"], json!("polygon")),
        "geojson_geometry_kind",
    );
    refused(with(&["geometry"], json!(null)), "geojson_geometry_kind");
    refused(
        with(&["geometry", "coordinates"], json!([200.0, 0.1])),
        "geojson_coordinates",
    );
    refused(
        with(&["geometry", "coordinates"], json!(["0.1", 0.1])),
        "geojson_coordinates",
    );
    refused(
        with(&["geometry", "coordinates"], json!([0.1, 0.1, 5.0])),
        "geojson_coordinates",
    );
    let poly = to_geojson(&fences()[1]);
    let mut bad = poly.clone();
    bad["geometry"]["coordinates"] = json!(7);
    refused(bad, "geojson_coordinates");
    let mut bad = poly;
    bad["geometry"]["coordinates"] = json!([[[0.1, 0.1], "x"]]);
    refused(bad, "geojson_coordinates");
    let mut line = to_geojson(&fences()[2]);
    line["geometry"]["coordinates"] = json!({});
    refused(line, "geojson_coordinates");

    assert_eq!(
        fences_from_geojson(&good).unwrap_err().code,
        "geojson_not_feature"
    );
    assert_eq!(
        fences_from_geojson(&json!({"type": "FeatureCollection"}))
            .unwrap_err()
            .code,
        "geojson_not_feature"
    );
    let e = fences_from_geojson(&json!({"type": "FeatureCollection", "features": [good, 1]}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("geojson_not_feature", "features[1]")
    );
}

#[test]
fn a_feature_carries_the_size_of_its_own_kind_and_of_no_other() {
    let [circle, polygon, corridor] = [0, 1, 2].map(|i| to_geojson(&fences()[i]));
    let refused_at = |mut f: Value, edit: &dyn Fn(&mut Value), field: &str, says: &str| {
        edit(&mut f["properties"]);
        let e = from_geojson(&f, "f").unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            (
                "geojson_kind_fields",
                format!("f.properties.{field}").as_str()
            ),
            "{}",
            e.message
        );
        assert!(e.message.contains(says), "{}", e.message);
    };
    let add = |field: &'static str| move |p: &mut Value| p[field] = json!(30);
    let drop = |field: &'static str| {
        move |p: &mut Value| {
            p.as_object_mut().unwrap().remove(field);
        }
    };

    // Another kind's size: a radius on a polygon or a corridor, a half width on a circle or a
    // polygon. Each names the kind the field belongs to.
    refused_at(
        polygon.clone(),
        &add("radius_m"),
        "radius_m",
        "belongs to a 'circle' fence",
    );
    refused_at(
        corridor.clone(),
        &add("radius_m"),
        "radius_m",
        "not to a 'corridor' one",
    );
    refused_at(
        circle.clone(),
        &add("half_width_m"),
        "half_width_m",
        "not to a 'circle' one",
    );
    refused_at(
        polygon,
        &add("half_width_m"),
        "half_width_m",
        "belongs to a 'corridor' fence",
    );

    // Its own size left out.
    refused_at(
        circle,
        &drop("radius_m"),
        "radius_m",
        "a 'circle' fence carries its radius_m",
    );
    refused_at(
        corridor,
        &drop("half_width_m"),
        "half_width_m",
        "carries its half_width_m",
    );
}
