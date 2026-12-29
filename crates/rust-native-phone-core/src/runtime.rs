use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt,
};

use crate::{
    Backend, Element, Lifecycle, NodeId, Program, PushEvent, Renderer, Reply, Slot, Token, Value,
    app::Outcome,
};

/// Something that happened outside the app's own code.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The user did something to an element.
    Input {
        /// Which element.
        node: NodeId,
        /// Which of its events.
        slot: Slot,
        /// The new value.
        value: Value,
    },
    /// An effect finished.
    Reply {
        /// Which effect.
        token: Token,
        /// What came back.
        reply: Reply,
    },
    /// The app came to the front or left the screen.
    Lifecycle(Lifecycle),
    /// The phone's preferred language may have changed.
    DeviceLanguage(String),
    /// Native layout measured a new window, safe area or size class.
    Window(crate::WindowMetrics),
    /// A link opened the app.
    Link(String),
    /// A push registration, delivery or tap.
    Push(PushEvent),
    /// A scheduled job finished or was stopped.
    #[cfg(feature = "background-jobs")]
    BackgroundJob(Result<(), crate::JobError>),
    /// A batch of purchase changes, or a store error.
    PurchaseUpdate(Result<Vec<crate::Purchase>, crate::StoreError>),
    /// An app-wide position or geofence event.
    BackgroundLocation(crate::BackgroundLocationEvent),
    /// A new or rotated push token for a Live Activity.
    #[cfg(not(target_os = "android"))]
    ActivityToken(crate::ActivityToken),
    /// Another thread sent a message.
    Wake,
}

/// Runs an app on a platform: events in, native views and effects out.
pub struct Runtime<B> {
    renderer: Renderer<B>,
    program: RefCell<Box<dyn Program>>,
    queue: RefCell<VecDeque<Event>>,
    busy: Cell<bool>,
    foreground: Cell<bool>,
    location_listener: Cell<Option<NodeId>>,
}

impl<B> fmt::Debug for Runtime<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime")
            .field("renderer", &self.renderer)
            .field("queue", &self.queue)
            .finish_non_exhaustive()
    }
}

impl<B: Backend> Runtime<B> {
    /// Connect an app to a platform. Nothing shows until [`start`](Self::start).
    pub fn new(backend: B, program: Box<dyn Program>) -> Self {
        backend.configure(program.config());
        Self {
            renderer: Renderer::new(backend),
            program: RefCell::new(program),
            queue: RefCell::default(),
            busy: Cell::new(false),
            foreground: Cell::new(true),
            location_listener: Cell::new(None),
        }
    }

    /// The renderer, for looking up elements.
    pub fn renderer(&self) -> &Renderer<B> {
        &self.renderer
    }

    /// The platform's side.
    pub fn backend(&self) -> &B {
        self.renderer.backend()
    }

    /// Show the first screen.
    pub fn start(&self) {
        self.busy.set(true);
        let outcome = self.program.borrow_mut().start(&self.backend().language());
        self.render(outcome, None);
        self.drain();
    }

    /// Show the current screen again in new native views.
    pub fn remount(&self) {
        let was_busy = self.busy.replace(true);
        self.renderer.remount();
        if self.is_watching_location() {
            self.backend().watch_location(true);
        }
        self.send(Event::DeviceLanguage(self.backend().language()));
        if !was_busy {
            self.drain();
        }
    }

    /// Make the native views for a list row that is about to scroll into sight.
    pub fn mount(&self, row: NodeId) {
        self.renderer.mount(row);
    }

    /// Handle an event now, or right after the one being handled.
    pub fn send(&self, event: Event) {
        if matches!(event, Event::Lifecycle(Lifecycle::Foreground)) {
            let language = self.backend().language();
            self.queue
                .borrow_mut()
                .push_back(Event::DeviceLanguage(language));
        }
        self.queue.borrow_mut().push_back(event);
        if !self.busy.replace(true) {
            self.drain();
        }
    }

    fn drain(&self) {
        while let Some(mut event) = self.next_event() {
            if let Event::Input {
                node,
                slot: Slot::AccessibilityAction,
                value,
            } = &event
                && !matches!(value, Value::Text(title) if self.renderer.tree().accepts_action(*node, title))
            {
                continue;
            }
            if let Event::Lifecycle(change) = event {
                let before = self.is_watching_location();
                self.foreground.set(change == Lifecycle::Foreground);
                self.sync_location(before);
            }
            if let Event::Input { node, value, .. } = &mut event
                && matches!(value, Value::Date(_) | Value::DateTime(_) | Value::Time(_))
                && let Some(node) = self.renderer.tree().get(*node)
            {
                match (&node.element, value) {
                    (Element::DatePicker(picker), Value::Date(date)) => *date = picker.clamp(*date),
                    (Element::DatePicker(picker), Value::DateTime(value)) => {
                        *value = picker.clamp_date_time(*value)
                    }
                    (Element::TimePicker(picker), Value::Time(time)) => *time = picker.clamp(*time),
                    _ => {}
                }
            }
            let touched = match &event {
                #[cfg(feature = "media")]
                Event::Input {
                    slot: Slot::Media, ..
                } => None,
                Event::Input {
                    slot:
                        Slot::Location
                        | Slot::Pinch
                        | Slot::Rotation
                        | Slot::DoubleTap
                        | Slot::DirectionalSwipe
                        | Slot::Drop
                        | Slot::Reorder,
                    ..
                } => None,
                Event::Input { node, .. } => Some(*node),
                _ => None,
            };
            let outcome = self.program.borrow_mut().handle(event);
            if let Some(outcome) = outcome {
                self.render(outcome, touched);
            }
        }
        self.busy.set(false);
    }

    fn next_event(&self) -> Option<Event> {
        self.queue.borrow_mut().pop_front()
    }

    /// Deliver an update to the active foreground watch, if any.
    pub fn location(&self, result: Result<crate::Coordinate, crate::LocationError>) {
        self.location_fix(result.map(crate::LocationFix::from));
    }

    /// Deliver a foreground position with its accuracy estimate to the active watch.
    pub fn location_fix(&self, result: Result<crate::LocationFix, crate::LocationError>) {
        if self.foreground.get()
            && let Some(node) = self.location_listener.get()
        {
            self.send(Event::input(
                node,
                Slot::Location,
                Value::LocationFix(result),
            ));
        }
    }

    pub(crate) fn is_watching_location(&self) -> bool {
        self.foreground.get() && self.location_listener.get().is_some()
    }

    fn sync_location(&self, before: bool) {
        let after = self.is_watching_location();
        if before != after {
            self.backend().watch_location(after);
        }
    }

    fn render(&self, outcome: Outcome, touched: Option<NodeId>) {
        let drafts = self.program.borrow_mut().view();
        let ids = self.renderer.apply(drafts, touched);
        let listener = self.program.borrow_mut().bind(ids, &self.renderer.tree());
        let before = self.is_watching_location();
        self.location_listener.set(listener);
        self.sync_location(before);
        if let Some(key) = outcome.scroll.filter(|key| !key.is_empty()) {
            self.scroll_to(&key);
        }
        if let Some(id) = outcome
            .focus
            .and_then(|key| self.renderer.tree().find_key(&key))
        {
            self.backend().focus(id);
        }
        if let Some(key) = outcome.accessibility_focus.filter(|key| !key.is_empty())
            && let Some(id) = self.renderer.tree().find_key(&key)
            && self.renderer.tree().accessibility_target(id)
        {
            self.backend().accessibility_focus(id);
        }
        for effect in outcome.effects {
            self.backend().perform(effect);
        }
    }

    fn scroll_to(&self, key: &str) {
        let tree = self.renderer.tree();
        let Some(id) = tree.find_key(key) else { return };
        let mut target = id;
        for (parent, node) in tree.ancestors(id) {
            match node.element {
                Element::ListRow(_) => target = parent,
                Element::Scroll(_) | Element::HorizontalScroll(_) | Element::List(_) => {
                    self.backend().scroll_to(parent, target);
                    break;
                }
                _ => {}
            }
        }
    }
}
