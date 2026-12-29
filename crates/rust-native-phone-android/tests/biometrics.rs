//! The bridge must never treat a capability check or an unknown status as authentication.
#![cfg(not(target_os = "ios"))]

#[path = "../src/biometrics.rs"]
mod biometrics;

use biometrics::reply;
use rust_native_phone_core::{AuthenticationError as Error, Reply};

#[test]
fn only_prompt_success_authenticates() {
    assert_eq!(
        reply(130, Some("available")),
        Reply::AuthenticationAvailability(Ok(()))
    );
    assert_eq!(
        reply(131, Some("authenticated")),
        Reply::Authentication(Ok(()))
    );
    for status in [None, Some("available"), Some("unknown")] {
        assert_eq!(
            reply(131, status),
            Reply::Authentication(Err(Error::Unavailable))
        );
    }
}

#[test]
fn preserves_actionable_failures() {
    for (status, error) in [
        ("locked_out", Error::LockedOut),
        ("not_enrolled", Error::NotEnrolled),
        ("not_configured", Error::NotConfigured),
        ("denied", Error::Denied),
        ("cancelled", Error::Cancelled),
        ("interrupted", Error::Interrupted),
        ("busy", Error::Busy),
    ] {
        assert_eq!(reply(131, Some(status)), Reply::Authentication(Err(error)));
    }
}
