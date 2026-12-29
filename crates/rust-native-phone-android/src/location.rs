use rust_native_phone_core::{Coordinate, LocationError, LocationFix, LocationPermission, Reply};

pub(crate) fn position(status: i32, latitude: f64, longitude: f64, accuracy: f64) -> Reply {
    let point = Coordinate::new(latitude, longitude);
    Reply::LocationFix(match status {
        0 if point.is_valid() => Ok(LocationFix::new(point, Some(accuracy))),
        1 => Err(LocationError::Denied),
        2 => Err(LocationError::Timeout),
        4 => return Reply::LocationPermission(LocationPermission::Granted),
        5 => return Reply::LocationPermission(LocationPermission::Denied),
        6 => return Reply::LocationPermission(LocationPermission::NotDetermined),
        _ => Err(LocationError::Unavailable),
    })
}
