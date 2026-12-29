//! Draws `rust-native-phone` apps with UIKit.
//!
//! Apps use the `rust-native-phone` crate. Its `ios` module re-exports the parts of this
//! crate that are useful in app code.
#![cfg(target_os = "ios")]

mod accessibility;
mod account;
mod activity;
mod adaptive;
mod animation;
mod application;
mod backend;
#[cfg(feature = "background-jobs")]
mod background;
mod background_location;
mod biometrics;
mod calendar;
mod controls;
mod documents;
mod drag_sheet;
mod drawing;
mod effects;
mod gestures;
mod images;
mod layers;
mod links;
mod list;
mod location;
mod map;
#[cfg(feature = "media")]
mod media;
mod menus;
mod native;
mod navigation;
mod network;
mod notifications;
mod page;
mod photos;
mod purchases;
mod push;
#[cfg_attr(
    any(target_abi = "sim", target_arch = "x86_64"),
    path = "radios/simulator.rs"
)]
mod radios;
mod row_widths;
mod scrolling;
mod search;
mod secrets;
mod socket;
mod style;
mod typography;

pub use application::run;
pub use effects::{device, folder, storage_get, storage_remove, storage_set};
pub use native::{NativeEvents, native_view, native_view_with_update};
pub use secrets::{secret_get, secret_remove, secret_set};
