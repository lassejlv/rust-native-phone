//! Draws `rust-native-phone` apps with Android views and Material components.
//!
//! Apps use the `rust-native-phone` crate. Its `android` module re-exports the parts of
//! this crate that are useful in app code.
//!
//! The `kotlin` and `res` folders next to this crate hold the activity and the views.
//! `cargo phone` compiles them into each app, so app authors only write Rust.
#![cfg(target_os = "android")]

mod account;
mod adaptive;
mod animation;
mod backend;
#[cfg(feature = "background-jobs")]
mod background;
mod background_location;
mod biometrics;
mod documents;
mod exports;
mod gestures;
mod host;
mod location;
#[cfg(feature = "media")]
mod media;
mod native;
mod output;
mod props;
mod socket;

pub use backend::{
    device, folder, secret_get, secret_remove, secret_set, storage_get, storage_remove, storage_set,
};
pub use exports::run;
pub use host::with_activity;
pub use native::{native_view, native_view_with_update};
