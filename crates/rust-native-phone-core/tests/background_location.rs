//! App-wide commands and synthetic region transitions without location services.

use rust_native_phone_core::{
    App, BackgroundLocationError as Error, BackgroundLocationEvent as Update,
    BackgroundLocationOperation as Operation, BackgroundLocationPermission as Permission,
    BackgroundLocationResult, BackgroundLocationStatus, Coordinate, EffectKind, Geofence, Reply,
    Tester,
};

const POINT: Coordinate = Coordinate::new(51.5, -0.1);

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn android_commands_keep_coordinates_numeric_and_names_intact() {
    let region = Geofence::new("A, øst", POINT, 250.0).unwrap();
    let request = serde_json::to_value(Operation::Monitor(region)).unwrap();
    assert_eq!(
        request,
        serde_json::json!({
            "operation": "Monitor",
            "value": {
                "id": "A, øst",
                "center": { "latitude": 51.5, "longitude": -0.1 },
                "radius": 250.0,
            }
        })
    );
    assert_eq!(
        serde_json::to_value(Operation::StopGeofence("A, øst".into())).unwrap(),
        serde_json::json!({"operation": "StopGeofence", "value": "A, øst"})
    );
}

#[test]
fn invalid_circles_never_reach_the_platform() {
    for id in ["", "   ", "a\0b", &"a".repeat(129)] {
        assert_eq!(Geofence::new(id, POINT, 200.0), Err(Error::InvalidRegion));
    }
    for center in [
        Coordinate::new(90.1, 0.0),
        Coordinate::new(0.0, -180.1),
        Coordinate::new(f64::NAN, 0.0),
    ] {
        assert_eq!(
            Geofence::new("park", center, 200.0),
            Err(Error::InvalidRegion)
        );
    }
    for radius in [-1.0, 0.0, 100_001.0, f64::INFINITY, f64::NAN] {
        assert_eq!(
            Geofence::new("park", POINT, radius),
            Err(Error::InvalidRegion)
        );
    }
    let garden = Geofence::new("Garden", POINT, 200.0).unwrap();
    assert_eq!(garden.id(), "Garden");
    assert_eq!(garden.center(), POINT);
    assert_eq!(garden.radius_meters(), 200.0);
}

enum Message {
    Ask,
    Start,
    Monitor,
    List,
    StopUpdates,
    StopFence,
    Answer(BackgroundLocationResult),
    Update(Update),
}

#[derive(Default)]
struct State {
    answers: Vec<BackgroundLocationResult>,
    updates: Vec<Update>,
}

fn launch() -> Tester<State, Message> {
    Tester::new(
        App::new(
            State::default(),
            |_, v| {
                v.button("Ask", Message::Ask);
                v.button("Start", Message::Start);
                v.button("Monitor", Message::Monitor);
                v.button("List", Message::List);
                v.button("End updates", Message::StopUpdates);
                v.button("Remove", Message::StopFence);
            },
            |state, message, commands| match message {
                Message::Ask => commands.request_background_location_permission(Message::Answer),
                Message::Start => commands.start_background_location(Message::Answer),
                Message::Monitor => commands.monitor_geofence(
                    Geofence::new("park", POINT, 200.0).unwrap(),
                    Message::Answer,
                ),
                Message::List => commands.background_location_status(Message::Answer),
                Message::StopUpdates => commands.stop_background_location(Message::Answer),
                Message::StopFence => commands.stop_geofence("park", Message::Answer),
                Message::Answer(result) => state.answers.push(result),
                Message::Update(event) => state.updates.push(event),
            },
        )
        .on_background_location(Message::Update),
    )
}

#[test]
fn subscribing_and_listing_cannot_start_sessions_or_prompt() {
    let mut app = launch();
    assert!(app.take_effects().is_empty());
    for (button, operation) in [
        ("List", Operation::Status),
        ("Ask", Operation::RequestPermission),
        ("Start", Operation::Start),
        (
            "Monitor",
            Operation::Monitor(Geofence::new("park", POINT, 200.0).unwrap()),
        ),
        ("End updates", Operation::Stop),
        ("Remove", Operation::StopGeofence("park".into())),
    ] {
        app.tap(button);
        assert_eq!(
            app.take_effects(),
            [EffectKind::BackgroundLocation(operation)]
        );
    }
}

#[test]
fn cold_launch_and_live_events_do_not_consume_command_replies() {
    let mut app = launch();
    app.background_location_event(Update::Entered("park".into()));
    app.tap("List");
    app.background_location_event(Update::Exited("park".into()));
    let status = BackgroundLocationStatus {
        permission: Permission::Always,
        updating: false,
        geofences: vec!["park".into()],
    };
    app.reply(Reply::BackgroundLocation(Ok(status.clone())));
    for error in [Error::Denied, Error::Unavailable, Error::Limit] {
        app.tap("Monitor");
        app.reply(Reply::BackgroundLocation(Err(error)));
    }
    assert_eq!(
        app.state().answers,
        [
            Ok(status),
            Err(Error::Denied),
            Err(Error::Unavailable),
            Err(Error::Limit)
        ]
    );
    assert_eq!(
        app.state().updates,
        [
            Update::Entered("park".into()),
            Update::Exited("park".into())
        ]
    );
}
