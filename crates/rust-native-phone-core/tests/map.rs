//! Map and foreground location behavior without platform services.
use rust_native_phone_core::{App, Color, Coordinate, MapStyle, Tester, View};
use rust_native_phone_core::{LocationError, LocationPermission, Reply};
use std::time::Duration;

#[test]
fn a_location_watch_tracks_the_front_screen() {
    let view = |(covered, count): &(bool, u32), v: &mut View<bool>| {
        v.navigation(false, |nav| {
            nav.screen("Map", |v| {
                v.watch_location(|_| false);
                v.button("Details", true);
                v.label(count.to_string());
            });
            if *covered {
                nav.screen("Details", |_| {});
            }
        });
    };
    let mut app = Tester::new(App::new((false, 0), view, |state, covered, _| {
        *state = (covered, state.1 + 1);
    }));
    assert!(app.is_watching_location());
    app.location(Ok(Coordinate::new(51.0, 1.0)));
    app.location(Ok(Coordinate::new(51.1, 1.0)));
    assert!(app.shows("2"));
    app.tap("Details");
    assert!(!app.is_watching_location());
    app.go_back();
    assert!(app.is_watching_location());
    app.location(Err(LocationError::Denied));
    assert!(app.shows("5"));
}

#[test]
fn location_commands_report_status_and_timeout() {
    let mut app = Tester::new(App::new(
        String::new(),
        |_, v| {
            v.button("Check", String::new());
        },
        |result, message: String, commands| match message.as_str() {
            "" => commands.location_permission(|status| format!("{status:?}")),
            "NotDetermined" => {
                commands.location(Duration::from_secs(5), |answer| format!("{answer:?}"))
            }
            _ => *result = message,
        },
    ));
    app.tap("Check");
    app.reply(Reply::LocationPermission(LocationPermission::NotDetermined));
    app.reply(Reply::Location(Err(LocationError::Timeout)));
    assert_eq!(*app.state(), "Err(Timeout)");
}

#[test]
#[cfg(not(target_os = "android"))]
fn marker_views_keep_their_keys_when_the_map_changes() {
    let view = |selected: &usize, v: &mut View<usize>| {
        v.map(MapStyle::Muted, |map| {
            for stop in [1, 2] {
                map.marker(stop, Coordinate::new(51.0, f64::from(stop)), |v| {
                    v.label(if *selected == stop as usize {
                        "Here"
                    } else {
                        "Stop"
                    });
                })
                .background(Color::Surface)
                .on_tap(stop as usize);
            }
        })
        .gestures(false)
        .key("route");
    };
    let mut app = Tester::new(App::new(0, view, |state, stop, _| *state = stop));
    app.tap("2");
    assert_eq!(*app.state(), 2);
    assert!(app.shows("Here"));
    let map = app.map("route").unwrap();
    assert_eq!(map.markers[1], Coordinate::new(51.0, 2.0));
    assert!(!map.gestures);
}

#[cfg(all(feature = "serde", feature = "json", not(target_os = "ios")))]
#[test]
fn android_receives_only_valid_markers_lines_and_camera_points() {
    use rust_native_phone_core::{Element, Insets, MapCamera, MapLine};

    let valid = Coordinate::new(55.0, 12.0);
    let other = Coordinate::new(55.2, 12.2);
    let invalid = Coordinate::new(f64::NAN, 0.0);
    let view = move |_: &(), v: &mut View<()>| {
        v.map(MapStyle::Url("asset://satellite.json".into()), |map| {
            map.line(MapLine::new([valid, invalid], Color::Accent, 4.0));
            map.line(MapLine::new([valid, other], Color::Accent, 4.0).dashes([8.0, 6.0]));
            map.user_position(invalid);
            map.user_position(valid);
            map.marker("target", other, |v| {
                v.label("Target");
            });
        })
        .camera(MapCamera::Fit {
            points: vec![valid, invalid, other],
            insets: Insets {
                start: 24.0,
                ..Insets::default()
            },
            revision: 3,
        })
        .key("route");
    };
    let app = Tester::new(App::new((), view, |_, _, _| {}));
    let map = Element::Map(Box::new(app.map("route").unwrap()));
    let node = serde_json::to_value(&map).unwrap();
    assert_eq!(node["kind"], "map");
    assert_eq!(node["style"]["url"], "asset://satellite.json");
    assert_eq!(node["markers"], serde_json::json!([other]));
    assert_eq!(node["user_position"], serde_json::json!(valid));
    assert_eq!(node["lines"].as_array().unwrap().len(), 1);
    assert_eq!(node["lines"][0]["dashes"], serde_json::json!([8.0, 6.0]));
    assert_eq!(node["camera"]["points"], serde_json::json!([valid, other]));
    assert_eq!(node["camera"]["mode"], "fit");
    assert_eq!(node["camera"]["insets"]["start"], 24.0);
}
