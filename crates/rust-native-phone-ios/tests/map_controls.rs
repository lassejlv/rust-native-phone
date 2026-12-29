//! MapKit's user annotation and camera policy without starting a provider.
#![cfg(not(target_os = "android"))]

#[path = "../src/map/user.rs"]
mod user;

use rust_native_phone_core::{App, Coordinate, MapCamera, MapStyle, Tester, View};
use user::User;

#[test]
fn ordinary_follow_keeps_the_app_pin_and_does_not_check_permission() {
    let point = Coordinate::new(20.0, 1.0);
    let view = move |_: &(), v: &mut View<()>| {
        v.map(MapStyle::Muted, |map| map.user_position(point))
            .key("map")
            .camera(MapCamera::Follow);
    };
    let app = Tester::new(App::new((), view, |_, _, _| {}));
    let map = app.map("map").unwrap();
    let user = User::for_map(&map, || panic!("no native provider requested"));
    assert_eq!(user, User::Pin(point));
    assert!(!user.native());
}

#[test]
fn tracking_requires_an_active_authorized_map_and_suppresses_duplicate_pins() {
    let view = |_: &(), v: &mut View<()>| {
        v.map(MapStyle::Hybrid, |_| {})
            .shows_user_location(true)
            .key("map");
    };
    let app = Tester::new(App::new((), view, |_, _, _| {}));
    let mut map = app.map("map").unwrap();
    assert_eq!(User::for_map(&map, || false), User::Hidden);
    assert_eq!(User::for_map(&map, || true), User::Dot);
    map.shows_user_location = false;
    map.user_position = Some(Coordinate::new(20.0, 1.0));
    map.camera = Some(MapCamera::Track {
        heading: true,
        revision: 3,
    });
    let active = User::for_map(&map, || true);
    assert!(active.native());
    assert_eq!(
        active,
        User::Tracking {
            heading: true,
            revision: 3
        }
    );
    assert!(!User::for_map(&map, || false).native());
    map.user_position = None;
    assert_eq!(active, User::for_map(&map, || true));
    map.camera = Some(MapCamera::Track {
        heading: true,
        revision: 4,
    });
    assert_ne!(active, User::for_map(&map, || true));
}
