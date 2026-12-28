#[cfg(target_os = "android")]
pub(crate) use rust_native_phone_android::{storage_get, storage_remove, storage_set};
#[cfg(target_os = "ios")]
pub(crate) use rust_native_phone_ios::{storage_get, storage_remove, storage_set};

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) use host::{storage_get, storage_remove, storage_set};

use rust_native_phone_core::{App, Device};

/// Launch the app. Make this the last thing `main` does.
///
/// On a computer it explains how to run the app on a phone and exits with status 2. Use
/// [`Tester`](crate::Tester) to try the app there.
///
/// # Panics
///
/// If called more than once or away from the main thread.
pub fn run<S: 'static, M: 'static>(app: App<S, M>) {
    #[cfg(target_os = "ios")]
    rust_native_phone_ios::run(app);
    #[cfg(target_os = "android")]
    rust_native_phone_android::run(app);
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    host::run(app);
}

/// Describe the phone the app is running on.
///
/// # Panics
///
/// If called away from the main thread.
#[must_use]
pub fn device() -> Device {
    #[cfg(target_os = "ios")]
    return rust_native_phone_ios::device();
    #[cfg(target_os = "android")]
    return rust_native_phone_android::device();
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    host::device()
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod host {
    use std::{cell::RefCell, collections::HashMap, process};

    use rust_native_phone_core::{App, Device};

    thread_local! {
        static STORAGE: RefCell<HashMap<String, String>> = RefCell::default();
    }

    pub(crate) fn storage_get(key: &str) -> Option<String> {
        STORAGE.with_borrow(|values| values.get(key).cloned())
    }

    pub(crate) fn storage_set(key: &str, value: &str) {
        STORAGE.with_borrow_mut(|values| values.insert(key.to_owned(), value.to_owned()));
    }

    pub(crate) fn storage_remove(key: &str) {
        STORAGE.with_borrow_mut(|values| values.remove(key));
    }

    pub(crate) fn run<S, M>(_: App<S, M>) {
        eprintln!("This app runs on phones. Start it with:\n");
        eprintln!("    cargo phone run ios");
        eprintln!("    cargo phone run android");
        process::exit(2);
    }

    pub(crate) fn device() -> Device {
        Device {
            system: std::env::consts::OS.to_owned(),
            version: String::new(),
            model: "Computer".to_owned(),
            language: "en".to_owned(),
        }
    }
}
