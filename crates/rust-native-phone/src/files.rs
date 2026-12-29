//! The app's own folder, for photos, documents and databases.
//!
//! Other apps can't read it. It stays when the app closes, moves along in the phone's backups
//! and goes away with the app. Use it with [`std::fs`]:
//!
//! ```
//! use std::fs;
//!
//! use rust_native_phone::files;
//!
//! # fn main() -> std::io::Result<()> {
//! let notes = files::folder().join("notes.txt");
//! fs::write(&notes, "Buy milk")?;
//! assert_eq!(fs::read_to_string(&notes)?, "Buy milk");
//! # fs::remove_file(notes)
//! # }
//! ```
//!
//! Save the names of files, not whole paths. iOS moves the folder when the app is updated.

use std::path::PathBuf;

use crate::platform;

/// Where the folder is. On a computer it is a folder for temporary files.
///
/// # Panics
///
/// If the phone can't make the folder, or on Android before the app has started.
#[must_use]
pub fn folder() -> PathBuf {
    platform::folder()
}
