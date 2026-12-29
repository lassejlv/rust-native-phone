use rust_native_phone_core::Element;

/// How a child behaves at the edges of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// Stays inside the safe area.
    Plain,
    /// Scrolls under bars and moves up for the keyboard.
    Scrolls,
    /// Does the same, with groups that need a darker page behind them.
    Groups,
    /// Places its own children relative to the safe area or the full page.
    Layers,
    /// Handles bars and the keyboard itself.
    Fills,
}

impl Edge {
    pub(crate) fn of(element: &Element) -> Self {
        match element {
            Element::List(_) => Self::Groups,
            Element::Scroll(_) => Self::Scrolls,
            Element::Layers(_) => Self::Layers,
            Element::Navigation(_) | Element::Tabs(_) | Element::Split => Self::Fills,
            _ => Self::Plain,
        }
    }

    pub(crate) fn safe_sides(self) -> bool {
        matches!(self, Self::Plain | Self::Scrolls)
    }
}
