use std::cell::RefCell;

use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_foundation::{NSArray, NSItemProvider, NSObject};
use objc2_ui_kit::{
    UIControl, UIDragDropSession, UIDragInteraction, UIDragInteractionDelegate, UIDragItem,
    UIDragSession, UIDropInteraction, UIDropInteractionDelegate, UIDropOperation, UIDropProposal,
    UIDropSession, UIGestureRecognizer, UIGestureRecognizerDelegate,
    UIGestureRecognizerState as State, UIInteraction, UIPanGestureRecognizer,
    UIPinchGestureRecognizer, UIRotationGestureRecognizer, UIScrollView, UISwipeGestureRecognizer,
    UISwipeGestureRecognizerDirection as Direction, UITapGestureRecognizer, UITouch, UIView,
};
use rust_native_phone_core::{
    DragItem, Element, Event, Gesture, NodeId, Slot, SwipeDirection, Value,
};

use crate::application::{runtime, send};

#[derive(Default)]
pub(crate) struct Interactions(RefCell<Option<Box<Installed>>>);

#[derive(Default, PartialEq)]
struct Settings {
    double: bool,
    single: bool,
    pinch: bool,
    rotation: bool,
    swipe: bool,
    item: Option<DragItem>,
    lift_row: bool,
    destination: bool,
}

impl Settings {
    fn for_element(element: &Element) -> Self {
        if let Element::ListRow(row) = element {
            return Self {
                lift_row: row.reorderable && !row.holdable && row.menu.is_empty(),
                destination: row.reorderable,
                ..Self::default()
            };
        }
        let Some(g) = element.gestures() else {
            return Self::default();
        };
        let tappable = matches!(element, Element::Row(s) | Element::Column(s)
            | Element::Scroll(s) | Element::HorizontalScroll(s) if s.tappable);
        Self {
            double: g.double_tap,
            single: g.double_tap && tappable,
            pinch: g.pinch,
            rotation: g.rotation,
            swipe: g.swipe,
            item: element.drag_item().cloned(),
            lift_row: false,
            destination: g.drop_kind.is_some(),
        }
    }
}

struct Installed {
    target: Retained<Listener>,
    recognizers: Vec<Retained<UIGestureRecognizer>>,
    interactions: Vec<Retained<ProtocolObject<dyn UIInteraction>>>,
}

impl Interactions {
    pub(crate) fn apply(&self, id: NodeId, view: &UIView, element: &Element) {
        let settings = Settings::for_element(element);
        let mut installed = self.0.borrow_mut();
        if installed
            .as_ref()
            .is_some_and(|old| old.target.ivars().settings == settings)
        {
            return;
        }
        if let Some(old) = installed.take() {
            for recognizer in old.recognizers {
                view.removeGestureRecognizer(&recognizer);
            }
            for interaction in old.interactions {
                view.removeInteraction(&interaction);
            }
        }
        if settings == Settings::default() {
            return;
        }
        let mtm = view.mtm();
        let this = Listener::alloc(mtm).set_ivars(Input { id, settings });
        // SAFETY: NSObject's designated initializer.
        let target: Retained<Listener> = unsafe { msg_send![super(this), init] };
        let settings = &target.ivars().settings;
        let mut recognizers: Vec<Retained<UIGestureRecognizer>> = Vec::new();
        if settings.double {
            let double = UITapGestureRecognizer::new(mtm);
            double.setNumberOfTapsRequired(2);
            if settings.single {
                let single = UITapGestureRecognizer::new(mtm);
                single.requireGestureRecognizerToFail(&double);
                recognizers.push(Retained::into_super(single));
            }
            recognizers.push(Retained::into_super(double));
        }
        if settings.pinch {
            recognizers.push(Retained::into_super(UIPinchGestureRecognizer::new(mtm)));
        }
        if settings.rotation {
            recognizers.push(Retained::into_super(UIRotationGestureRecognizer::new(mtm)));
        }
        if settings.swipe {
            for direction in [
                Direction::Left,
                Direction::Right,
                Direction::Up,
                Direction::Down,
            ] {
                let swipe = UISwipeGestureRecognizer::new(mtm);
                swipe.setDirection(direction);
                recognizers.push(Retained::into_super(swipe));
            }
        }
        for recognizer in &recognizers {
            recognizer.setDelegate(Some(ProtocolObject::from_ref(&*target)));
            // SAFETY: Listener implements the one-argument selector and outlives the registration.
            unsafe { recognizer.addTarget_action(&target, sel!(recognize:)) };
            view.addGestureRecognizer(recognizer);
        }
        let mut interactions: Vec<Retained<ProtocolObject<dyn UIInteraction>>> = Vec::new();
        if settings.item.is_some() || settings.lift_row {
            let lift = UIDragInteraction::initWithDelegate(
                UIDragInteraction::alloc(mtm),
                ProtocolObject::from_ref(&*target),
            );
            lift.setEnabled(true);
            interactions.push(ProtocolObject::from_retained(lift));
        }
        if settings.destination {
            let drop = UIDropInteraction::initWithDelegate(
                UIDropInteraction::alloc(mtm),
                ProtocolObject::from_ref(&*target),
            );
            interactions.push(ProtocolObject::from_retained(drop));
        }
        for interaction in &interactions {
            view.addInteraction(interaction);
        }
        *installed = Some(Box::new(Installed {
            target,
            recognizers,
            interactions,
        }));
    }
}

struct Input {
    id: NodeId,
    settings: Settings,
}

define_class!(
    // SAFETY: NSObject supports subclassing. All UIKit callbacks run on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPInteractionListener"]
    #[ivars = Input]
    struct Listener;

    // SAFETY: NSObjectProtocol has no additional requirements.
    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        #[unsafe(method(recognize:))]
        fn recognize(&self, recognizer: &UIGestureRecognizer) {
            let id = self.ivars().id;
            if let Some(tap) = recognizer.downcast_ref::<UITapGestureRecognizer>() {
                let slot = if tap.numberOfTapsRequired() == 2 { Slot::DoubleTap } else { Slot::Press };
                send(id, slot, Value::None);
            } else if let Some(swipe) = recognizer.downcast_ref::<UISwipeGestureRecognizer>() {
                let direction = match swipe.direction() {
                    Direction::Left => SwipeDirection::Left,
                    Direction::Right => SwipeDirection::Right,
                    Direction::Up => SwipeDirection::Up,
                    Direction::Down => SwipeDirection::Down,
                    _ => return,
                };
                send(id, Slot::DirectionalSwipe, Value::Direction(direction));
            } else if let Some(pinch) = recognizer.downcast_ref::<UIPinchGestureRecognizer>() {
                sample(id, Slot::Pinch, pinch.state(), pinch.scale());
            } else if let Some(rotation) = recognizer.downcast_ref::<UIRotationGestureRecognizer>() {
                sample(id, Slot::Rotation, rotation.state(), rotation.rotation());
            }
        }
    }

    // SAFETY: Signatures match UIGestureRecognizerDelegate.
    unsafe impl UIGestureRecognizerDelegate for Listener {
        #[unsafe(method(gestureRecognizer:shouldReceiveTouch:))]
        fn accepts_touch(&self, gesture: &UIGestureRecognizer, touch: &UITouch) -> bool {
            accepts_touch(gesture, touch)
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn should_begin(&self, gesture: &UIGestureRecognizer) -> bool {
            !scroll_claims_swipe(gesture)
        }

        #[unsafe(method(gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:))]
        fn simultaneous(&self, a: &UIGestureRecognizer, b: &UIGestureRecognizer) -> bool {
            if a.downcast_ref::<UISwipeGestureRecognizer>().is_some() {
                b.downcast_ref::<UIPanGestureRecognizer>().is_some()
                    && b.view().is_some_and(|view| view.downcast_ref::<UIScrollView>().is_some())
            } else {
                a.view() == b.view() && (
                    a.downcast_ref::<UIPinchGestureRecognizer>().is_some() && b.downcast_ref::<UIRotationGestureRecognizer>().is_some()
                    || a.downcast_ref::<UIRotationGestureRecognizer>().is_some() && b.downcast_ref::<UIPinchGestureRecognizer>().is_some()
                )
            }
        }
    }

    // SAFETY: Signatures match UIDragInteractionDelegate.
    unsafe impl UIDragInteractionDelegate for Listener {
        #[unsafe(method_id(dragInteraction:itemsForBeginningSession:))]
        fn items(&self, _: &UIDragInteraction, _: &ProtocolObject<dyn UIDragSession>) -> Retained<NSArray<UIDragItem>> {
            let item = UIDragItem::initWithItemProvider(UIDragItem::alloc(self.mtm()), &NSItemProvider::new());
            // SAFETY: The drag retains this immutable source; only our local drop delegate reads it.
            unsafe { item.setLocalObject(Some(self)) };
            NSArray::from_retained_slice(&[item])
        }

        #[unsafe(method(dragInteraction:sessionIsRestrictedToDraggingApplication:))]
        fn local(&self, _: &UIDragInteraction, _: &ProtocolObject<dyn UIDragSession>) -> bool {
            true
        }

        #[unsafe(method(dragInteraction:sessionAllowsMoveOperation:))]
        fn movable(&self, _: &UIDragInteraction, _: &ProtocolObject<dyn UIDragSession>) -> bool {
            self.ivars().settings.lift_row
        }
    }

    // SAFETY: Signatures match UIDropInteractionDelegate.
    unsafe impl UIDropInteractionDelegate for Listener {
        #[unsafe(method(dropInteraction:canHandleSession:))]
        fn accepts(&self, _: &UIDropInteraction, session: &ProtocolObject<dyn UIDropSession>) -> bool {
            self.event(session).is_some()
        }

        #[unsafe(method_id(dropInteraction:sessionDidUpdate:))]
        fn proposal(&self, _: &UIDropInteraction, session: &ProtocolObject<dyn UIDropSession>) -> Retained<UIDropProposal> {
            let operation = match self.event(session) {
                Some(Event::Input { slot: Slot::Reorder, .. }) => UIDropOperation::Move,
                Some(_) => UIDropOperation::Copy,
                None => UIDropOperation::Cancel,
            };
            UIDropProposal::initWithDropOperation(UIDropProposal::alloc(self.mtm()), operation)
        }

        #[unsafe(method(dropInteraction:performDrop:))]
        fn perform(&self, _: &UIDropInteraction, session: &ProtocolObject<dyn UIDropSession>) {
            if let Some(event) = self.event(session) {
                runtime().send(event);
            }
        }
    }
);

fn accepts_touch(gesture: &UIGestureRecognizer, touch: &UITouch) -> bool {
    let surface = gesture.view();
    let mut hit = touch.view();
    while hit != surface {
        let Some(view) = hit else { return false };
        if view.downcast_ref::<UIControl>().is_some() {
            return false;
        }
        hit = view.superview();
    }
    true
}

fn scroll_claims_swipe(gesture: &UIGestureRecognizer) -> bool {
    let Some(swipe) = gesture.downcast_ref::<UISwipeGestureRecognizer>() else {
        return false;
    };
    let vertical = matches!(swipe.direction(), Direction::Up | Direction::Down);
    let mut ancestor = gesture.view();
    while let Some(view) = ancestor {
        if let Some(scroll) = view.downcast_ref::<UIScrollView>()
            && scroll.isScrollEnabled()
            && (if vertical {
                scroll.alwaysBounceVertical()
            } else {
                scroll.alwaysBounceHorizontal()
            })
        {
            return true;
        }
        ancestor = view.superview();
    }
    false
}

impl Listener {
    fn event(&self, session: &ProtocolObject<dyn UIDropSession>) -> Option<Event> {
        session.localDragSession()?;
        let items = session.items();
        if items.count() != 1 {
            return None;
        }
        let source = items
            .firstObject()?
            .localObject()?
            .downcast::<Self>()
            .ok()?;
        let input = source.ivars();
        runtime().renderer().tree().drop_event(
            input.id,
            self.ivars().id,
            input.settings.item.as_ref(),
        )
    }
}

fn sample(id: NodeId, slot: Slot, state: State, value: f64) {
    let gesture = match state {
        State::Began => Gesture::Began(value),
        State::Changed => Gesture::Changed(value),
        State::Ended => Gesture::Ended(value),
        State::Cancelled => Gesture::Cancelled,
        _ => return,
    };
    send(id, slot, Value::Gesture(gesture));
}
