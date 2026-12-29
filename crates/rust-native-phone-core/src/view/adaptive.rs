use super::{Element, Handle, Insets, NavigationBuilder, Stack, View};

/// A width and height in logical points (dp on Android).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size {
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl Size {
    /// Make a size in points, not physical pixels.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// The platform's size class for one axis of the app window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeClass {
    /// The platform hasn't specified a class.
    Unspecified,
    /// A compact UIKit trait or Android window dimension.
    Compact,
    /// UIKit's regular size class.
    #[cfg(not(target_os = "android"))]
    Regular,
    /// Android's medium width or height.
    #[cfg(not(target_os = "ios"))]
    Medium,
    /// Android's expanded width or height.
    #[cfg(not(target_os = "ios"))]
    Expanded,
    /// Android width of at least 1200 dp.
    #[cfg(not(target_os = "ios"))]
    Large,
    /// Android width of at least 1600 dp.
    #[cfg(not(target_os = "ios"))]
    ExtraLarge,
}

/// One measurement of the app window and the screen it's on, in logical points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowMetrics {
    /// Size of the display in its current orientation.
    pub screen: Size,
    /// Bounds of this app's window, including the safe area insets.
    pub window: Size,
    /// System bars and cutouts, relative to the window, not an individual screen.
    pub safe_area: Insets,
    /// Horizontal size class of the window.
    pub width_class: SizeClass,
    /// Vertical size class of the window.
    pub height_class: SizeClass,
}

impl WindowMetrics {
    /// Classify an Android window using the Material window size breakpoints, in dp.
    #[cfg(not(target_os = "ios"))]
    #[must_use]
    pub fn android(screen: Size, window: Size, safe_area: Insets) -> Self {
        Self {
            screen,
            window,
            safe_area,
            width_class: match window.width {
                ..600.0 => SizeClass::Compact,
                ..840.0 => SizeClass::Medium,
                ..1200.0 => SizeClass::Expanded,
                ..1600.0 => SizeClass::Large,
                _ => SizeClass::ExtraLarge,
            },
            height_class: match window.height {
                ..480.0 => SizeClass::Compact,
                ..900.0 => SizeClass::Medium,
                _ => SizeClass::Expanded,
            },
        }
    }

    /// Size inside the safe area, before app navigation bars or keyboard adjustments.
    #[must_use]
    pub fn available(self) -> Size {
        let insets = self.safe_area;
        Size::new(
            (self.window.width - insets.start - insets.end).max(0.0),
            (self.window.height - insets.top - insets.bottom).max(0.0),
        )
    }

    /// Whether [`View::split_view`] can show both panes beside each other.
    #[must_use]
    pub fn is_split(self) -> bool {
        self.available().width >= 600.0
            && !matches!(
                self.width_class,
                SizeClass::Compact | SizeClass::Unspecified
            )
            && !matches!(
                self.height_class,
                SizeClass::Compact | SizeClass::Unspecified
            )
    }
}

/// A navigation stack in a [`View::split_view`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SplitPane {
    /// The list or sidebar.
    #[default]
    Primary,
    /// The selection or detail screens.
    Detail,
}

impl<M: 'static> View<M> {
    /// Current window measurements, or `None` until the first native layout.
    /// Reading this makes the view follow changes without an app message.
    #[must_use]
    pub fn window(&self) -> Option<WindowMetrics> {
        self.window_read.set(true);
        self.window
    }

    /// Use a row at or above the given safe window width, otherwise a column.
    pub fn adaptive_stack(
        &mut self,
        min_width: f32,
        body: impl FnOnce(&mut Self),
    ) -> Handle<'_, M, Stack> {
        if self
            .window()
            .is_some_and(|m| m.available().width >= min_width)
        {
            self.row(body)
        } else {
            self.column(body)
        }
    }

    /// Show two navigation stacks beside each other when the window allows it.
    ///
    /// On a compact window, `pane` decides whether to push the detail screens on
    /// top of the primary stack. Keep the selection and `pane` in app state.
    /// `back` receives the pane the user went back from; when popping the first
    /// detail, switch to [`SplitPane::Primary`]. Each stack needs a root screen.
    pub fn split_view(
        &mut self,
        pane: SplitPane,
        back: impl Fn(SplitPane) -> M,
        primary: impl FnOnce(&mut NavigationBuilder<'_, M>),
        detail: impl FnOnce(&mut NavigationBuilder<'_, M>),
    ) {
        if self.window().is_some_and(WindowMetrics::is_split) {
            self.group::<()>(Element::Split, |v| {
                v.navigation(back(SplitPane::Primary), primary);
                v.navigation(back(SplitPane::Detail), detail);
            });
        } else {
            self.navigation(back(pane), |nav| {
                primary(nav);
                if pane == SplitPane::Detail {
                    detail(nav);
                }
            });
        }
    }
}
