use std::sync::{Arc, RwLock};

use jni::{Env, JavaVM, errors::Result, jni_sig, jni_str, objects::JObject, refs::Global};

type HostRef = Arc<Global<JObject<'static>>>;

/// The Kotlin host that owns the current activity's views.
static HOST: RwLock<Option<HostRef>> = RwLock::new(None);

pub(crate) fn set_host(host: Global<JObject<'static>>) {
    *HOST
        .write()
        .expect("no thread panics while holding the lock") = Some(Arc::new(host));
}

/// Call the Kotlin host from any thread.
///
/// The lock is released first, because the host may call back into Rust.
pub(crate) fn try_call<T>(
    work: impl FnOnce(&mut Env<'_>, &JObject<'static>) -> Result<T>,
) -> Result<T> {
    let host = HOST
        .read()
        .expect("no thread panics while holding the lock")
        .clone()
        .expect("the activity starts before any app code runs");
    JavaVM::singleton()?.attach_current_thread(|env| work(env, host.as_ref()))
}

/// Call the Kotlin host and stop with the exception message if it throws.
pub(crate) fn call<T>(work: impl FnOnce(&mut Env<'_>, &JObject<'static>) -> Result<T>) -> T {
    try_call(work).unwrap_or_else(|error| panic!("an Android call failed: {error:?}"))
}

/// Use any Android API through JNI, starting from the app's activity.
///
/// ```no_run
/// # #[cfg(target_os = "android")]
/// # fn example() -> jni::errors::Result<()> {
/// use jni::{jni_sig, jni_str};
///
/// rust_native_phone_android::with_activity(|env, activity| {
///     env.call_method(activity, jni_str!("finish"), jni_sig!("()V"), &[])?;
///     Ok(())
/// })
/// # }
/// ```
///
/// # Errors
///
/// If Android throws or a class or method doesn't exist.
///
/// # Panics
///
/// If called before the app has launched.
pub fn with_activity<T>(work: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T>) -> Result<T> {
    try_call(|env, host| {
        let activity = env
            .call_method(
                host,
                jni_str!("activity"),
                jni_sig!("()Landroidx/appcompat/app/AppCompatActivity;"),
                &[],
            )?
            .l()?;
        work(env, &activity)
    })
}
