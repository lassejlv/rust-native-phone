use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use objc2::{
    DefinedClass, MainThreadOnly, Message, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_core_foundation::{CGAffineTransform, CGPoint};
use objc2_foundation::{NSObject, NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    NSObjectUIAccessibility, UIAccessibilityIsReduceMotionEnabled, UIGestureRecognizer,
    UIGestureRecognizerDelegate, UIGestureRecognizerState, UILabel, UILongPressGestureRecognizer,
    UIView,
};
use rust_native_phone_core::{Element, Motion, Node, NodeId, Tree, playback::Playback};

use crate::backend::Mounted;

#[derive(Default)]
pub(crate) struct Animations {
    active: RefCell<HashMap<NodeId, Retained<Driver>>>,
    exits: RefCell<HashMap<(NodeId, String), Weak<Driver>>>,
}

impl Animations {
    pub(crate) fn apply(&self, id: NodeId, node: &Node, mounted: &Mounted) {
        let Some(mut settings) = node.common.motion.as_deref().copied() else {
            self.remove(id);
            return;
        };
        let view = match mounted {
            Mounted::Row(row) => Retained::into_super(row.stack().retain()),
            _ => match mounted.view() {
                Some(view) => view,
                None => return,
            },
        };
        let enabled = match &node.element {
            Element::Button(button) => button.enabled,
            Element::ListRow(row) => row.tappable || row.holdable,
            Element::Column(stack)
            | Element::Row(stack)
            | Element::Scroll(stack)
            | Element::HorizontalScroll(stack) => stack.tappable || stack.holdable,
            _ => false,
        };
        if !enabled {
            settings.pressed = None;
        }
        let driver = self
            .active
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                let driver = Driver::new(view, node.parent, node.key.clone(), settings);
                if !node.key.is_empty()
                    && let Some(exit) = self
                        .exits
                        .borrow_mut()
                        .remove(&(node.parent, node.key.clone()))
                        .and_then(|weak| weak.load())
                {
                    let old = exit.ivars();
                    old.stopped.set(true);
                    old.view.removeFromSuperview();
                    driver
                        .ivars()
                        .playback
                        .borrow_mut()
                        .resume_from(&old.playback.borrow());
                }
                driver
            })
            .clone();
        let state = driver.ivars();
        state.playback.borrow_mut().update(settings);
        state.settings.set(settings);
        if let Element::Label(label) = &node.element {
            state
                .number_style
                .replace(settings.number.map(|_| label.clone()));
            state.drawn_number.set(settings.number);
        }
        if settings.pressed.is_some() && state.gesture.borrow().is_none() {
            let touch = UILongPressGestureRecognizer::new(driver.mtm());
            touch.setMinimumPressDuration(0.0);
            touch.setCancelsTouchesInView(false);
            touch.setDelaysTouchesEnded(false);
            touch.setDelegate(Some(ProtocolObject::from_ref(&*driver)));
            // SAFETY: The driver owns the recognizer and implements `pressed:` for its lifetime.
            unsafe { touch.addTarget_action(&driver, sel!(pressed:)) };
            match mounted {
                Mounted::Row(row) => row.cell().addGestureRecognizer(&touch),
                _ => state.view.addGestureRecognizer(&touch),
            }
            *state.gesture.borrow_mut() = Some(touch);
        }
        if let Some(touch) = state.gesture.borrow().as_ref() {
            touch.setEnabled(settings.pressed.is_some());
        }
        if settings.pressed.is_none() {
            state.down.set(false);
        }
        driver.draw();
    }

    pub(crate) fn remove(&self, id: NodeId) {
        let Some(driver) = self.active.borrow_mut().remove(&id) else {
            return;
        };
        let state = driver.ivars();
        state.stopped.set(true);
        if let Some(touch) = state.gesture.take()
            && let Some(owner) = touch.view()
        {
            owner.removeGestureRecognizer(&touch);
        }
        state.view.setAlpha(1.0);
        state.view.setTransform(identity());
    }

    pub(crate) fn capture(&self, tree: &Tree) {
        self.exits
            .borrow_mut()
            .retain(|_, weak| weak.load().is_some());
        if self.active.borrow().is_empty() || UIAccessibilityIsReduceMotionEnabled() {
            return;
        }
        let mut exits = Vec::new();
        for (&id, driver) in self.active.borrow().iter() {
            let state = driver.ivars();
            if state.view.window().is_none() {
                continue;
            }
            if tree.get(id).is_none() && tree.get(state.parent).is_some() {
                exits.push(driver.clone());
            } else if state.settings.get().animation.is_some() {
                state.before.set(Some(state.bounds()));
            }
        }
        for driver in exits {
            let state = driver.ivars();
            if let Some(exit) = driver.exit()
                && !state.key.is_empty()
            {
                self.exits
                    .borrow_mut()
                    .insert((state.parent, state.key.clone()), Weak::new(&exit));
            }
        }
    }

    pub(crate) fn commit(&self) {
        let changed: Vec<_> = self
            .active
            .borrow()
            .values()
            .filter(|driver| driver.ivars().before.get().is_some())
            .cloned()
            .collect();
        if let Some(window) = changed
            .iter()
            .find_map(|driver| driver.ivars().view.window())
        {
            window.layoutIfNeeded();
        }
        for driver in changed {
            let state = driver.ivars();
            if let Some(before) = state.before.take() {
                state.playback.borrow_mut().layout(before, state.bounds());
                driver.draw();
            }
        }
    }

    pub(crate) fn resume(&self) {
        for driver in self.active.borrow().values() {
            if driver.ivars().settings.get().pulse && driver.ivars().view.window().is_some() {
                driver.draw();
            }
        }
    }

    pub(crate) fn resume_row(&self, row: NodeId, tree: &Tree) {
        if self.active.borrow().is_empty() {
            return;
        }
        if let Some(driver) = self.active.borrow().get(&row)
            && driver.ivars().settings.get().pulse
        {
            driver.draw();
        }
        if let Some(node) = tree.get(row) {
            for &child in &node.children {
                self.resume_row(child, tree);
            }
        }
    }
}

fn identity() -> CGAffineTransform {
    CGAffineTransform {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    }
}

struct State {
    view: Retained<UIView>,
    parent: NodeId,
    key: String,
    settings: Cell<Motion>,
    playback: RefCell<Playback>,
    before: Cell<Option<[f64; 4]>>,
    gesture: RefCell<Option<Retained<UILongPressGestureRecognizer>>>,
    down: Cell<bool>,
    origin: Cell<CGPoint>,
    last: Cell<Option<f64>>,
    scheduled: Cell<bool>,
    stopped: Cell<bool>,
    exiting: Cell<bool>,
    drawn_number: Cell<Option<i32>>,
    number_style: RefCell<Option<rust_native_phone_core::Label>>,
}

impl State {
    fn bounds(&self) -> [f64; 4] {
        let center = self.view.center();
        let size = self.view.bounds().size;
        [center.x, center.y, size.width, size.height]
    }

    fn advance(&self, seconds: f64, reduced: bool) -> bool {
        let frame = self
            .playback
            .borrow_mut()
            .frame(seconds, self.down.get(), reduced);
        self.view.setAlpha(frame.opacity);
        self.view.setTransform(CGAffineTransform {
            a: frame.scale_x,
            d: frame.scale_y,
            tx: frame.x,
            ty: frame.y,
            ..identity()
        });
        if let Some(number) = frame.number
            && self.drawn_number.replace(Some(number)) != Some(number)
            && let Some(label) = self.view.downcast_ref::<UILabel>()
            && let Some(style) = self.number_style.borrow().as_ref()
        {
            crate::typography::set_label_text(label, &number.to_string(), style);
        }
        frame.running
    }
}

define_class!(
    // SAFETY: NSObject permits subclassing; the driver is only used on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPMotionDriver"]
    #[ivars = State]
    struct Driver;

    impl Driver {
        #[unsafe(method(tick:))]
        fn tick(&self, link: &CADisplayLink) {
            let state = self.ivars();
            let now = link.timestamp();
            let seconds = state.last.replace(Some(now)).map_or(0.0, |last| (now - last).max(0.0));
            let reduced = UIAccessibilityIsReduceMotionEnabled() || state.view.window().is_none();
            if state.stopped.get() || !state.advance(seconds, reduced) {
                state.scheduled.set(false);
                state.last.set(None);
                if state.exiting.get() {
                    state.view.removeFromSuperview();
                }
                link.invalidate();
            }
        }

        #[unsafe(method(pressed:))]
        fn pressed(&self, recognizer: &UIGestureRecognizer) {
            let state = self.ivars();
            let point = recognizer.locationInView(None);
            let down = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    state.origin.set(point);
                    true
                }
                UIGestureRecognizerState::Changed => {
                    let origin = state.origin.get();
                    state.down.get() && (point.x - origin.x).hypot(point.y - origin.y) < 10.0
                }
                _ => false,
            };
            if state.down.replace(down) != down {
                self.draw();
            }
        }
    }

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Driver {}

    // SAFETY: The selector and signature match UIGestureRecognizerDelegate.
    unsafe impl UIGestureRecognizerDelegate for Driver {
        #[unsafe(method(gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:))]
        fn simultaneous(&self, _: &UIGestureRecognizer, _: &UIGestureRecognizer) -> bool {
            true
        }
    }
);

impl Driver {
    fn new(
        view: Retained<UIView>,
        parent: NodeId,
        key: String,
        settings: Motion,
    ) -> Retained<Self> {
        let this = Self::alloc(view.mtm()).set_ivars(State {
            view,
            parent,
            key,
            settings: Cell::new(settings),
            playback: RefCell::new(Playback::new(settings)),
            before: Cell::default(),
            gesture: RefCell::default(),
            down: Cell::default(),
            origin: Cell::default(),
            last: Cell::default(),
            scheduled: Cell::default(),
            stopped: Cell::default(),
            exiting: Cell::default(),
            drawn_number: Cell::default(),
            number_style: RefCell::default(),
        });
        // SAFETY: `init` is NSObject's designated initializer.
        unsafe { msg_send![super(this), init] }
    }

    fn draw(&self) {
        let state = self.ivars();
        if state.stopped.get()
            || !state.advance(0.0, UIAccessibilityIsReduceMotionEnabled())
            || state.scheduled.replace(true)
        {
            return;
        }
        // SAFETY: `tick:` takes this display link. The main run loop retains it until invalidation.
        unsafe {
            let link = CADisplayLink::displayLinkWithTarget_selector(self, sel!(tick:));
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
        }
    }

    fn exit(&self) -> Option<Retained<Self>> {
        let state = self.ivars();
        let settings = state.settings.get();
        settings.transition?;
        let view = &state.view;
        if view.alpha() <= 0.0 || view.isHidden() {
            return None;
        }
        let parent = view.superview()?;
        let copy = view.snapshotViewAfterScreenUpdates(false)?;
        copy.setCenter(view.center());
        copy.setUserInteractionEnabled(false);
        copy.setAccessibilityElementsHidden(true, self.mtm());
        parent.addSubview(&copy);
        let driver = Self::new(copy, state.parent, String::new(), settings);
        driver.ivars().exiting.set(true);
        let mut playback = state.playback.borrow().clone();
        playback.exit();
        driver.ivars().playback.replace(playback);
        driver.draw();
        if !driver.ivars().scheduled.get() {
            driver.ivars().view.removeFromSuperview();
            return None;
        }
        Some(driver)
    }
}
