//! What only exists in iOS builds: UIKit itself, and a way to put its views in an app.
//!
//! Wrap any `UIView` with [`native_view`] and show it with `v.native(…)`:
//!
//! ```no_run
//! # #[cfg(target_os = "ios")]
//! # fn view(v: &mut rust_native_phone::View<()>) {
//! use rust_native_phone::ios::{native_view, objc2::rc::Retained, objc2_ui_kit::UIPageControl};
//!
//! v.native(native_view(|mtm| {
//!     let dots = UIPageControl::new(mtm);
//!     dots.setNumberOfPages(3);
//!     Retained::into_super(Retained::into_super(dots))
//! }));
//! # }
//! ```
//!
//! Add other frameworks, such as `objc2-map-kit`, as dependencies of your app under
//! `[target.'cfg(target_os = "ios")'.dependencies]`.

pub use objc2;
pub use objc2_foundation;
pub use objc2_ui_kit;
pub use rust_native_phone_ios::{NativeEvents, native_view, native_view_with_update};
