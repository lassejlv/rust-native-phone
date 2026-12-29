//! Foreground position decoding and the JSON consumed by MapLibre.
#![cfg(not(target_os = "ios"))]

#[path = "../src/location.rs"]
mod location;

use location::position;
use rust_native_phone_core::{
    App, Coordinate, Element, LocationError, LocationFix, LocationPermission, MapCamera,
    MapGestures, MapStyle, MarkerAnchor, Reply, Tester, View,
};
use serde_json::json;

#[test]
fn missing_accuracy_is_not_a_zero_meter_fix() {
    let point = Coordinate::new(2.0, 4.0);
    for value in [f64::NAN, f64::INFINITY, -1.0] {
        assert_eq!(
            position(0, 2.0, 4.0, value),
            Reply::LocationFix(Ok(LocationFix::from(point)))
        );
    }
    for value in [0.0, 33.5, 1000.0] {
        let Reply::LocationFix(Ok(fix)) = position(0, 2.0, 4.0, value) else {
            panic!("missing fix")
        };
        assert_eq!(fix.horizontal_accuracy_meters, Some(value));
        assert_eq!(fix.coordinate, point);
    }
    assert_eq!(
        position(4, 0.0, 0.0, f64::NAN),
        Reply::LocationPermission(LocationPermission::Granted)
    );
    assert_eq!(
        position(1, 0.0, 0.0, f64::NAN),
        Reply::LocationFix(Err(LocationError::Denied))
    );
    assert_eq!(
        position(0, 91.0, 0.0, 4.0),
        Reply::LocationFix(Err(LocationError::Unavailable))
    );
}

#[test]
fn maplibre_gets_individual_gestures_anchor_order_and_tracking_revision() {
    let view = |_: &(), v: &mut View<()>| {
        let point = Coordinate::new(2.0, 4.0);
        v.map(MapStyle::Url("asset://streets.json".into()), |map| {
            map.marker("a", point, |_| {});
            map.anchored_marker("b", point, MarkerAnchor::Bottom, |_| {});
            map.user_position(point);
        })
        .key("map")
        .shows_compass(false)
        .gestures(MapGestures {
            pan: false,
            zoom: true,
            rotate: false,
            pitch: true,
        })
        .camera(MapCamera::Track {
            heading: true,
            revision: 8,
        });
    };
    let app = Tester::new(App::new((), view, |_, _, _| {}));
    let map = serde_json::to_value(Element::Map(Box::new(app.map("map").unwrap()))).unwrap();
    assert_eq!(
        map["gesture_options"],
        json!({"pan": false, "zoom": true, "rotate": false, "pitch": true})
    );
    assert_eq!(map["marker_anchors"], json!(["center", "bottom"]));
    assert_eq!(map["shows_compass"], false);
    assert_eq!(
        map["camera"],
        json!({"mode": "track", "heading": true, "revision": 8})
    );
}
