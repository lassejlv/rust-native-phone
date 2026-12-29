//! Draws `rust-native-phone` apps with UIKit.
//!
//! Apps use the `rust-native-phone` crate. Its `ios` module re-exports the parts of this
//! crate that are useful in app code.
#![cfg(target_os = "ios")]

mod application;
mod backend;
mod calendar;
mod controls;
mod effects;
mod images;
mod list;
mod menus;
mod notifications;
mod page;
mod photos;
mod scrolling;
mod search;
mod secrets;
mod style;

pub use application::run;
pub use controls::native_view;
pub use effects::{device, folder, storage_get, storage_remove, storage_set};
pub use secrets::{secret_get, secret_remove, secret_set};
