//! Write a phone app once in Rust and get UIKit on iOS and Material views on Android.
//!
//! An app is a state, a `view` function that describes the screen and an `update` function
//! that changes the state:
//!
//! ```no_run
//! use rust_native_phone::{App, Commands, View};
//!
//! enum Msg {
//!     Add,
//! }
//!
//! fn view(count: &u32, v: &mut View<Msg>) {
//!     v.label(format!("Count: {count}"));
//!     v.button("Add", Msg::Add);
//! }
//!
//! fn update(count: &mut u32, msg: Msg, _: &mut Commands<Msg>) {
//!     match msg {
//!         Msg::Add => *count += 1,
//!     }
//! }
//!
//! fn main() {
//!     rust_native_phone::run(App::new(0, view, update));
//! }
//! ```
//!
//! Build and run it with `cargo phone run ios` or `cargo phone run android`.
//!
//! # Code for one platform
//!
//! [`ios!`], [`android!`] and [`platform!`] pick code while compiling. What isn't for the
//! platform being built never reaches the compiler's later stages or the app. Options that
//! only one platform has, such as `ButtonStyle::Glass`, don't exist in builds for the other
//! one, so using them outside these macros is a compile error instead of a surprise.

#[cfg(target_os = "android")]
pub mod android;
#[cfg(all(debug_assertions, any(target_os = "ios", target_os = "android")))]
mod devtools;
pub mod files;
#[cfg(target_os = "ios")]
pub mod ios;
mod platform;
pub mod secrets;
pub mod storage;

pub use platform::{device, run};
#[cfg(not(target_os = "ios"))]
pub use rust_native_phone_core::GoogleCredential;
pub use rust_native_phone_core::HttpsLink;
pub use rust_native_phone_core::routes;
pub use rust_native_phone_core::{Accessibility, AccessibilityGroup};
pub use rust_native_phone_core::{
    Action, Align, Answer, App, ButtonStyle, Color, Commands, Confirm, Date, Detent, Device,
    EffectKind, FetchError, Fit, Haptic, Icon, ImageSource, Insets, Keyboard, Lifecycle,
    ListBuilder, Method, NativeView, NavigationBuilder, Notification, NotificationPermission,
    Photo, PhotoError, PushError, PushEvent, PushService, Query, Reply, Request, RequestId,
    Response, Role, Route, Router, Rows, SecretError, Sender, StreamEvent, TabsBuilder, Tester,
    TextAlign, TextStyle, View, Weight,
};
#[cfg(not(target_os = "android"))]
pub use rust_native_phone_core::{ActivityContent, ActivityOperation, ActivityToken, LiveActivity};
pub use rust_native_phone_core::{Animation, Motion, PressFeedback, Pressed, Spring};
pub use rust_native_phone_core::{
    Appearance, BlurStyle, Drawing, Element, Gradient, GradientDirection, GradientStop, Node, Path,
    RichText, Segment, Shadow, Shape, Span,
};
#[cfg(not(target_os = "android"))]
pub use rust_native_phone_core::{AppleCredential, AppleCredentialState};
pub use rust_native_phone_core::{AuthenticationError, AuthenticationId, AuthenticationPolicy};
pub use rust_native_phone_core::{
    BackgroundLocationError, BackgroundLocationEvent, BackgroundLocationOperation,
    BackgroundLocationPermission, BackgroundLocationResult, BackgroundLocationStatus, Geofence,
};
pub use rust_native_phone_core::{Bar, Layer};
pub use rust_native_phone_core::{
    BleAttribute, BleCharacteristic, BleDevice, BleEvent, BleService, BleValue, NdefRecord,
    RadioError, RadioReply, RadioRequest, ble_uuid,
};
pub use rust_native_phone_core::{
    BrowserLink, OAuth, OAuthCallback, Preference, SignInError, SignInRequest, sign_in_nonce,
};
pub use rust_native_phone_core::{
    Coordinate, Map, MapBuilder, MapCamera, MapGestures, MapLine, MapStyle, MarkerAnchor,
};
pub use rust_native_phone_core::{DatePickerStyle, DateTime, Time};
pub use rust_native_phone_core::{Document, DocumentError, DocumentExport, DocumentPicker};
pub use rust_native_phone_core::{DragItem, Gesture, Reorder, SwipeDirection};
#[cfg(feature = "background-jobs")]
pub use rust_native_phone_core::{JobContext, JobError, background_job};
pub use rust_native_phone_core::{LocationError, LocationFix, LocationPermission};
#[cfg(feature = "media")]
pub use rust_native_phone_core::{
    Media, MediaCommand, MediaError, MediaEvent, MediaSource, MediaState,
};
pub use rust_native_phone_core::{
    ProductKind, Purchase, PurchaseId, PurchaseOutcome, PurchaseProof, PurchaseState, StoreError,
    StoreProduct, StoreReply, StoreRequest, SubscriptionState,
};
pub use rust_native_phone_core::{Size, SizeClass, SplitPane, WindowMetrics};
pub use rust_native_phone_core::{
    SocketError, SocketEvent, SocketId, SocketMessage, SocketOperation,
};
pub use rust_native_phone_core::{Strings, StringsError};
#[cfg(feature = "async")]
pub use rust_native_phone_core::{TaskId, sleep};

/// Keep code only in iOS builds.
///
/// Works around statements in a function and around whole items such as `use` and `fn`.
///
/// ```
/// use rust_native_phone::{View, ios};
///
/// fn view(_: &(), v: &mut View<()>) {
///     ios! {
///         v.label("Only iPhones show this.");
///     }
/// }
/// ```
#[cfg(target_os = "ios")]
#[macro_export]
macro_rules! ios {
    ($($code:tt)*) => { $($code)* };
}

/// Keep code only in iOS builds.
///
/// Works around statements in a function and around whole items such as `use` and `fn`.
///
/// ```
/// use rust_native_phone::{View, ios};
///
/// fn view(_: &(), v: &mut View<()>) {
///     ios! {
///         v.label("Only iPhones show this.");
///     }
/// }
/// ```
#[cfg(not(target_os = "ios"))]
#[macro_export]
macro_rules! ios {
    ($($code:tt)*) => {};
}

/// Keep code only in Android builds.
///
/// Works around statements in a function and around whole items such as `use` and `fn`.
#[cfg(target_os = "android")]
#[macro_export]
macro_rules! android {
    ($($code:tt)*) => { $($code)* };
}

/// Keep code only in Android builds.
///
/// Works around statements in a function and around whole items such as `use` and `fn`.
#[cfg(not(target_os = "android"))]
#[macro_export]
macro_rules! android {
    ($($code:tt)*) => {};
}

/// Keep code only in builds for a computer, which is where `cargo test` runs.
///
/// Use it to stand in for functions that only exist inside [`ios!`] and [`android!`].
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[macro_export]
macro_rules! host {
    ($($code:tt)*) => { $($code)* };
}

/// Keep code only in builds for a computer, which is where `cargo test` runs.
///
/// Use it to stand in for functions that only exist inside [`ios!`] and [`android!`].
#[cfg(any(target_os = "ios", target_os = "android"))]
#[macro_export]
macro_rules! host {
    ($($code:tt)*) => {};
}

/// Pick a value for the platform being built.
///
/// On a computer, where `cargo test` runs, it gives the `host` value, or the `ios` one if
/// there is none.
///
/// ```
/// use rust_native_phone::{ButtonStyle, platform};
///
/// let style = platform! {
///     ios => ButtonStyle::Glass,
///     android => ButtonStyle::Tonal,
/// };
/// assert_eq!(style, ButtonStyle::Glass);
///
/// let store = platform! {
///     ios => "App Store",
///     android => "Google Play",
///     host => "a test",
/// };
/// assert_eq!(store, "a test");
/// ```
#[cfg(target_os = "ios")]
#[macro_export]
macro_rules! platform {
    (ios => $ios:expr, android => $android:expr $(, host => $host:expr)? $(,)?) => {
        $ios
    };
}

/// Pick a value for the platform being built.
#[cfg(target_os = "android")]
#[macro_export]
macro_rules! platform {
    (ios => $ios:expr, android => $android:expr $(, host => $host:expr)? $(,)?) => {
        $android
    };
}

/// Pick a value for the platform being built.
///
/// On a computer, where `cargo test` runs, it gives the `host` value, or the `ios` one if
/// there is none.
///
/// ```
/// use rust_native_phone::{ButtonStyle, platform};
///
/// let style = platform! {
///     ios => ButtonStyle::Glass,
///     android => ButtonStyle::Tonal,
/// };
/// assert_eq!(style, ButtonStyle::Glass);
///
/// let store = platform! {
///     ios => "App Store",
///     android => "Google Play",
///     host => "a test",
/// };
/// assert_eq!(store, "a test");
/// ```
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[macro_export]
macro_rules! platform {
    (ios => $ios:expr, android => $android:expr, host => $host:expr $(,)?) => {
        $host
    };
    (ios => $ios:expr, android => $android:expr $(,)?) => {
        $ios
    };
}
