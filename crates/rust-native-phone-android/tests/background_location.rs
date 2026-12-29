//! Background location bridge decoding on the host.
#![cfg(not(target_os = "ios"))]

#[path = "../src/background_location.rs"]
mod background_location;

use background_location::event;
use rust_native_phone_core::{
    BackgroundLocationError as Error, BackgroundLocationEvent as Update,
    BackgroundLocationPermission as Permission, BackgroundLocationStatus, Coordinate, Event, Reply,
};

#[test]
fn status_keeps_the_command_token_and_geofence_names() {
    let status = r#"{"permission":"always","updating":true,"geofences":["A","Park, west"]}"#;
    assert_eq!(
        event(32, 190, status),
        Event::Reply {
            token: 32,
            reply: Reply::BackgroundLocation(Ok(BackgroundLocationStatus {
                permission: Permission::Always,
                updating: true,
                geofences: vec!["A".into(), "Park, west".into()],
            })),
        }
    );
    for (text, error) in [
        ("denied", Error::Denied),
        ("notifications", Error::NotificationsDisabled),
        ("limit", Error::Limit),
        ("busy", Error::Busy),
        ("{}", Error::Unavailable),
    ] {
        assert_eq!(
            event(7, 190, text),
            Event::Reply {
                token: 7,
                reply: Reply::BackgroundLocation(Err(error))
            }
        );
    }
}

#[test]
fn unsolicited_events_are_not_replies_or_foreground_positions() {
    for (code, text, expected) in [
        (
            191,
            "[51.5,-0.1]",
            Update::Position(Coordinate::new(51.5, -0.1)),
        ),
        (191, "[99.0,0]", Update::Failed(Error::Unavailable)),
        (192, "park", Update::Entered("park".into())),
        (193, "park", Update::Exited("park".into())),
        (194, "", Update::Stopped),
        (195, "denied", Update::Failed(Error::Denied)),
    ] {
        assert_eq!(event(0, code, text), Event::BackgroundLocation(expected));
    }
}
