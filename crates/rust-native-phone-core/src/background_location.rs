use std::fmt;

use crate::{Commands, Coordinate, EffectKind, Reply};

/// A circular boundary, identified by an app-specific name.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Geofence {
    id: String,
    center: Coordinate,
    radius: f64,
}

impl Geofence {
    /// Define a region without requesting permission or starting monitoring.
    ///
    /// # Errors
    ///
    /// Returns [`BackgroundLocationError::InvalidRegion`] for an empty or oversized name,
    /// control characters, invalid coordinates or a radius outside 1–100,000 meters.
    pub fn new(
        id: impl Into<String>,
        center: Coordinate,
        radius_meters: f64,
    ) -> Result<Self, BackgroundLocationError> {
        let id = id.into();
        if id.trim().is_empty()
            || id.len() > 128
            || id.chars().any(char::is_control)
            || !center.is_valid()
            || !(1.0..=100_000.0).contains(&radius_meters)
        {
            return Err(BackgroundLocationError::InvalidRegion);
        }
        Ok(Self {
            id,
            center,
            radius: radius_meters,
        })
    }

    /// The same name is used for listing, events and removal.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The center in degrees.
    #[must_use]
    pub fn center(&self) -> Coordinate {
        self.center
    }

    /// Distance from the center to the boundary.
    #[must_use]
    pub fn radius_meters(&self) -> f64 {
        self.radius
    }
}

/// Location authorization, independent of whether updates are running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundLocationPermission {
    /// Obtain foreground access first.
    NotDetermined,
    /// Location access is disabled or restricted.
    Denied,
    /// Can continue a user-started session with a visible system indicator.
    WhenInUse,
    /// The OS allows access outside a user-started session.
    Always,
}

/// A snapshot after a background location command completes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundLocationStatus {
    /// Current system authorization.
    pub permission: BackgroundLocationPermission,
    /// Whether a continuous update session is running.
    pub updating: bool,
    /// Sorted names registered by this framework, not a guarantee of delivery.
    pub geofences: Vec<String>,
}

/// Why a session or region operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundLocationError {
    /// Location authorization is missing or insufficient.
    Denied,
    /// The feature is not configured, the service is disabled or the OS rejected it.
    Unavailable,
    /// Android can't show the required ongoing notification.
    #[cfg(not(target_os = "ios"))]
    NotificationsDisabled,
    /// The platform cannot monitor this circle.
    InvalidRegion,
    /// The app has reached its region limit.
    Limit,
    /// Another operation is in progress or this name is already registered.
    Busy,
}

impl fmt::Display for BackgroundLocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Denied => "Location access denied",
            Self::Unavailable => "Background location unavailable",
            #[cfg(not(target_os = "ios"))]
            Self::NotificationsDisabled => "Allow notifications to start location updates",
            Self::InvalidRegion => "Invalid geofence",
            Self::Limit => "Geofence limit reached",
            Self::Busy => "Location operation pending or geofence already registered",
        })
    }
}

impl std::error::Error for BackgroundLocationError {}

/// An app-wide event, including while a foreground location watch is suspended.
#[derive(Debug, Clone, PartialEq)]
pub enum BackgroundLocationEvent {
    /// A fix during a continuous session.
    Position(Coordinate),
    /// The phone entered the named region.
    Entered(String),
    /// The phone left the named region.
    Exited(String),
    /// The user stopped updates outside the app.
    Stopped,
    /// An asynchronous service or region failure.
    Failed(BackgroundLocationError),
}

/// The platform operation requested by a background location command.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "operation", content = "value")
)]
pub enum BackgroundLocationOperation {
    /// Inspect permission, session and monitored names.
    Status,
    /// Ask to upgrade existing foreground access.
    RequestPermission,
    /// Begin continuous updates.
    Start,
    /// End continuous updates.
    Stop,
    /// Register a circle.
    Monitor(Geofence),
    /// Remove one circle by name.
    StopGeofence(String),
}

/// A fresh snapshot or the reason the operation failed.
pub type BackgroundLocationResult = Result<BackgroundLocationStatus, BackgroundLocationError>;

impl<M: 'static> Commands<M> {
    fn background_location(
        &mut self,
        operation: BackgroundLocationOperation,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.ask(
            EffectKind::BackgroundLocation(operation),
            |reply| match reply {
                Reply::BackgroundLocation(answer) => Some(message(answer)),
                _ => None,
            },
        );
    }

    /// List geofences and check the session and authorization without prompting.
    pub fn background_location_status(
        &mut self,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.background_location(BackgroundLocationOperation::Status, message);
    }

    /// Ask separately for Always access after foreground approval. May open Settings.
    /// This never starts tracking. Check the returned permission, even on success.
    pub fn request_background_location_permission(
        &mut self,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.background_location(BackgroundLocationOperation::RequestPermission, message);
    }

    /// Start visible continuous updates while the app is active, after user consent.
    /// Updates arrive via [`App::on_background_location`](crate::App::on_background_location).
    pub fn start_background_location(
        &mut self,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.background_location(BackgroundLocationOperation::Start, message);
    }

    /// Stop continuous updates without changing any geofences.
    pub fn stop_background_location(
        &mut self,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.background_location(BackgroundLocationOperation::Stop, message);
    }

    /// Monitor entry and exit after explicit consent and Always authorization.
    /// Stop an existing region before reusing its name.
    pub fn monitor_geofence(
        &mut self,
        region: Geofence,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.background_location(BackgroundLocationOperation::Monitor(region), message);
    }

    /// Remove the named region without affecting continuous updates.
    pub fn stop_geofence(
        &mut self,
        id: impl Into<String>,
        message: impl FnOnce(BackgroundLocationResult) -> M + 'static,
    ) {
        self.background_location(
            BackgroundLocationOperation::StopGeofence(id.into()),
            message,
        );
    }
}
