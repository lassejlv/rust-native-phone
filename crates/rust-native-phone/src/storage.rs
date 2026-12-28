//! Small values that stay on the phone after the app closes.
//!
//! They go in the user defaults on iOS and the shared preferences on Android. Neither is
//! encrypted, so use [`secrets`](crate::secrets) for passwords and tokens. In tests on a computer they live in memory, one
//! store per thread.
//!
//! Call these from the main thread: in `main`, `view` or `update`.
//!
//! ```
//! use rust_native_phone::storage;
//!
//! storage::set("name", "Freja");
//! assert_eq!(storage::get("name").as_deref(), Some("Freja"));
//! storage::remove("name");
//! assert_eq!(storage::get("name"), None);
//! ```

use crate::platform;

/// Read a saved value.
#[must_use]
pub fn get(key: &str) -> Option<String> {
    platform::storage_get(key)
}

/// Save a value, replacing any earlier one.
pub fn set(key: &str, value: &str) {
    platform::storage_set(key, value);
}

/// Forget a saved value.
pub fn remove(key: &str) {
    platform::storage_remove(key);
}
