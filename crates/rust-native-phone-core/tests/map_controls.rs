//! Public map controls and foreground fix delivery.
use rust_native_phone_core::{
    App, Coordinate, LocationError, LocationFix, MapCamera, MapGestures, MapStyle, MarkerAnchor,
    Reply, Tester, View,
};
use std::time::Duration;

const POINT: Coordinate = Coordinate::new(45.0, 3.0);

#[test]
fn a_marker_can_change_anchor_and_recenter_without_enabling_rotation() {
    let view = |revision: &u32, v: &mut View<u32>| {
        #[cfg(not(target_os = "android"))]
        let style = MapStyle::Standard;
        #[cfg(target_os = "android")]
        let style = MapStyle::Url("asset://streets.json".into());
        let map = v
            .map(style, |map| {
                map.marker("first", POINT, |_| {});
                let anchor = if *revision == 0 {
                    MarkerAnchor::Bottom
                } else {
                    MarkerAnchor::Center
                };
                map.anchored_marker("second", POINT, anchor, |v| {
                    v.label("Recenter");
                })
                .on_tap(*revision + 1);
            })
            .key("sample")
            .shows_compass(false)
            .gestures(MapGestures {
                rotate: false,
                pitch: false,
                ..Default::default()
            })
            .camera(MapCamera::Track {
                heading: true,
                revision: *revision,
            });
        #[cfg(not(target_os = "android"))]
        let map = map.shows_scale(true).shows_points_of_interest(false);
        let _ = map;
    };
    let mut app = Tester::new(App::new(0, view, |state, revision, _| *state = revision));
    let map = app.map("sample").unwrap();
    assert_eq!(
        map.marker_anchors,
        [MarkerAnchor::Center, MarkerAnchor::Bottom]
    );
    assert!(map.gesture_options.pan && map.gesture_options.zoom);
    assert!(!map.gesture_options.rotate && !map.gesture_options.pitch);
    assert!(!map.shows_compass);
    #[cfg(not(target_os = "android"))]
    {
        assert!(map.shows_scale);
        assert_eq!(map.shows_points_of_interest, Some(false));
    }
    assert!(!app.is_watching_location());
    app.tap("second");
    let map = app.map("sample").unwrap();
    assert_eq!(map.marker_anchors[1], MarkerAnchor::Center);
    assert_eq!(
        map.camera,
        Some(MapCamera::Track {
            heading: true,
            revision: 1
        })
    );
}

#[test]
fn foreground_fixes_share_the_coordinate_watch_and_single_request() {
    type Fix = Result<LocationFix, LocationError>;
    let mut app = Tester::new(App::new(
        Vec::<Fix>::new(),
        |_, v| {
            v.button("Once", None);
            v.watch_location_fix(Some);
        },
        |fixes, msg, commands| match msg {
            None => commands.location_fix(Duration::from_secs(5), Some),
            Some(result) => fixes.push(result),
        },
    ));
    let fix = LocationFix::new(POINT, Some(321.25));
    app.tap("Once");
    app.reply(Reply::LocationFix(Ok(fix)));
    app.location_fix(Ok(LocationFix::new(POINT, Some(0.0))));
    app.location(Ok(POINT));
    app.tap("Once");
    app.reply(Reply::Location(Err(LocationError::Timeout)));
    assert_eq!(
        app.state()[0].unwrap().horizontal_accuracy_meters,
        Some(321.25)
    );
    assert_eq!(
        app.state()[1].unwrap().horizontal_accuracy_meters,
        Some(0.0)
    );
    assert_eq!(app.state()[2].unwrap().horizontal_accuracy_meters, None);
    assert_eq!(app.state()[3], Err(LocationError::Timeout));
}

#[test]
fn coordinate_only_apps_still_receive_rich_fixes() {
    let mut app = Tester::new(App::new(
        Vec::new(),
        |_, v| {
            v.watch_location(Some);
            v.button("Once", None);
        },
        |positions, msg, commands| match msg {
            None => commands.location(Duration::from_secs(5), Some),
            Some(result) => positions.push(result),
        },
    ));
    let fix = LocationFix::new(POINT, Some(10.0));
    app.tap("Once");
    app.reply(Reply::LocationFix(Ok(fix)));
    app.location_fix(Ok(fix));
    assert_eq!(*app.state(), [Ok(POINT), Ok(POINT)]);
}
