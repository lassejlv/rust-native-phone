//! Draws `rust-native-phone` apps with Android views and Material components.
//!
//! Apps use the `rust-native-phone` crate. Its `android` module re-exports the parts of
//! this crate that are useful in app code.
//!
//! The `java` and `res` folders next to this crate hold the activity and the views. The
//! build tool compiles them into every app, so apps don't contain any Java themselves.
#![cfg(target_os = "android")]

mod backend;
mod exports;
mod host;
mod output;

pub use backend::{
    device, folder, native_view, secret_get, secret_remove, secret_set, storage_get,
    storage_remove, storage_set,
};
pub use exports::run;
pub use host::with_activity;
