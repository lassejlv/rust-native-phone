//! Passwords and tokens, encrypted by the phone.
//!
//! They go in the Keychain on iOS, where only this app can read them while the phone is
//! unlocked. On Android they are encrypted with a key that never leaves the Keystore. Neither
//! moves to another phone through a backup, so be ready to ask the user to sign in again.
//!
//! iOS keeps secrets when the app is deleted. Remove them when the user signs out.
//!
//! In tests on a computer they live in memory, one store per thread.
//!
//! ```
//! use rust_native_phone::secrets;
//!
//! # fn main() -> Result<(), rust_native_phone::SecretError> {
//! secrets::set("token", "s3cr3t")?;
//! assert_eq!(secrets::get("token")?.as_deref(), Some("s3cr3t"));
//! secrets::remove("token")?;
//! assert_eq!(secrets::get("token")?, None);
//! # Ok(())
//! # }
//! ```

use rust_native_phone_core::SecretError;

use crate::platform;

/// Read a secret, or `None` if there isn't one with this name.
///
/// # Errors
///
/// If the phone can't decrypt it, for example while it is locked.
pub fn get(key: &str) -> Result<Option<String>, SecretError> {
    platform::secret_get(key)
}

/// Keep a secret, replacing any earlier one with this name.
///
/// # Errors
///
/// If the phone can't encrypt it, for example while it is locked.
pub fn set(key: &str, value: &str) -> Result<(), SecretError> {
    platform::secret_set(key, value)
}

/// Forget a secret. Forgetting one that doesn't exist is fine.
///
/// # Errors
///
/// If the phone refuses to remove it.
pub fn remove(key: &str) -> Result<(), SecretError> {
    platform::secret_remove(key)
}
