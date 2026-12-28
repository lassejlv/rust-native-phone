/// A color that follows light and dark mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Color {
    /// Main text.
    Primary,
    /// Supporting text.
    Secondary,
    /// Hints and disabled text.
    Tertiary,
    /// The app's accent, set in `Cargo.toml`.
    Accent,
    /// Text and icons on top of the accent.
    OnAccent,
    /// Errors and actions that discard data.
    Destructive,
    /// The page behind everything.
    Background,
    /// Cards and grouped rows.
    Surface,
    /// Nothing at all.
    Clear,
    /// Your own colors as `0xRRGGBB`.
    Custom {
        /// Used in light mode.
        light: u32,
        /// Used in dark mode.
        dark: u32,
    },
}

impl Color {
    /// Use one `0xRRGGBB` color in both modes.
    #[must_use]
    pub const fn rgb(hex: u32) -> Self {
        Self::Custom {
            light: hex,
            dark: hex,
        }
    }

    /// Use one `0xRRGGBB` color in light mode and another in dark mode.
    #[must_use]
    pub const fn adaptive(light: u32, dark: u32) -> Self {
        Self::Custom { light, dark }
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Primary => serializer.serialize_str("primary"),
            Self::Secondary => serializer.serialize_str("secondary"),
            Self::Tertiary => serializer.serialize_str("tertiary"),
            Self::Accent => serializer.serialize_str("accent"),
            Self::OnAccent => serializer.serialize_str("on_accent"),
            Self::Destructive => serializer.serialize_str("destructive"),
            Self::Background => serializer.serialize_str("background"),
            Self::Surface => serializer.serialize_str("surface"),
            Self::Clear => serializer.serialize_str("clear"),
            Self::Custom { light, dark } => {
                serializer.collect_str(&format_args!("#{light:06x}/#{dark:06x}"))
            }
        }
    }
}

/// Where children sit across a column or row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Align {
    /// Stretch to the full width of a column or height of a row.
    Fill,
    /// The leading edge of a column or the top of a row.
    Start,
    /// The middle.
    Center,
    /// The trailing edge of a column or the bottom of a row.
    End,
}

/// How lines of text line up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TextAlign {
    /// The side reading starts from.
    #[default]
    Start,
    /// The middle.
    Center,
    /// The side reading ends on.
    End,
}

/// A text size from the platform's own type scale. It follows the user's text size setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TextStyle {
    /// One big number or word per screen.
    Display,
    /// Titles inside the page.
    Title,
    /// The heading of a card or group.
    Headline,
    /// Everything else.
    #[default]
    Body,
    /// Supporting lines.
    Callout,
    /// The smallest readable text.
    Caption,
}

/// The thickness of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Weight {
    /// 400.
    Regular,
    /// 500.
    Medium,
    /// 600.
    Semibold,
    /// 700.
    Bold,
}
