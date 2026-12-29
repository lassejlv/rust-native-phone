use std::{
    cell::OnceCell,
    ffi::{c_char, c_int},
    hint, ptr,
    rc::Rc,
    sync::Arc,
};

use jni::{
    EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    jni_sig, jni_str,
    objects::{JByteArray, JClass, JObject, JObjectArray, JString},
    sys::{jboolean, jdouble, jint},
};
use rust_native_phone_core::{
    App, Date, DateTime, Event, FetchError, Lifecycle, NotificationPermission, Photo, PhotoError,
    PushError, PushEvent, PushService, Reply, Response, Runtime, Slot, Time, Value,
};

use crate::{
    backend::Views,
    host::{set_host, try_call},
    output,
};

thread_local! {
    static RUNTIME: OnceCell<Rc<Runtime<Views>>> = const { OnceCell::new() };
}

unsafe extern "C" {
    /// The app's own entry point. The build tool links it into the same library.
    fn main(argc: c_int, argv: *const *const c_char) -> c_int;
}

pub(crate) fn runtime() -> Option<Rc<Runtime<Views>>> {
    RUNTIME.with(|cell| cell.get().cloned())
}

pub(crate) fn send(event: Event) {
    if let Some(runtime) = runtime() {
        runtime.send(event);
    }
}

/// Launch the app. Call this from `main`. It returns once the app is ready to show.
///
/// # Panics
///
/// If called more than once.
pub fn run<S: 'static, M: 'static>(app: App<S, M>) {
    keep_exports();
    let program = app.into_program(Arc::new(|| {
        let posted = try_call(|env, host| {
            env.call_method(host, jni_str!("wake"), jni_sig!("()V"), &[])?;
            Ok(())
        });
        if let Err(error) = posted {
            eprintln!("couldn't wake the app: {error:?}");
        }
    }));
    let started = Rc::new(Runtime::new(Views::default(), program));
    RUNTIME.with(|cell| {
        assert!(cell.set(started).is_ok(), "the app is already running");
    });
}

/// Refer to everything the JVM looks up by name, so the linker keeps it.
fn keep_exports() {
    #[cfg(feature = "background-jobs")]
    hint::black_box([
        crate::background::Java_dev_rustnative_phone_Native_startJob as *const (),
        crate::background::Java_dev_rustnative_phone_Native_stopJob as *const (),
        crate::background::Java_dev_rustnative_phone_Native_jobResult as *const (),
    ]);
    hint::black_box([
        crate::socket::Java_dev_rustnative_phone_Native_socketBytes as *const (),
        crate::animation::Java_dev_rustnative_phone_Native_motionFrame as *const (),
        Java_dev_rustnative_phone_Native_start as *const (),
        Java_dev_rustnative_phone_Native_input as *const (),
        Java_dev_rustnative_phone_Native_mount as *const (),
        Java_dev_rustnative_phone_Native_reply as *const (),
        Java_dev_rustnative_phone_Native_response as *const (),
        Java_dev_rustnative_phone_Native_chunk as *const (),
        Java_dev_rustnative_phone_Native_lifecycle as *const (),
        crate::adaptive::Java_dev_rustnative_phone_Native_window as *const (),
        Java_dev_rustnative_phone_Native_position as *const (),
        Java_dev_rustnative_phone_Native_link as *const (),
        Java_dev_rustnative_phone_Native_notificationPermission as *const (),
        Java_dev_rustnative_phone_Native_push as *const (),
        Java_dev_rustnative_phone_Native_wake as *const (),
    ]);
}

fn text(env: &jni::Env<'_>, value: &JString<'_>) -> Result<Option<String>> {
    if value.is_null() {
        return Ok(None);
    }
    value.try_to_string(env).map(Some)
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_start<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    host: JObject<'local>,
) {
    env.with_env(|env| -> Result<()> {
        set_host(env.new_global_ref(&host)?);
        if let Some(runtime) = runtime() {
            runtime.backend().reattach();
            runtime.remount();
            return Ok(());
        }
        output::redirect();
        // SAFETY: Rust's entry point ignores its arguments on Android. This runs once,
        // because the app is set from then on.
        unsafe { main(0, ptr::null()) };
        runtime()
            .expect("the app's main function calls rust_native_phone::run")
            .start();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_input<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    id: jint,
    slot: jint,
    kind: jint,
    number: jdouble,
    content: JString<'local>,
) {
    env.with_env(|env| -> Result<()> {
        if (90..=95).contains(&slot) {
            if let Some(runtime) = runtime() {
                let item = text(env, &content)?;
                let event = crate::gestures::input(
                    &runtime.renderer().tree(),
                    id.cast_unsigned(),
                    slot,
                    kind,
                    number,
                    item.as_deref(),
                );
                if let Some(event) = event {
                    runtime.send(event);
                }
            }
            return Ok(());
        }
        let Some(slot) = slot_from(slot) else {
            return Ok(());
        };
        let value = match kind {
            #[cfg(feature = "media")]
            140..=146 => {
                let duration = text(env, &content)?;
                let Some(event) = crate::media::snapshot(kind, number, duration.as_deref()) else {
                    return Ok(());
                };
                Value::Media(event)
            }
            1 => Value::Text(text(env, &content)?.unwrap_or_default()),
            2 => Value::Bool(number != 0.0),
            3 => Value::Number(number),
            4 => Value::Index(whole(number)),
            5 => Value::Date(unpack_date(whole(number))),
            56 => Value::Time(unpack_time(whole(number))),
            57 => Value::DateTime(DateTime {
                date: unpack_date(whole(number / 10_000.0)),
                time: unpack_time(whole(number % 10_000.0)),
            }),
            _ => Value::None,
        };
        send(Event::input(id.cast_unsigned(), slot, value));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Kotlin only sends small whole numbers here"
)]
fn whole(number: f64) -> usize {
    number as usize
}

fn slot_from(code: jint) -> Option<Slot> {
    /// Positions 16 through 31 are swipe actions.
    const SWIPE: jint = 16;
    Some(match code {
        0 => Slot::Press,
        1 => Slot::Change,
        2 => Slot::Submit,
        3 => Slot::Dismiss,
        4 => Slot::Back,
        5 => Slot::Refresh,
        6 => Slot::LongPress,
        SWIPE..=31 => Slot::Swipe(u8::try_from(code - SWIPE).ok()?),
        32 => Slot::NativeEvent,
        48 => Slot::TextLink,
        56 => Slot::Menu,
        100 => Slot::AccessibilityAction,
        #[cfg(feature = "media")]
        140 => Slot::Media,
        _ => return None,
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_position<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    token: jint,
    watch: jboolean,
    status: jint,
    latitude: jdouble,
    longitude: jdouble,
) {
    use rust_native_phone_core::{Coordinate, LocationError, LocationPermission};
    env.with_env(|_| -> Result<()> {
        let token = token.cast_unsigned();
        let result = match status {
            0 => Ok(Coordinate::new(latitude, longitude)),
            1 => Err(LocationError::Denied),
            2 => Err(LocationError::Timeout),
            4..=6 => {
                let permission = match status {
                    4 => LocationPermission::Granted,
                    5 => LocationPermission::Denied,
                    _ => LocationPermission::NotDetermined,
                };
                send(Event::Reply {
                    token,
                    reply: Reply::LocationPermission(permission),
                });
                return Ok(());
            }
            _ => Err(LocationError::Unavailable),
        };
        if watch {
            if let Some(runtime) = runtime() {
                runtime.location(result);
            }
        } else {
            send(Event::Reply {
                token,
                reply: Reply::Location(result),
            });
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// Kotlin sends minutes as `hhmm`, alone or appended to `yyyymmdd`.
fn unpack_time(packed: usize) -> Time {
    Time {
        hour: u8::try_from(packed / 100).unwrap_or_default(),
        minute: u8::try_from(packed % 100).unwrap_or_default(),
    }
}

/// Kotlin sends dates as `yyyymmdd`.
fn unpack_date(packed: usize) -> Date {
    Date {
        year: i32::try_from(packed / 10_000).unwrap_or(1970),
        month: u8::try_from(packed / 100 % 100).unwrap_or(1),
        day: u8::try_from(packed % 100).unwrap_or(1),
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_mount<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    id: jint,
) {
    env.with_env(|_| -> Result<()> {
        if let Some(runtime) = runtime() {
            runtime.mount(id.cast_unsigned());
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_reply<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    token: jint,
    kind: jint,
    index: jint,
    content: JString<'local>,
) {
    env.with_env(|env| -> Result<()> {
        let reply = match kind {
            190..=195 => {
                send(crate::background_location::event(
                    token.cast_unsigned(),
                    kind,
                    &text(env, &content)?.unwrap_or_default(),
                ));
                return Ok(());
            }
            1 => Reply::Cancelled,
            2 => Reply::Index(usize::try_from(index).unwrap_or(0)),
            3 => Reply::Text(text(env, &content)?),
            4 => Reply::Flag(index != 0),
            64 | 65 => crate::account::sign_in_reply(kind, index, text(env, &content)?),
            110..=113 => crate::socket::event(kind, index, text(env, &content)?),
            130 | 131 => crate::biometrics::reply(kind, text(env, &content)?.as_deref()),
            150 | 151 => crate::documents::decode(kind, index, text(env, &content)?),
            160 => Reply::Radio(
                text(env, &content)?
                    .and_then(|json| serde_json::from_str(&json).ok())
                    .unwrap_or(Err(rust_native_phone_core::RadioError::Failed)),
            ),
            170 | 171 => {
                use rust_native_phone_core::{StoreError, StoreReply};
                let response = text(env, &content)?.unwrap_or_default();
                let answer: StoreReply = serde_json::from_str(&response)
                    .unwrap_or(StoreReply::Error(StoreError::Failed));
                if kind == 171 {
                    send(Event::PurchaseUpdate(answer.into_purchases()));
                    return Ok(());
                }
                Reply::Store(answer)
            }
            5 => {
                let text = text(env, &content)?.unwrap_or_default();
                Reply::Photo(match index {
                    0 => Ok(Photo::new(text)),
                    1 => Err(PhotoError::Cancelled),
                    2 => Err(PhotoError::NotAllowed),
                    3 => Err(PhotoError::NoCamera),
                    _ => Err(PhotoError::Failed(text)),
                })
            }
            _ => Reply::Done,
        };
        send(Event::Reply {
            token: token.cast_unsigned(),
            reply,
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_notificationPermission<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    token: jint,
    status: JString<'local>,
) {
    env.with_env(|env| -> Result<()> {
        let permission = match status.try_to_string(env)?.as_str() {
            "authorized" => NotificationPermission::Authorized,
            "denied" => NotificationPermission::Denied,
            "not_determined" => NotificationPermission::NotDetermined,
            _ => NotificationPermission::Unavailable,
        };
        send(Event::Reply {
            token: token.cast_unsigned(),
            reply: Reply::NotificationPermission(permission),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_push<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    kind: JString<'local>,
    value: JString<'local>,
) {
    env.with_env(|env| -> Result<()> {
        let value = value.try_to_string(env)?;
        let event = match kind.try_to_string(env)?.as_str() {
            "registered" => PushEvent::Registered {
                service: PushService::Fcm,
                token: value,
            },
            "not_authorized" => PushEvent::RegistrationFailed(PushError::NotAuthorized),
            "not_configured" => PushEvent::RegistrationFailed(PushError::NotConfigured),
            "registration_failed" => PushEvent::RegistrationFailed(PushError::Failed(value)),
            "received" => PushEvent::Received(value),
            "opened" => PushEvent::Opened(value),
            _ => return Ok(()),
        };
        send(Event::Push(event));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_response<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    token: jint,
    status: jint,
    headers: JObjectArray<'local, JString<'local>>,
    body: JByteArray<'local>,
    error: JString<'local>,
) {
    env.with_env(|env| -> Result<()> {
        let answer = match text(env, &error)? {
            Some(message) => Err(FetchError::new(message)),
            None => {
                let count = headers.len(env)? / 2;
                let mut fields = Vec::with_capacity(count);
                for i in 0..count {
                    let name = headers.get_element(env, i * 2)?;
                    let value = headers.get_element(env, i * 2 + 1)?;
                    fields.push((name.try_to_string(env)?, value.try_to_string(env)?));
                }
                Ok(Response {
                    status: u16::try_from(status).unwrap_or(0),
                    headers: fields,
                    body: env.convert_byte_array(&body)?,
                })
            }
        };
        send(Event::Reply {
            token: token.cast_unsigned(),
            reply: Reply::Response(answer),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_chunk<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    token: jint,
    bytes: JByteArray<'local>,
) {
    env.with_env(|env| -> Result<()> {
        send(Event::Reply {
            token: token.cast_unsigned(),
            reply: Reply::Chunk(env.convert_byte_array(&bytes)?),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_lifecycle<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    foreground: jboolean,
) {
    env.with_env(|_| -> Result<()> {
        send(Event::Lifecycle(if foreground {
            Lifecycle::Foreground
        } else {
            Lifecycle::Background
        }));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_link<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    link: JString<'local>,
) {
    env.with_env(|env| -> Result<()> {
        if let Some(event) = text(env, &link)?.and_then(Event::view_link) {
            send(event);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_rustnative_phone_Native_wake<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) {
    env.with_env(|_| -> Result<()> {
        send(Event::Wake);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}
