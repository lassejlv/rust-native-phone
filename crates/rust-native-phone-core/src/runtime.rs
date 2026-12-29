use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt,
};

use crate::{
    Backend, Lifecycle, NodeId, Program, Renderer, Reply, Slot, Token, Value, app::Outcome,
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
    /// A link opened the app.
    Link(String),
    /// Another thread sent a message.
    Wake,
}

/// Runs an app on a platform: events in, native views and effects out.
pub struct Runtime<B> {
    renderer: Renderer<B>,
    program: RefCell<Box<dyn Program>>,
    queue: RefCell<VecDeque<Event>>,
    busy: Cell<bool>,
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
        while let Some(event) = self.next_event() {
            let touched = match &event {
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

    fn render(&self, outcome: Outcome, touched: Option<NodeId>) {
        let drafts = self.program.borrow_mut().view();
        let ids = self.renderer.apply(drafts, touched);
        self.program.borrow_mut().bind(ids);
        if let Some(id) = outcome
            .focus
            .and_then(|key| self.renderer.tree().find_key(&key))
        {
            self.backend().focus(id);
        }
        for effect in outcome.effects {
            self.backend().perform(effect);
        }
    }
}
