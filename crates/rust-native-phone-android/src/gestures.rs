use rust_native_phone_core::{DragItem, Event, Gesture, NodeId, Slot, SwipeDirection, Tree, Value};

pub(crate) fn input(
    tree: &Tree,
    id: NodeId,
    code: i32,
    phase: i32,
    number: f64,
    text: Option<&str>,
) -> Option<Event> {
    let element = &tree.get(id)?.element;
    if matches!(code, 94 | 95) {
        let source = number as NodeId;
        let item: Option<DragItem> = if code == 94 {
            Some(serde_json::from_str(text?).ok()?)
        } else {
            None
        };
        return tree.drop_event(source, id, item.as_ref());
    }
    let g = element.gestures()?;
    let (slot, value) = match code {
        90 if g.double_tap => (Slot::DoubleTap, Value::None),
        91 | 92 if (code == 91 && g.pinch) || (code == 92 && g.rotation) => {
            if !number.is_finite() || (code == 91 && number <= 0.0 && phase != 93) {
                return None;
            }
            let sample = match phase {
                90 => Gesture::Began(number),
                91 => Gesture::Changed(number),
                92 => Gesture::Ended(number),
                93 => Gesture::Cancelled,
                _ => return None,
            };
            (
                if code == 91 {
                    Slot::Pinch
                } else {
                    Slot::Rotation
                },
                Value::Gesture(sample),
            )
        }
        93 if g.swipe => {
            let direction = match number {
                0.0 => SwipeDirection::Left,
                1.0 => SwipeDirection::Right,
                2.0 => SwipeDirection::Up,
                3.0 => SwipeDirection::Down,
                _ => return None,
            };
            (Slot::DirectionalSwipe, Value::Direction(direction))
        }
        _ => return None,
    };
    Some(Event::input(id, slot, value))
}
