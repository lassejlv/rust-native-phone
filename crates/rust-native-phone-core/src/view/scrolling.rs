use super::{Align, Element, Handle, List, Stack, View};

/// Equal-width cells filled in reading order.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Grid {
    /// Number of cells per row.
    pub columns: u8,
    /// Points between cells in both directions.
    pub spacing: f32,
}

impl<M: 'static> View<M> {
    /// Lay out children side by side and scroll horizontally when they don't fit.
    pub fn horizontal_scroll(&mut self, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Stack> {
        self.group(Element::HorizontalScroll(Stack::new(Align::Center)), body)
    }

    /// Arrange children into equal-width columns. Zero columns means one.
    pub fn grid(&mut self, columns: u8, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Grid> {
        self.group(
            Element::Grid(Grid {
                columns: columns.max(1),
                spacing: 8.0,
            }),
            body,
        )
    }
}

impl<M> Handle<'_, M, Grid> {
    /// Set the gap between rows and columns in points. The default is 8.
    pub fn spacing(self, points: f32) -> Self {
        self.set(|grid| grid.spacing = points.max(0.0))
    }
}

impl<M> Handle<'_, M, Stack> {
    /// Close the keyboard when dragging a vertical or horizontal scroll view.
    ///
    /// # Panics
    /// If used on a non-scrolling row or column.
    pub fn dismiss_keyboard_on_drag(self) -> Self {
        assert!(
            matches!(
                self.view.drafts[self.index].element,
                Element::Scroll(_) | Element::HorizontalScroll(_)
            ),
            "keyboard dismissal requires a scroll view"
        );
        self.set(|stack| stack.dismiss_keyboard_on_drag = true)
    }
}

impl<M> Handle<'_, M, List> {
    /// Close the keyboard when dragging this list.
    pub fn dismiss_keyboard_on_drag(self) -> Self {
        self.set(|list| list.dismiss_keyboard_on_drag = true)
    }
}
