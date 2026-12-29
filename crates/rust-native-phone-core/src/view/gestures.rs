use std::collections::HashSet;

use super::{Element, Handle, Section, Slot, Stack, Value};
use crate::{Event, NodeId, Tree};

/// A two-finger gesture. Each sample is relative to the original touches, not the last sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// The recognizer crossed its movement threshold.
    Began(f64),
    /// The fingers moved.
    Changed(f64),
    /// The fingers lifted. Commit this value.
    Ended(f64),
    /// The system interrupted the gesture. Discard the preview.
    Cancelled,
}

/// The physical direction the finger travelled, independent of the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeDirection {
    /// Towards the left edge.
    Left,
    /// Towards the right edge.
    Right,
    /// Towards the top edge.
    Up,
    /// Towards the bottom edge.
    Down,
}

/// An app-local reference, not a file or a system clipboard item.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DragItem {
    /// The type accepted by a matching drop target.
    pub kind: String,
    /// The stable identifier in the app's data.
    pub id: String,
}

impl DragItem {
    /// Give the reference a nonempty type and identifier.
    #[must_use]
    pub fn new(kind: impl Into<String>, id: impl ToString) -> Self {
        Self {
            kind: kind.into(),
            id: id.to_string(),
        }
    }
}

/// A user request to move a row to another row's position in the same section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reorder {
    /// Stable key of the dragged row.
    pub key: String,
    /// Stable key of the row under the finger.
    pub target: String,
    /// Source index at drop time.
    pub from: usize,
    /// Final index. Remove at `from`, then insert at `to` without adjusting it.
    pub to: usize,
}

/// The additional recognizers requested on a stack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Gestures {
    /// Delay a single tap until a second tap has been ruled out.
    pub double_tap: bool,
    /// Recognize scaling.
    pub pinch: bool,
    /// Recognize rotation.
    pub rotation: bool,
    /// Recognize directional swipes.
    pub swipe: bool,
    /// Item offered on hold.
    pub drag: Option<DragItem>,
    /// Accepted item type.
    pub drop_kind: Option<String>,
}

impl<M: 'static> Handle<'_, M, Stack> {
    fn gesture(self, configure: impl FnOnce(&mut Gestures)) -> Self {
        self.set(|stack| configure(stack.gestures.get_or_insert_default()))
    }

    /// Send one message instead of two single taps.
    pub fn on_double_tap(self, message: M) -> Self {
        self.gesture(|g| g.double_tap = true)
            .send(Slot::DoubleTap, message)
    }

    /// Receive the scale factor relative to the initial finger spacing (1.0).
    pub fn on_pinch(self, message: impl FnOnce(Gesture) -> M + 'static) -> Self {
        self.gesture(|g| g.pinch = true)
            .handle(Slot::Pinch, move |value| match value {
                Value::Gesture(sample) => Some(message(sample)),
                _ => None,
            })
    }

    /// Receive the angle in radians, positive clockwise. Can run alongside a pinch.
    pub fn on_rotation(self, message: impl FnOnce(Gesture) -> M + 'static) -> Self {
        self.gesture(|g| g.rotation = true)
            .handle(Slot::Rotation, move |value| match value {
                Value::Gesture(sample) => Some(message(sample)),
                _ => None,
            })
    }

    /// Receive a quick one-finger swipe. A scrolling parent can claim its own axis.
    pub fn on_swipe(self, message: impl FnOnce(SwipeDirection) -> M + 'static) -> Self {
        self.gesture(|g| g.swipe = true)
            .handle(Slot::DirectionalSwipe, move |value| match value {
                Value::Direction(direction) => Some(message(direction)),
                _ => None,
            })
    }

    /// Lift a local item on hold. A context menu or long press takes priority.
    pub fn draggable(self, item: DragItem) -> Self {
        self.gesture(|g| g.drag = (!item.kind.is_empty() && !item.id.is_empty()).then_some(item))
    }

    /// Receive a local item of this type only when it lands here.
    pub fn on_drop(
        self,
        kind: impl Into<String>,
        message: impl FnOnce(DragItem) -> M + 'static,
    ) -> Self {
        self.gesture(|g| g.drop_kind = Some(kind.into()))
            .handle(Slot::Drop, move |value| match value {
                Value::Drop(item) => Some(message(item)),
                _ => None,
            })
    }
}

impl<M: 'static> Handle<'_, M, Section> {
    /// Let the user drag rows within this section. Render the new order from `update`.
    /// Empty or duplicate keys disable reordering. A menu or long press owns that row's hold.
    pub fn on_reorder(self, message: impl FnOnce(Reorder) -> M + 'static) -> Self {
        let drafts = &mut self.view.drafts;
        let rows = std::mem::take(&mut drafts[self.index].children);
        let mut keys = HashSet::with_capacity(rows.len());
        if rows.iter().all(|&index| {
            let key = &drafts[index as usize].key;
            !key.is_empty() && keys.insert(key)
        }) {
            for &index in &rows {
                if let Element::ListRow(props) = &mut drafts[index as usize].element {
                    props.reorderable = true;
                }
            }
        }
        drafts[self.index].children = rows;
        self.handle(Slot::Reorder, move |value| match value {
            Value::Reorder(change) => Some(message(change)),
            _ => None,
        })
    }
}

impl Element {
    /// Extra gestures on a stack, if any.
    #[must_use]
    pub fn gestures(&self) -> Option<&Gestures> {
        match self {
            Self::Column(stack)
            | Self::Row(stack)
            | Self::Scroll(stack)
            | Self::HorizontalScroll(stack) => stack.gestures.as_deref(),
            _ => None,
        }
    }

    /// The current item, unless another interaction owns the hold.
    #[must_use]
    pub fn drag_item(&self) -> Option<&DragItem> {
        match self {
            Self::Column(stack)
            | Self::Row(stack)
            | Self::Scroll(stack)
            | Self::HorizontalScroll(stack)
                if !stack.holdable && stack.menu.is_empty() =>
            {
                self.gestures()?.drag.as_ref()
            }
            _ => None,
        }
    }
}

impl Tree {
    /// Resolve a local drop against the latest data. `None` as the item means a list row.
    #[must_use]
    pub fn drop_event(
        &self,
        source: NodeId,
        target: NodeId,
        item: Option<&DragItem>,
    ) -> Option<Event> {
        if source == target {
            return None;
        }
        let origin = self.get(source)?;
        let destination = self.get(target)?;
        if let Some(item) = item {
            return (origin.element.drag_item() == Some(item)
                && destination.element.gestures()?.drop_kind.as_ref() == Some(&item.kind))
            .then(|| Event::input(target, Slot::Drop, Value::Drop(item.clone())));
        }
        let (Element::ListRow(a), Element::ListRow(b)) = (&origin.element, &destination.element)
        else {
            return None;
        };
        if origin.parent != destination.parent
            || !a.reorderable
            || !b.reorderable
            || a.holdable
            || !a.menu.is_empty()
        {
            return None;
        }
        let rows = &self.get(origin.parent)?.children;
        let change = Reorder {
            key: origin.key.clone(),
            target: destination.key.clone(),
            from: rows.iter().position(|id| *id == source)?,
            to: rows.iter().position(|id| *id == target)?,
        };
        Some(Event::input(
            origin.parent,
            Slot::Reorder,
            Value::Reorder(change),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::View;

    #[test]
    fn stale_lift_cannot_deliver_a_replacement_item_from_the_same_view() {
        let build = |name| {
            let mut v = View::new();
            v.row(|_| {})
                .key("source")
                .draggable(DragItem::new("ink", name));
            v.row(|_| {}).key("target").on_drop("ink", |_| ());
            let (crate::view::Drafts(drafts), _) = v.finish();
            drafts
        };
        let mut last = 0;
        let (before, _) = Tree::default().next(build("lake"), &mut last);
        let source = before.find_key("source").unwrap();
        let target = before.find_key("target").unwrap();
        let lifted = before.get(source).unwrap().element.drag_item();
        let (after, _) = before.next(build("moss"), &mut last);
        assert!(before.drop_event(source, target, lifted).is_some());
        assert!(after.drop_event(source, target, lifted).is_none());
        assert!(
            after
                .drop_event(source, target, Some(&DragItem::new("ink", "moss")))
                .is_some()
        );
    }
}
