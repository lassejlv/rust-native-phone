use crate::{Color, Element, Handle, Image, Label, Slot, Stack, TextStyle, Value, View, Weight};

pub(crate) fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// The app's appearance until the next change or process restart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Appearance {
    /// Follow the phone's setting, including scheduled changes.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// A linear blend between two colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Gradient {
    /// Left to right.
    Horizontal(Color, Color),
    /// Top to bottom.
    Vertical(Color, Color),
    /// Top left to bottom right.
    Diagonal(Color, Color),
}

/// Direction of a linear gradient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum GradientDirection {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    Vertical,
    /// Top left to bottom right.
    Diagonal,
}

/// One color in a linear gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct GradientStop {
    /// Fraction along the gradient.
    pub position: f32,
    /// Color resolved in the current appearance.
    pub color: Color,
    /// Multiplier for the color's alpha.
    pub alpha: f32,
}

impl GradientStop {
    /// Place a color at a fraction of the gradient with the given opacity.
    #[must_use]
    pub const fn new(position: f32, color: Color, alpha: f32) -> Self {
        Self {
            position,
            color,
            alpha,
        }
    }
}

/// A light- and dark-aware material between a stack's backdrop and its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum BlurStyle {
    /// Let more of the backdrop show through.
    Thin,
    /// Balance contrast and transparency.
    Regular,
    /// Favor readability over transparency.
    Thick,
}

/// A soft shadow cast by a stack's outline.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Shadow {
    /// Shadow color.
    pub color: Color,
    /// Strength from zero to one.
    pub opacity: f32,
    /// Blur radius in points.
    pub radius: f32,
    /// Offset to the right and down in points.
    pub offset: [f32; 2],
}

impl Shadow {
    pub(crate) fn normalized(mut self) -> Self {
        self.opacity = finite(self.opacity).clamp(0.0, 1.0);
        self.radius = finite(self.radius).max(0.0);
        self.offset = self.offset.map(finite);
        self
    }
}

/// Optional treatments for a stack's background.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Decoration {
    /// Clockwise from the top left.
    pub corners: Option<[f32; 4]>,
    /// Clip the stack's contents to its outline.
    pub clip: bool,
    /// Color and width in points.
    pub border: Option<(Color, f32)>,
    /// A blend in place of the background color.
    pub gradient: Option<Gradient>,
    /// Explicit gradient stops ordered by position.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub linear_gradient: Option<(GradientDirection, Vec<GradientStop>)>,
    /// A shadow outside the outline.
    pub shadow: Option<Shadow>,
    /// Blur the backdrop without blurring children.
    pub backdrop_blur: Option<BlurStyle>,
}

impl<M> Handle<'_, M, Stack> {
    fn decorate(self, change: impl FnOnce(&mut Decoration)) -> Self {
        self.set(|stack| change(stack.decoration.get_or_insert_default()))
    }

    /// Set the background radii in points, clockwise from the top left.
    pub fn corners(self, radii: [f32; 4]) -> Self {
        self.decorate(|d| d.corners = Some(radii.map(|r| finite(r).max(0.0))))
    }

    /// Clip children to this stack's bounds, including its `radius` or `corners`.
    pub fn clip(self) -> Self {
        self.decorate(|d| d.clip = true)
    }

    /// Draw a border inside the stack. It takes no layout space.
    pub fn border(self, color: Color, width: f32) -> Self {
        self.decorate(|d| d.border = Some((color, finite(width).max(0.0))))
    }

    /// Fill the background with a linear gradient instead of a solid color.
    pub fn gradient(self, gradient: Gradient) -> Self {
        self.decorate(|d| {
            d.linear_gradient = None;
            d.gradient = Some(gradient);
        })
    }

    /// Blend stops in position order. Positions and alpha are clamped to 0..=1.
    /// One stop gives a solid fill; no stops restores the background.
    pub fn linear_gradient(
        self,
        direction: GradientDirection,
        stops: impl IntoIterator<Item = GradientStop>,
    ) -> Self {
        let mut stops: Vec<_> = stops
            .into_iter()
            .map(|mut stop| {
                stop.position = finite(stop.position).clamp(0.0, 1.0);
                stop.alpha = finite(stop.alpha).clamp(0.0, 1.0);
                stop
            })
            .collect();
        stops.sort_by(|a, b| a.position.total_cmp(&b.position));
        if let Some(first) = stops.first().copied()
            && first.position > 0.0
        {
            stops.insert(
                0,
                GradientStop {
                    position: 0.0,
                    ..first
                },
            );
        }
        if let Some(last) = stops.last().copied()
            && last.position < 1.0
        {
            stops.push(GradientStop {
                position: 1.0,
                ..last
            });
        }
        self.decorate(|d| {
            d.gradient = None;
            d.linear_gradient = (!stops.is_empty()).then_some((direction, stops));
        })
    }

    /// Blur what's behind the children, including this stack's background.
    /// On Android before 12, show an opaque system surface instead.
    pub fn backdrop_blur(self, style: BlurStyle) -> Self {
        self.decorate(|d| d.backdrop_blur = Some(style))
    }

    /// Cast a shadow without changing layout. Leave room around the stack for it.
    pub fn shadow(self, shadow: Shadow) -> Self {
        self.decorate(|d| d.shadow = Some(shadow.normalized()))
    }
}

impl<M> Handle<'_, M, Label> {
    /// Use the face in a TTF or OTF asset without changing the size.
    pub fn font(self, asset: impl Into<String>) -> Self {
        self.set(|label| label.font = Some(asset.into()))
    }

    /// Set a fixed point size. Nonpositive or nonfinite values restore the style's size.
    pub fn font_size(self, points: f32) -> Self {
        self.set(|label| label.font_size = (finite(points) > 0.0).then_some(points))
    }

    /// Set the height of each line in points, not the height of the whole label.
    /// Nonpositive or nonfinite values restore the font's line height.
    pub fn line_height(self, points: f32) -> Self {
        self.set(|label| label.line_height = (finite(points) > 0.0).then_some(points))
    }

    /// Scale explicit font sizes and line heights with the user's text size setting.
    /// iOS uses this style's Dynamic Type curve. Android uses scalable pixels.
    pub fn scale_with(self, style: TextStyle) -> Self {
        self.set(|label| label.scale_with = Some(style))
    }

    /// Add space between letters in points. Negative values tighten the text.
    pub fn letter_spacing(self, points: f32) -> Self {
        self.set(|label| label.letter_spacing = points.is_finite().then_some(points))
    }
}

impl<M> Handle<'_, M, Image> {
    /// Use the picture as an alpha mask, for example for a custom icon.
    pub fn tint(self, color: Color) -> Self {
        self.set(|image| image.tint = Some(color))
    }

    /// Soften the picture with a blur of up to 64 points.
    pub fn blur(self, radius: f32) -> Self {
        self.set(|image| image.blur = finite(radius).clamp(0.0, 64.0))
    }
}

/// One run of a rich label.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Span {
    /// The words, including any separators.
    pub text: String,
    /// Which link this is, counting only links.
    pub link: Option<usize>,
    /// Type scale.
    pub style: TextStyle,
    /// Thickness, or the style's default.
    pub weight: Option<Weight>,
    /// Foreground color.
    pub color: Color,
}

impl Span {
    /// Set the text style for just this run.
    pub fn style(&mut self, style: TextStyle) -> &mut Self {
        self.style = style;
        self
    }

    /// Set the weight for just this run.
    pub fn weight(&mut self, weight: Weight) -> &mut Self {
        self.weight = Some(weight);
        self
    }

    /// Set the color for just this run.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = color;
        self
    }
}

/// A single native text view with individually styled runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RichLabel {
    /// All the words as one string.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub text: String,
    /// Styling and links in reading order.
    pub spans: Vec<Span>,
}

/// Builds the contents of [`View::rich_label`].
#[derive(Debug)]
pub struct RichText<M> {
    label: RichLabel,
    links: Vec<M>,
}

impl<M> RichText<M> {
    /// Append a run without adding spaces.
    pub fn span(&mut self, text: impl Into<String>) -> &mut Span {
        self.label.spans.push(Span {
            text: text.into(),
            link: None,
            style: TextStyle::Body,
            weight: None,
            color: Color::Primary,
        });
        self.label.spans.last_mut().expect("just appended a span")
    }

    /// Append an underlined run that sends a message when tapped.
    pub fn link(&mut self, text: impl Into<String>, message: M) -> &mut Span {
        let index = self.links.len();
        self.links.push(message);
        let span = self.span(text);
        span.link = Some(index);
        span.color(Color::Accent)
    }
}

impl<M: 'static> View<M> {
    /// Lay out styled text and message links together as a single label.
    pub fn rich_label(&mut self, body: impl FnOnce(&mut RichText<M>)) -> Handle<'_, M, RichLabel> {
        let mut text = RichText {
            label: RichLabel::default(),
            links: Vec::new(),
        };
        body(&mut text);
        text.label.text = text
            .label
            .spans
            .iter()
            .map(|span| span.text.as_str())
            .collect();
        self.add(Element::RichLabel(text.label))
            .handle(Slot::TextLink, move |value| match value {
                Value::Index(index) => text.links.into_iter().nth(index),
                _ => None,
            })
    }
}
