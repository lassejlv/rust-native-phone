use objc2::{MainThreadMarker, rc::Retained};
use objc2_ui_kit::UIView;
use rust_native_phone_core::{NativeView, NodeId, Slot, Value};

/// A main-thread channel to this view's current `on_event` handler.
#[derive(Clone, Copy, Debug)]
pub struct NativeEvents {
    id: NodeId,
    _main: MainThreadMarker,
}

impl NativeEvents {
    /// Send a native control event. Events after removal are ignored.
    pub fn send(self, value: impl Into<String>) {
        crate::application::send(self.id, Slot::NativeEvent, Value::Text(value.into()));
    }
}

pub(crate) struct NativeFactory {
    make: Box<dyn Fn(MainThreadMarker, NativeEvents) -> Retained<UIView>>,
    pub(crate) update: Box<dyn Fn(&UIView)>,
}

impl NativeFactory {
    pub(crate) fn make(&self, id: NodeId, mtm: MainThreadMarker) -> Retained<UIView> {
        (self.make)(mtm, NativeEvents { id, _main: mtm })
    }
}

/// Make a UIKit view once, when it first shows.
pub fn native_view(make: impl Fn(MainThreadMarker) -> Retained<UIView> + 'static) -> NativeView {
    native_view_with_update(move |mtm, _| make(mtm), |_| {})
}

/// Make a view once, then apply state on mount and on each new description.
/// Capture `events` in a target or action to send strings to `v.native(...).on_event(...)`.
pub fn native_view_with_update(
    make: impl Fn(MainThreadMarker, NativeEvents) -> Retained<UIView> + 'static,
    update: impl Fn(&UIView) + 'static,
) -> NativeView {
    NativeView::from_factory(NativeFactory {
        make: Box::new(make),
        update: Box::new(update),
    })
}
