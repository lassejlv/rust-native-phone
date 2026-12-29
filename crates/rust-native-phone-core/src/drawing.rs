use crate::{Color, Element, Handle, View, styling::finite};

/// A path command. Positions are fractions of the drawing's width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Segment {
    /// Start a new contour.
    Move(f32, f32),
    /// Continue with a straight line.
    Line(f32, f32),
    /// Quadratic Bézier: control point followed by the end point.
    Quad(f32, f32, f32, f32),
    /// Return to the start of the contour.
    Close,
    /// A circle with its center in fractions and radius in points.
    Circle(f32, f32, f32),
    /// A rectangle given by opposite corners.
    Rect(f32, f32, f32, f32),
}

/// A scalable path with its origin in the top left corner.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Path(Vec<Segment>);

impl Path {
    /// Begin a path at `(x, y)`.
    #[must_use]
    pub fn new(x: f32, y: f32) -> Self {
        Self(vec![Segment::Move(finite(x), finite(y))])
    }

    /// Begin another contour.
    #[must_use]
    pub fn move_to(mut self, x: f32, y: f32) -> Self {
        self.0.push(Segment::Move(finite(x), finite(y)));
        self
    }

    /// Add a straight segment.
    #[must_use]
    pub fn line_to(mut self, x: f32, y: f32) -> Self {
        self.0.push(Segment::Line(finite(x), finite(y)));
        self
    }

    /// Curve toward a control point, ending at `(x, y)`.
    #[must_use]
    pub fn quad_to(mut self, cx: f32, cy: f32, x: f32, y: f32) -> Self {
        self.0
            .push(Segment::Quad(finite(cx), finite(cy), finite(x), finite(y)));
        self
    }

    /// Return to the start.
    #[must_use]
    pub fn close(mut self) -> Self {
        self.0.push(Segment::Close);
        self
    }

    /// Commands in drawing order.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }
}

/// A path and its paint. Without a fill or stroke, nothing is drawn.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Shape {
    /// The outline.
    pub path: Path,
    /// Interior color.
    pub fill: Option<Color>,
    /// Outline color and width in points.
    pub stroke: Option<(Color, f32)>,
    /// Length of a dash and gap in points, or a continuous stroke.
    pub dash: Option<[f32; 2]>,
}

impl Shape {
    /// Paint the interior.
    pub fn fill(&mut self, color: Color) -> &mut Self {
        self.fill = Some(color);
        self
    }

    /// Trace the path with a centered stroke in points.
    pub fn stroke(&mut self, color: Color, width: f32) -> &mut Self {
        self.stroke = (width.is_finite() && width > 0.0).then_some((color, width));
        self
    }

    /// Alternate between ink and blank space. Nonpositive lengths restore a solid stroke.
    pub fn dash(&mut self, ink: f32, gap: f32) -> &mut Self {
        self.dash =
            (ink.is_finite() && gap.is_finite() && ink > 0.0 && gap > 0.0).then_some([ink, gap]);
        self
    }
}

/// A native drawing, painted from the first shape to the last.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Drawing {
    /// Shapes in paint order.
    pub shapes: Vec<Shape>,
}

impl Drawing {
    /// Add a path, then set its fill or stroke.
    pub fn path(&mut self, path: Path) -> &mut Shape {
        self.shapes.push(Shape {
            path,
            fill: None,
            stroke: None,
            dash: None,
        });
        self.shapes.last_mut().expect("just appended a path")
    }

    /// Add a circle with a radius in points, even in a wide drawing.
    pub fn circle(&mut self, x: f32, y: f32, radius: f32) -> &mut Shape {
        self.path(Path(vec![Segment::Circle(
            finite(x),
            finite(y),
            finite(radius).max(0.0),
        )]))
    }

    /// Add a rectangle between two corners in the drawing's coordinate space.
    pub fn rect(&mut self, left: f32, top: f32, right: f32, bottom: f32) -> &mut Shape {
        self.path(Path(vec![Segment::Rect(
            finite(left),
            finite(top),
            finite(right),
            finite(bottom),
        )]))
    }
}

impl<M: 'static> View<M> {
    /// Draw in a view of a given height in points. Positions scale with the view:
    /// `(0, 0)` is the top left, `(1, 1)` the bottom right.
    pub fn drawing(
        &mut self,
        height: f32,
        body: impl FnOnce(&mut Drawing),
    ) -> Handle<'_, M, Drawing> {
        let mut drawing = Drawing::default();
        body(&mut drawing);
        self.add(Element::Drawing(drawing))
            .height(finite(height).max(0.0))
    }
}
