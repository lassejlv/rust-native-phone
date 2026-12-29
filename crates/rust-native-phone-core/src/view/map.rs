use super::{Color, Element, Handle, Insets, Stack, View};

/// Latitude and longitude in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Coordinate {
    /// Degrees north of the equator.
    pub latitude: f64,
    /// Degrees east of Greenwich.
    pub longitude: f64,
}

impl Coordinate {
    /// Make a point from a latitude and longitude.
    #[must_use]
    pub const fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
        }
    }

    /// Whether the point is in the range accepted by both native maps.
    #[must_use]
    pub fn is_valid(self) -> bool {
        (-90.0..=90.0).contains(&self.latitude) && (-180.0..=180.0).contains(&self.longitude)
    }
}

/// MapKit styles on iOS, or an app-supplied MapLibre style on Android.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum MapStyle {
    /// Standard Apple street map.
    #[cfg(not(target_os = "android"))]
    Standard,
    /// Apple Maps with quieter roads and labels.
    #[cfg(not(target_os = "android"))]
    Muted,
    /// Apple satellite imagery.
    #[cfg(not(target_os = "android"))]
    Satellite,
    /// Apple satellite imagery with roads and labels.
    #[cfg(not(target_os = "android"))]
    Hybrid,
    /// A MapLibre style document at `https://…` or `asset://…`.
    #[cfg(not(target_os = "ios"))]
    Url(String),
}

/// Which part of a marker row sits on its coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum MarkerAnchor {
    /// Center of the row.
    #[default]
    Center,
    /// Middle of the bottom edge, for a pin with a tip.
    Bottom,
}

/// Enabled map gestures. All four are on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MapGestures {
    /// Drag to move the map.
    pub pan: bool,
    /// Pinch or tap to zoom.
    pub zoom: bool,
    /// Turn with two fingers.
    pub rotate: bool,
    /// Tilt with two fingers.
    pub pitch: bool,
}

impl From<bool> for MapGestures {
    fn from(enabled: bool) -> Self {
        Self {
            pan: enabled,
            zoom: enabled,
            rotate: enabled,
            pitch: enabled,
        }
    }
}

impl Default for MapGestures {
    fn default() -> Self {
        true.into()
    }
}

/// A path drawn in points above the base map.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MapLine {
    /// Vertices in drawing order.
    pub points: Vec<Coordinate>,
    /// Stroke color.
    pub color: Color,
    /// Thickness in points.
    pub width: f32,
    /// Alternating painted and empty lengths in points; empty means solid.
    pub dashes: Vec<f32>,
}

impl MapLine {
    /// Draw a solid line through at least two coordinates.
    #[must_use]
    pub fn new(points: impl Into<Vec<Coordinate>>, color: Color, width: f32) -> Self {
        Self {
            points: points.into(),
            color,
            width,
            dashes: Vec::new(),
        }
    }

    /// Alternate painted and empty lengths, for example `[6.0, 4.0]`.
    #[must_use]
    pub fn dashes(mut self, lengths: impl Into<Vec<f32>>) -> Self {
        self.dashes = lengths.into();
        self
    }
}

/// An animated camera target. Unchanged targets leave the user's pan and zoom alone.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "mode", rename_all = "snake_case"))]
pub enum MapCamera {
    /// Keep these points inside the padded rectangle.
    Fit {
        /// Places to show.
        points: Vec<Coordinate>,
        /// Space to leave for labels or other controls.
        insets: Insets,
        /// Change to repeat an otherwise identical fit after a pan.
        revision: u32,
    },
    /// Center on each new position passed to [`MapBuilder::user_position`].
    Follow,
    /// Follow the native user dot. A pan can interrupt tracking.
    ///
    /// MapKit requires foreground permission first and supplies its own position.
    /// MapLibre uses only the positions passed to [`MapBuilder::user_position`].
    Track {
        /// Turn the map with the device compass where available.
        heading: bool,
        /// Change to resume after the user pans away.
        revision: u32,
    },
}

/// A map as currently described by the view.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Map {
    /// Native base layer.
    pub style: MapStyle,
    /// Coordinates in child order.
    pub markers: Vec<Coordinate>,
    /// Attachment points in the same order as `markers`.
    pub marker_anchors: Vec<MarkerAnchor>,
    /// Paths in drawing order.
    pub lines: Vec<MapLine>,
    /// The latest position provided by the app.
    pub user_position: Option<Coordinate>,
    /// Where the camera should move when the target changes.
    pub camera: Option<MapCamera>,
    /// Whether any gesture is enabled.
    pub gestures: bool,
    /// Individual gesture settings.
    pub gesture_options: MapGestures,
    /// Whether the map can display its compass.
    pub shows_compass: bool,
    /// Whether MapKit can display its scale.
    #[cfg(not(target_os = "android"))]
    pub shows_scale: bool,
    /// MapKit POI visibility. `None` preserves the style's default.
    #[cfg(not(target_os = "android"))]
    pub shows_points_of_interest: Option<bool>,
    /// Show MapKit's own dot even when not tracking.
    #[cfg(not(target_os = "android"))]
    pub shows_user_location: bool,
}

/// Adds marker views and lines to a map.
#[derive(Debug)]
pub struct MapBuilder<'a, M> {
    view: &'a mut View<M>,
}

impl<M: 'static> View<M> {
    /// Show an updatable native map. Set its height in points.
    pub fn map(
        &mut self,
        style: MapStyle,
        body: impl FnOnce(&mut MapBuilder<'_, M>),
    ) -> Handle<'_, M, Map> {
        let map = Map {
            style,
            markers: vec![],
            marker_anchors: vec![],
            lines: vec![],
            user_position: None,
            camera: None,
            gestures: true,
            gesture_options: MapGestures::default(),
            shows_compass: true,
            #[cfg(not(target_os = "android"))]
            shows_scale: false,
            #[cfg(not(target_os = "android"))]
            shows_points_of_interest: None,
            #[cfg(not(target_os = "android"))]
            shows_user_location: false,
        };
        self.group(Element::Map(Box::new(map)), |view| {
            body(&mut MapBuilder { view })
        })
    }
}

impl<M: 'static> MapBuilder<'_, M> {
    fn map(&mut self) -> &mut Map {
        let Element::Map(map) = &mut self.view.drafts[self.view.parent].element else {
            unreachable!("only View::map creates a map builder");
        };
        map
    }

    /// Add a row of normal views centered on a coordinate. Use `.on_tap` on the row.
    ///
    /// # Panics
    /// If the coordinate is outside the valid latitude or longitude range.
    pub fn marker(
        &mut self,
        key: impl ToString,
        at: Coordinate,
        body: impl FnOnce(&mut View<M>),
    ) -> Handle<'_, M, Stack> {
        self.anchored_marker(key, at, MarkerAnchor::Center, body)
    }

    /// Add a tappable row attached to a coordinate by its center or bottom edge.
    ///
    /// # Panics
    /// If the coordinate is outside the valid latitude or longitude range.
    pub fn anchored_marker(
        &mut self,
        key: impl ToString,
        at: Coordinate,
        anchor: MarkerAnchor,
        body: impl FnOnce(&mut View<M>),
    ) -> Handle<'_, M, Stack> {
        assert!(at.is_valid(), "invalid marker coordinate");
        let map = self.map();
        map.markers.push(at);
        map.marker_anchors.push(anchor);
        self.view.row(body).key(key)
    }

    /// Draw a path. Invalid or incomplete paths are ignored; invalid dashes become solid.
    pub fn line(&mut self, mut line: MapLine) {
        if line.points.len() < 2
            || !line.points.iter().all(|p| p.is_valid())
            || !line.width.is_finite()
            || line.width <= 0.0
        {
            return;
        }
        if !line.dashes.len().is_multiple_of(2)
            || line.dashes.iter().any(|n| !n.is_finite() || *n <= 0.0)
        {
            line.dashes.clear();
        }
        self.map().lines.push(line);
    }

    /// Show the user's last position without starting a second location service.
    pub fn user_position(&mut self, at: Coordinate) {
        if at.is_valid() {
            self.map().user_position = Some(at);
        }
    }
}

impl<M> Handle<'_, M, Map> {
    /// Move to this target on the first layout and each time it changes.
    pub fn camera(self, mut camera: MapCamera) -> Self {
        if let MapCamera::Fit { points, insets, .. } = &mut camera {
            points.retain(|point| point.is_valid());
            for value in [
                &mut insets.top,
                &mut insets.start,
                &mut insets.bottom,
                &mut insets.end,
            ] {
                if !value.is_finite() || *value < 0.0 {
                    *value = 0.0;
                }
            }
        }
        self.set(|map| map.camera = Some(camera))
    }

    /// Pass a bool for all gestures or [`MapGestures`] for individual controls.
    /// Marker taps still work when all gestures are disabled.
    pub fn gestures(self, gestures: impl Into<MapGestures>) -> Self {
        let options = gestures.into();
        self.set(|map| {
            map.gestures = options.pan || options.zoom || options.rotate || options.pitch;
            map.gesture_options = options;
        })
    }

    /// Allow the native compass to appear when rotated. On by default.
    pub fn shows_compass(self, show: bool) -> Self {
        self.set(|map| map.shows_compass = show)
    }

    /// Allow MapKit to show a distance scale while zooming.
    #[cfg(not(target_os = "android"))]
    pub fn shows_scale(self, show: bool) -> Self {
        self.set(|map| map.shows_scale = show)
    }

    /// Include or exclude all MapKit points of interest on labeled maps.
    #[cfg(not(target_os = "android"))]
    pub fn shows_points_of_interest(self, show: bool) -> Self {
        self.set(|map| map.shows_points_of_interest = Some(show))
    }

    /// Show MapKit's foreground user dot instead of an app-supplied pin.
    /// Requires prior permission. [`MapCamera::Track`] implies this setting.
    #[cfg(not(target_os = "android"))]
    pub fn shows_user_location(self, show: bool) -> Self {
        self.set(|map| map.shows_user_location = show)
    }
}
