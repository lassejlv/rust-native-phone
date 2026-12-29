use std::time::Duration;

#[cfg(target_os = "android")]
use jni::{Env, JValue, errors::Result, jni_sig, jni_str, objects::JObject};
#[cfg(target_os = "android")]
use rust_native_phone_core::MediaCommand;
use rust_native_phone_core::{MediaError, MediaEvent, MediaState};

#[cfg(target_os = "android")]
pub(crate) fn control(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    key: &str,
    command: MediaCommand,
) -> Result<()> {
    let Some(id) =
        crate::exports::runtime().and_then(|runtime| runtime.renderer().tree().find_key(key))
    else {
        return Ok(());
    };
    let (op, millis) = match command {
        MediaCommand::Play => (0, 0),
        MediaCommand::Pause => (1, 0),
        MediaCommand::Seek(time) => (2, i64::try_from(time.as_millis()).unwrap_or(i64::MAX)),
    };
    env.call_method(
        host,
        jni_str!("media"),
        jni_sig!("(IIJ)V"),
        &[
            JValue::Int(id.cast_signed()),
            JValue::Int(op),
            JValue::Long(millis),
        ],
    )?;
    Ok(())
}

pub(crate) fn snapshot(code: i32, millis: f64, duration: Option<&str>) -> Option<MediaEvent> {
    let state = match code {
        140 => MediaState::Loading,
        141 => MediaState::Playing,
        142 => MediaState::Paused,
        143 => MediaState::Completed,
        144 => MediaState::Failed(MediaError::InvalidSource),
        145 => MediaState::Failed(MediaError::Playback),
        146 => MediaState::Failed(MediaError::AudioFocus),
        _ => return None,
    };
    Some(MediaEvent {
        state,
        position: Duration::try_from_secs_f64(millis / 1000.0).ok()?,
        duration: duration
            .and_then(|ms| ms.parse().ok())
            .map(Duration::from_millis),
    })
}
