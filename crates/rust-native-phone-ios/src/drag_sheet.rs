use std::cell::{Cell, RefCell};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
};
use objc2_foundation::{NSObject, NSRunLoop, NSRunLoopCommonModes, NSString, ns_string};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};
use objc2_ui_kit::{
    NSLayoutConstraint, NSObjectUIAccessibility, UIAccessibilityIsReduceMotionEnabled, UIButton,
    UIControlEvents, UIGestureRecognizerState, UIPanGestureRecognizer, UIView,
};
use rust_native_phone_core::{DragSheet, NodeId, Slot, Value};

use crate::application::send;
mod geometry;
mod surface;
use surface::Surface;

pub(crate) struct PanelState {
    id: NodeId,
    view: Retained<Surface>,
    height: Retained<NSLayoutConstraint>,
    pan: Retained<UIPanGestureRecognizer>,
    tracking: Cell<bool>,
    heights: RefCell<Vec<f64>>,
    selected: Cell<usize>,
    start: Cell<f64>,
    velocity: Cell<f64>,
    release: Cell<f64>,
    time: Cell<f64>,
    link: RefCell<Option<Retained<CADisplayLink>>>,
}

define_class!(
    // SAFETY: NSObject supports subclassing. UIKit invokes this target on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPDragSheet"]
    #[ivars = PanelState]
    pub(crate) struct Panel;

    impl Panel {
        #[unsafe(method(grab:))]
        fn grab(&self, _: &UIButton) {
            self.stop();
            let state = self.ivars();
            state.tracking.set(true);
            state.start.set(state.view.bounds().size.height);
        }

        #[unsafe(method(cycle:))]
        fn cycle(&self, _: &UIButton) {
            let state = self.ivars();
            state.tracking.set(false);
            let next = (state.selected.get() + 1) % state.heights.borrow().len();
            send(state.id, Slot::Change, Value::Index(next));
        }

        #[unsafe(method(cancel:))]
        fn cancel(&self, _: &UIButton) {
            if !matches!(self.ivars().pan.state(), UIGestureRecognizerState::Began | UIGestureRecognizerState::Changed) {
                self.ivars().tracking.set(false);
                self.settle();
            }
        }

        #[unsafe(method(drag:))]
        fn drag(&self, pan: &UIPanGestureRecognizer) {
            let state = self.ivars();
            match pan.state() {
                UIGestureRecognizerState::Began | UIGestureRecognizerState::Changed => {
                    self.stop();
                    state.tracking.set(true);
                    let height = state.start.get() - pan.translationInView(None).y;
                    let heights = state.heights.borrow();
                    let limit = height.clamp(heights[0], heights[heights.len()-1]);
                    self.move_to((limit + (height - limit) * 0.15).max(44.0));
                }
                UIGestureRecognizerState::Ended => {
                    state.tracking.set(false);
                    let speed = -pan.velocityInView(None).y;
                    let projected = state.view.bounds().size.height + speed * 0.18;
                    let distance = |value: f64| (value - projected).abs();
                    let next = state.heights.borrow().iter().enumerate()
                        .min_by(|(_, a), (_, b)| distance(**a).total_cmp(&distance(**b)))
                        .map_or(0, |(index, _)| index);
                    state.release.set(speed);
                    send(state.id, Slot::Change, Value::Index(next));
                }
                _ => {
                    state.tracking.set(false);
                    self.settle();
                }
            }
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _: &CADisplayLink) {
            let state = self.ivars();
            let target = self.target();
            let elapsed = CACurrentMediaTime() - state.time.get();
            if let Some(height) = geometry::spring(state.start.get(), target, state.velocity.get(), elapsed) {
                self.move_to(height);
            } else {
                self.stop();
                self.move_to(target);
            }
        }
    }
);

impl Panel {
    pub(crate) fn new(id: NodeId, mtm: MainThreadMarker) -> Retained<Self> {
        let view = Surface::new(mtm);
        let height = view.heightAnchor().constraintEqualToConstant(44.0);
        height.setPriority(700.0);
        height.setActive(true);
        let pan = UIPanGestureRecognizer::new(mtm);
        pan.setMaximumNumberOfTouches(1);
        view.handle().addGestureRecognizer(&pan);
        let this = Self::alloc(mtm).set_ivars(PanelState {
            id,
            view,
            height,
            tracking: Cell::default(),
            pan: pan.clone(),
            heights: RefCell::default(),
            selected: Cell::default(),
            start: Cell::default(),
            velocity: Cell::default(),
            release: Cell::default(),
            time: Cell::default(),
            link: RefCell::default(),
        });
        // SAFETY: init is NSObject's designated initializer.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let handle = this.handle();
        // SAFETY: Panel implements the selectors above with the corresponding UIKit argument.
        unsafe {
            pan.addTarget_action(&this, sel!(drag:));
            handle.addTarget_action_forControlEvents(
                Some(&this),
                sel!(grab:),
                UIControlEvents::TouchDown,
            );
            handle.addTarget_action_forControlEvents(
                Some(&this),
                sel!(cycle:),
                UIControlEvents::TouchUpInside,
            );
            handle.addTarget_action_forControlEvents(
                Some(&this),
                sel!(cancel:),
                UIControlEvents::TouchCancel | UIControlEvents::TouchUpOutside,
            );
        }
        this
    }

    pub(crate) fn view(&self) -> Retained<UIView> {
        Retained::into_super(self.ivars().view.clone())
    }

    pub(crate) fn content(&self, scroll: &UIView) {
        self.ivars().view.content(scroll);
    }

    pub(crate) fn handle(&self) -> &UIButton {
        self.ivars().view.handle()
    }

    pub(crate) fn apply(&self, props: &DragSheet) {
        let state = self.ivars();
        state
            .heights
            .replace(props.heights.iter().copied().map(f64::from).collect());
        let changed = state.selected.replace(props.selected) != props.selected;
        let style = props.style.as_deref().cloned().unwrap_or_default();
        state.view.apply(&style);
        if changed && style.scroll_to_top_on_change {
            state.view.scroll_to_top();
        }
        let value = format!("{} of {}", props.selected + 1, props.heights.len());
        self.handle()
            .setAccessibilityLabel(Some(ns_string!("Resize sheet")), self.mtm());
        self.handle()
            .setAccessibilityValue(Some(&NSString::from_str(&value)), self.mtm());
        if !state.tracking.get() {
            self.settle();
        }
    }

    fn target(&self) -> f64 {
        let state = self.ivars();
        state.heights.borrow()[state.selected.get()]
    }

    fn move_to(&self, height: f64) {
        let state = self.ivars();
        state.height.setConstant(height);
        if let Some(parent) = state.view.superview() {
            parent.layoutIfNeeded();
        }
    }

    pub(crate) fn stop(&self) {
        if let Some(link) = self.ivars().link.take() {
            link.invalidate();
        }
    }

    fn settle(&self) {
        let state = self.ivars();
        self.stop();
        state.velocity.set(state.release.take());
        let target = self.target();
        let current = state.view.bounds().size.height;
        if state.view.window().is_none()
            || UIAccessibilityIsReduceMotionEnabled()
            || (target - current).abs() < 0.5
        {
            self.move_to(target);
            return;
        }
        state.start.set(current);
        state.time.set(CACurrentMediaTime());
        // SAFETY: tick: accepts a display link. It runs on the main run loop and is
        // invalidated on completion, interruption and removal.
        unsafe {
            let link = CADisplayLink::displayLinkWithTarget_selector(self, sel!(tick:));
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
            state.link.replace(Some(link));
        }
    }
}
