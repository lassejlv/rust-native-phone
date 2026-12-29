//! What only exists in Android builds: a way to put any Android view in an app and to reach
//! the rest of Android.
//!
//! Both work through the [`jni`] crate, so add it to your app:
//!
//! ```toml
//! [target.'cfg(target_os = "android")'.dependencies]
//! jni = "0.22"
//! ```
//!
//! Wrap any `android.view.View` with [`native_view`] and show it with `v.native(…)`:
//!
//! ```no_run
//! # #[cfg(target_os = "android")]
//! # fn view(v: &mut rust_native_phone::View<()>) {
//! use jni::{JValue, jni_sig, jni_str};
//! use rust_native_phone::android::native_view;
//!
//! v.native(native_view(|env, context| {
//!     env.new_object(
//!         jni_str!("android/widget/CalendarView"),
//!         jni_sig!("(Landroid/content/Context;)V"),
//!         &[JValue::Object(context)],
//!     )
//! }));
//! # }
//! ```
//!
//! [`with_activity`] reaches every other Android API.

pub use rust_native_phone_android::{native_view, native_view_with_update, with_activity};
