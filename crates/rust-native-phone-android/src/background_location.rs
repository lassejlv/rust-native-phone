use rust_native_phone_core::{
    BackgroundLocationError as Error, BackgroundLocationEvent as Update,
    BackgroundLocationPermission as Permission, BackgroundLocationStatus, Coordinate, Event, Reply,
    Token,
};

fn error(reason: &str) -> Error {
    match reason {
        "denied" => Error::Denied,
        "notifications" => Error::NotificationsDisabled,
        "limit" => Error::Limit,
        "busy" => Error::Busy,
        _ => Error::Unavailable,
    }
}

fn status(text: &str) -> Option<BackgroundLocationStatus> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(BackgroundLocationStatus {
        permission: match value["permission"].as_str()? {
            "unknown" => Permission::NotDetermined,
            "denied" => Permission::Denied,
            "foreground" => Permission::WhenInUse,
            "always" => Permission::Always,
            _ => return None,
        },
        updating: value["updating"].as_bool()?,
        geofences: serde_json::from_value(value["geofences"].clone()).ok()?,
    })
}

pub(crate) fn event(token: Token, kind: i32, text: &str) -> Event {
    let update = match kind {
        190 => {
            return Event::Reply {
                token,
                reply: Reply::BackgroundLocation(status(text).ok_or_else(|| error(text))),
            };
        }
        191 => serde_json::from_str::<[f64; 2]>(text)
            .ok()
            .map(|[lat, lon]| Coordinate::new(lat, lon))
            .filter(|point| point.is_valid())
            .map_or(Update::Failed(Error::Unavailable), Update::Position),
        192 if !text.is_empty() => Update::Entered(text.into()),
        193 if !text.is_empty() => Update::Exited(text.into()),
        194 => Update::Stopped,
        _ => Update::Failed(error(text)),
    };
    Event::BackgroundLocation(update)
}
