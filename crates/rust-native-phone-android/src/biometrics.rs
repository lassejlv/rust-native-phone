use rust_native_phone_core::{AuthenticationError as Error, Reply};

pub(crate) fn reply(kind: i32, status: Option<&str>) -> Reply {
    let result = match (kind, status) {
        (130, Some("available")) | (131, Some("authenticated")) => Ok(()),
        (130, Some("indeterminate")) => Err(Error::Indeterminate),
        (_, Some("not_configured")) => Err(Error::NotConfigured),
        (_, Some("not_enrolled")) => Err(Error::NotEnrolled),
        (_, Some("locked_out")) => Err(Error::LockedOut),
        (_, Some("denied")) => Err(Error::Denied),
        (_, Some("cancelled")) => Err(Error::Cancelled),
        (_, Some("interrupted")) => Err(Error::Interrupted),
        (_, Some("busy")) => Err(Error::Busy),
        (_, Some("invalid_reason")) => Err(Error::InvalidReason),
        _ => Err(Error::Unavailable),
    };
    if kind == 130 {
        Reply::AuthenticationAvailability(result)
    } else {
        Reply::Authentication(result)
    }
}
