//! Decode player callbacks without a JVM.
#![cfg(all(feature = "media", not(target_os = "android")))]

#[path = "../src/media.rs"]
mod media;

use rust_native_phone_core::{MediaError, MediaEvent, MediaState};
use std::time::Duration;

#[test]
fn milliseconds_and_unknown_durations_survive_the_bridge() {
    assert_eq!(
        media::snapshot(141, 2345.0, Some("8000")),
        Some(MediaEvent {
            state: MediaState::Playing,
            position: Duration::from_millis(2345),
            duration: Some(Duration::from_secs(8)),
        })
    );
    assert_eq!(media::snapshot(140, 0.0, None).unwrap().duration, None);
    assert_eq!(
        media::snapshot(143, 8000.0, Some("8000")).unwrap().state,
        MediaState::Completed
    );
    assert_eq!(
        media::snapshot(146, 0.0, None).unwrap().state,
        MediaState::Failed(MediaError::AudioFocus)
    );
    assert!(media::snapshot(141, f64::NAN, None).is_none());
    assert!(media::snapshot(147, 0.0, None).is_none());
}
