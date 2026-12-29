//! The platform-independent half of `rust-native-phone`.
//!
//! Apps use the `rust-native-phone` crate, which re-exports what they need. This crate
//! turns a view function into a tree of elements, finds what changed since the last one
//! and tells a [`Backend`] which native views to create, update and remove.

mod account;
#[cfg(not(target_os = "android"))]
mod activity;
mod animation;
mod app;
mod background_location;
mod commands;
mod device;
mod drawing;
mod effect;
mod element;
mod icon;
mod location;
mod network;
mod notification;
mod photo;
#[doc(hidden)]
pub mod playback;
mod push;
mod query;
mod renderer;
mod router;
mod runtime;
mod secret;
mod strings;
mod style;
mod styling;
mod tester;
#[cfg(test)]
mod tests;
mod tree;
mod view;

pub use account::*;
#[cfg(not(target_os = "android"))]
pub use activity::{ActivityContent, ActivityOperation, ActivityToken, LiveActivity};
pub use animation::{Animation, Motion, Pressed};
pub use app::{App, Config, Lifecycle, Program};
pub use background_location::{
    BackgroundLocationError, BackgroundLocationEvent, BackgroundLocationOperation,
    BackgroundLocationPermission, BackgroundLocationResult, BackgroundLocationStatus, Geofence,
};
pub use commands::{Commands, Confirm, Sender, Waker};
pub use device::Device;
pub use drawing::{Drawing, Path, Segment, Shape};
pub use effect::{
    Choice, Dialog, Effect, EffectKind, FetchError, Haptic, Method, Reply, Request, Response, Token,
};
#[cfg(not(target_os = "android"))]
pub use element::AppleSignInButton;
pub use element::{
    Action, ActionSide, Button, ButtonStyle, Common, Date, DatePicker, Detent, Divider, Element,
    Fit, IconView, Image, ImageSource, Insets, Keyboard, Label, List, NativeView, Navigation,
    Picker, PickerStyle, Progress, Role, Row, Screen, Section, Sheet, Slider, Spacer, Stack,
    SwipeAction, Tab, Tabs, TextArea, TextField, Toggle,
};
pub use icon::Icon;
pub use location::{LocationError, LocationPermission};
pub use network::{RequestId, StreamEvent};
pub use notification::Notification;
pub use photo::{Photo, PhotoError};
pub use push::{NotificationPermission, PushError, PushEvent, PushService};
pub use query::{Answer, Query};
pub use renderer::{Backend, Renderer};
pub use router::{Route, Router, fill_path, is_valid_pattern, match_path};
pub use runtime::{Event, Runtime};
pub use secret::SecretError;
pub use strings::{Strings, StringsError};
pub use style::{Align, Color, TextAlign, TextStyle, Weight};
pub use styling::{Appearance, BlurStyle, Decoration, Gradient, RichLabel, RichText, Shadow, Span};
pub use tester::Tester;
pub use tree::{ListChanges, ListSection, Node, NodeId, Tree, list_changes};
pub use view::layers::{Bar, DragSheet, Layer, Layers};
pub use view::map::{Coordinate, Map, MapBuilder, MapCamera, MapLine, MapStyle};
pub use view::{DateTime, Grid, Search, Time, TimePicker};
pub use view::{Handle, ListBuilder, NavigationBuilder, Rows, Slot, TabsBuilder, Value, View};
