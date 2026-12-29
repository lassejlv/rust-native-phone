use super::{Align, Element, Handle, NativeView, Sheet, Slot, Value, View};
use crate::{Color, Shadow, styling::finite};

/// Children in front of each other, back to front.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Layers {}

/// Where to pin a bar above scrolling content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Bar {
    /// Above the first item.
    Top,
    /// Below the last item.
    Bottom,
}

/// Placement of one child of [`View::layers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Layer {
    /// Position across the available width.
    pub horizontal: Align,
    /// Position down the available height.
    pub vertical: Align,
    /// Whether to extend behind system bars and cutouts.
    pub ignore_safe_area: bool,
    /// A bar that reserves space at a scroll view's resting edge.
    pub bar: Option<Bar>,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            horizontal: Align::Fill,
            vertical: Align::Fill,
            ignore_safe_area: false,
            bar: None,
        }
    }
}

/// A non-modal sheet with a draggable handle and scrolling content.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct DragSheet {
    /// Available heights in points, shortest first.
    pub heights: Vec<u16>,
    /// Position in `heights` chosen by the app.
    pub selected: usize,
    /// Custom appearance and scroll behavior, if requested.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub style: Option<Box<DragSheetStyle>>,
}

/// Appearance and behavior of an in-page sheet. Dimensions are in points.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct DragSheetStyle {
    /// Fill under the handle and scroll view.
    pub background: Color,
    /// Radius of both top corners. Bottom corners stay square.
    pub top_radius: f32,
    /// Shadow outside the sheet, clipped at the edges of its layers.
    pub shadow: Option<Shadow>,
    /// Height before the scrolling content begins.
    pub header_height: f32,
    /// Width and height of the centered grip.
    pub grip: [f32; 2],
    /// Return the body to the beginning when the selected index changes.
    pub scroll_to_top_on_change: bool,
}

impl Default for DragSheetStyle {
    fn default() -> Self {
        Self {
            background: Color::Surface,
            top_radius: 20.0,
            shadow: None,
            header_height: 44.0,
            grip: [36.0, 5.0],
            scroll_to_top_on_change: false,
        }
    }
}

impl<M> Handle<'_, M, DragSheet> {
    fn style_sheet(self, change: impl FnOnce(&mut DragSheetStyle)) -> Self {
        self.set(|sheet| change(sheet.style.get_or_insert_default()))
    }

    /// Fill the entire sheet behind its contents.
    pub fn background(self, color: Color) -> Self {
        self.style_sheet(|s| s.background = color)
    }

    /// Round just the two top corners.
    pub fn top_radius(self, points: f32) -> Self {
        self.style_sheet(|s| s.top_radius = finite(points).max(0.0))
    }

    /// Cast a shadow outside the sheet without changing its height.
    pub fn shadow(self, shadow: Shadow) -> Self {
        self.style_sheet(|s| s.shadow = Some(shadow.normalized()))
    }

    /// Set the space above the body. The handle keeps at least a 44-point hit target.
    pub fn header_height(self, points: f32) -> Self {
        self.set(|sheet| {
            let max = f32::from(sheet.heights[0]);
            sheet.style.get_or_insert_default().header_height = finite(points).clamp(1.0, max);
        })
    }

    /// Size the grip in points. It is centered and capped to fit the header.
    pub fn grip(self, width: f32, height: f32) -> Self {
        self.style_sheet(|s| s.grip = [width, height].map(|n| finite(n).max(1.0)))
    }

    /// Reset the sheet's scroll position on selection changes. Off by default.
    pub fn scroll_to_top_on_change(self, enabled: bool) -> Self {
        self.style_sheet(|s| s.scroll_to_top_on_change = enabled)
    }
}

impl<M: 'static> View<M> {
    /// Place children back to front. By default they fill the safe area.
    /// Give the layers a height when placing them inside a scroll view.
    pub fn layers(&mut self, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Layers> {
        self.group(Element::Layers(Layers {}), body)
    }

    /// Put a sheet inside [`layers`](Self::layers) without blocking the background.
    /// Its body scrolls. Dragging the handle sends the new index to `change` on release.
    ///
    /// # Panics
    ///
    /// If `heights` aren't strictly increasing from at least 44 points, or `selected`
    /// is outside them.
    pub fn drag_sheet(
        &mut self,
        heights: impl Into<Vec<u16>>,
        selected: usize,
        change: impl FnOnce(usize) -> M + 'static,
        body: impl FnOnce(&mut Self),
    ) -> Handle<'_, M, DragSheet> {
        let heights = heights.into();
        assert!(
            selected < heights.len()
                && heights[0] >= 44
                && heights.windows(2).all(|pair| pair[0] < pair[1]),
            "expected increasing sheet heights of at least 44 points and a valid selection, got {heights:?} at {selected}"
        );
        self.group(
            Element::DragSheet(DragSheet {
                heights,
                selected,
                style: None,
            }),
            |v| {
                v.scroll(body);
            },
        )
        .map_index(change)
    }

    /// Cover the window until the app removes the cover. Provide a close button in `body`.
    pub fn full_screen_cover(&mut self, body: impl FnOnce(&mut Self)) {
        self.group::<Sheet>(
            Element::Sheet(Sheet {
                full_screen: true,
                ..Sheet::default()
            }),
            body,
        );
    }
}

impl<M, E> Handle<'_, M, E> {
    fn placement(self, change: impl FnOnce(&mut Layer)) -> Self {
        change(&mut self.view.drafts[self.index].common.layer);
        self
    }

    /// Position this child of [`View::layers`] horizontally and vertically.
    pub fn layer(self, horizontal: Align, vertical: Align) -> Self {
        self.placement(|layer| {
            layer.horizontal = horizontal;
            layer.vertical = vertical;
            layer.bar = None;
        })
    }

    /// Extend this child of [`View::layers`] under system bars and cutouts.
    pub fn ignore_safe_area(self) -> Self {
        self.placement(|layer| layer.ignore_safe_area = true)
    }

    /// Link a filling or bottom-aligned layer's bottom edge to its sibling sheet's
    /// visible top edge, including during dragging and settling.
    pub fn above_sheet(self) -> Self {
        self.view.drafts[self.index].common.above_sheet = true;
        self
    }

    /// Pin this child of [`View::layers`] across an edge. Scroll and list siblings
    /// scroll behind it, leaving the first and last items reachable.
    pub fn pin(self, bar: Bar) -> Self {
        self.placement(|layer| {
            layer.horizontal = Align::Fill;
            layer.vertical = match bar {
                Bar::Top => Align::Start,
                Bar::Bottom => Align::End,
            };
            layer.bar = Some(bar);
        })
    }
}

impl<M: 'static> Handle<'_, M, NativeView> {
    /// Turn events from the mounted native view into app messages.
    pub fn on_event(self, event: impl FnOnce(String) -> M + 'static) -> Self {
        self.set(|view| view.listens = true)
            .handle(Slot::NativeEvent, move |value| match value {
                Value::Text(text) => Some(event(text)),
                _ => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, sync::Arc};

    use super::*;
    use crate::{App, Backend, Config, Effect, Event, Node, NodeId, Runtime, Tree};

    #[derive(Default)]
    struct Observer {
        native: RefCell<Vec<(NodeId, usize)>>,
        layout: RefCell<Vec<Layer>>,
    }

    impl Backend for Observer {
        fn watch_location(&self, _: bool) {}

        fn language(&self) -> String {
            "en".into()
        }

        fn scroll_to(&self, _: NodeId, _: NodeId) {}

        fn create(&self, id: NodeId, node: &Node, tree: &Tree) {
            self.update(id, node, tree);
        }

        fn update(&self, id: NodeId, node: &Node, _: &Tree) {
            if let Element::Native(view) = &node.element {
                self.native
                    .borrow_mut()
                    .push((id, *view.factory::<usize>().unwrap()));
            }
        }

        fn set_children(&self, _: NodeId, node: &Node, tree: &Tree) {
            if matches!(node.element, Element::Layers(_)) {
                self.layout
                    .borrow_mut()
                    .push(tree.get(node.children[0]).unwrap().common.layer);
            }
        }

        fn remove(&self, _: NodeId) {}
        fn commit(&self, _: &Tree) {}
        fn focus(&self, _: NodeId) {}
        fn perform(&self, _: Effect) {}
        fn configure(&self, _: Config) {}
    }

    #[test]
    fn new_state_updates_the_same_native_view_and_its_current_handler() {
        let app = App::new(
            0_usize,
            |&value, v| {
                v.layers(|v| {
                    let view = v
                        .native(NativeView::from_factory(value))
                        .on_event(move |text| value + text.len());
                    if value > 0 {
                        view.layer(Align::End, Align::Start);
                    }
                    v.button("Change", 5).key("change");
                });
            },
            |value, next, _| *value = next,
        );
        let runtime = Runtime::new(Observer::default(), app.into_program(Arc::new(|| {})));
        runtime.start();
        let id = runtime.backend().native.borrow()[0].0;
        let button = runtime.renderer().tree().find_key("change").unwrap();
        runtime.send(Event::input(button, Slot::Press, Value::None));
        runtime.send(Event::input(
            id,
            Slot::NativeEvent,
            Value::Text("abc".into()),
        ));
        let observer = runtime.backend();
        assert_eq!(*observer.native.borrow(), [(id, 0), (id, 5), (id, 8)]);
        assert_eq!(observer.layout.borrow().len(), 2);
        assert_eq!(observer.layout.borrow()[1].horizontal, Align::End);
    }

    #[test]
    #[should_panic(expected = "increasing sheet heights")]
    fn rejects_ambiguous_detents() {
        View::<usize>::new().drag_sheet([120, 120], 0, |index| index, |_| {});
    }

    #[test]
    fn compact_sheet_styles_cannot_send_invalid_dimensions_to_native_layout() {
        let mut v = View::<usize>::new();
        v.drag_sheet([80, 160], 0, |i| i, |_| {})
            .header_height(100.0)
            .top_radius(f32::NAN)
            .grip(-1.0, f32::INFINITY)
            .shadow(Shadow {
                color: Color::Primary,
                opacity: 1.25,
                radius: -10.0,
                offset: [f32::NAN, -1.0],
            });
        let drafts = v.finish().0.0;
        let Element::DragSheet(sheet) = &drafts[1].element else {
            panic!();
        };
        let style = sheet.style.as_ref().unwrap();
        assert_eq!(style.header_height, 80.0);
        assert_eq!(style.grip, [1.0; 2]);
        assert_eq!(style.top_radius, 0.0);
        assert!(!style.scroll_to_top_on_change);
        let shadow = style.shadow.unwrap();
        assert_eq!(shadow.opacity, 1.0);
        assert_eq!(shadow.radius, 0.0);
        assert_eq!(shadow.offset, [0.0, -1.0]);
        assert!(matches!(drafts[2].element, Element::Scroll(_)));
    }

    #[cfg(all(feature = "serde", feature = "json"))]
    #[test]
    fn kotlin_receives_sheet_and_layer_properties() {
        use crate::Detent;
        use serde_json::{json, to_value};

        let mut v = View::<usize>::new();
        v.layers(|v| {
            v.row(|_| {}).pin(Bar::Bottom);
            v.drag_sheet([128, 320], 1, |index| index, |_| {});
        });
        v.sheet(0, |_| {}).detent(Detent::Height(208));
        v.full_screen_cover(|_| {});
        let drafts = v.finish().0.0;
        assert_eq!(
            to_value(&drafts[2].common).unwrap()["layer"]["bar"],
            "bottom"
        );
        assert_eq!(
            to_value(&drafts[3].element).unwrap(),
            json!({
                "kind": "drag_sheet", "heights": [128, 320], "selected": 1
            })
        );
        assert_eq!(
            to_value(&drafts[5].element).unwrap()["detent"]["height"],
            208
        );
        assert_eq!(to_value(&drafts[6].element).unwrap()["full_screen"], true);
    }
}
