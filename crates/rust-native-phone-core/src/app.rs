use std::{collections::HashMap, fmt, sync::mpsc};

use crate::{
    Commands, Effect, EffectKind, Event, NodeId, PushEvent, Sender, Slot, StreamEvent,
    StringsError, Token, Value, View, Waker, Weight,
    commands::{Callback, Delivery, Pending},
    strings::Catalog,
    view::{Drafts, Handler, Handlers},
};

/// Whether the user is looking at the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lifecycle {
    /// The app came to the front.
    Foreground,
    /// The app left the screen. Save anything that isn't saved yet.
    Background,
}

/// Settings for the whole app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Config {
    /// Thickness of screen titles, or the platform's own when empty.
    pub title_weight: Option<Weight>,
}

type ViewFn<S, M> = Box<dyn Fn(&S, &mut View<M>)>;
type UpdateFn<S, M> = Box<dyn FnMut(&mut S, M, &mut Commands<M>)>;
type LifecycleFn<M> = Box<dyn Fn(Lifecycle) -> M>;
type LinkFn<M> = Box<dyn Fn(String) -> M>;
type PurchaseFn<M> = Box<dyn Fn(Result<Vec<crate::Purchase>, crate::StoreError>) -> M>;

/// An app: its state, how to show it and how it changes.
pub struct App<S, M> {
    pub(crate) state: S,
    #[cfg(debug_assertions)]
    pub(crate) development: crate::devtools::Development<S, M>,
    view: ViewFn<S, M>,
    update: UpdateFn<S, M>,
    config: Config,
    translations: Catalog,
    lifecycle: Option<LifecycleFn<M>>,
    on_window: Option<Box<dyn Fn(crate::WindowMetrics) -> M>>,
    link: Option<LinkFn<M>>,
    push: Option<Box<dyn Fn(PushEvent) -> M>>,
    #[cfg(feature = "background-jobs")]
    pub(crate) job: Option<crate::background::JobListener<M>>,
    purchases: Option<PurchaseFn<M>>,
    background_location: Option<Box<dyn Fn(crate::BackgroundLocationEvent) -> M>>,
    #[cfg(not(target_os = "android"))]
    activity_token: Option<Box<dyn Fn(crate::ActivityToken) -> M>>,
    start: Option<M>,
}

impl<S: fmt::Debug, M> fmt::Debug for App<S, M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("App")
            .field("state", &self.state)
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl<S: 'static, M: 'static> App<S, M> {
    /// Describe an app.
    ///
    /// `view` describes the screen for a state. `update` changes the state in response to one
    /// message. Both run on the UI thread, so move slow work to [`Commands::run`].
    pub fn new(
        state: S,
        view: impl Fn(&S, &mut View<M>) + 'static,
        update: impl FnMut(&mut S, M, &mut Commands<M>) + 'static,
    ) -> Self {
        Self {
            state,
            #[cfg(debug_assertions)]
            development: crate::devtools::Development::new(),
            view: Box::new(view),
            update: Box::new(update),
            config: Config::default(),
            translations: Catalog::default(),
            lifecycle: None,
            on_window: None,
            link: None,
            push: None,
            #[cfg(feature = "background-jobs")]
            job: None,
            purchases: None,
            background_location: None,
            #[cfg(not(target_os = "android"))]
            activity_token: None,
            start: None,
        }
    }

    /// Load `(language tag, UTF-8 .strings contents)` pairs once. The first language
    /// is used if neither the phone's language nor a parent tag matches.
    ///
    /// # Errors
    ///
    /// Returns the language and line of the first malformed entry.
    pub fn translations<'a>(
        mut self,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, StringsError> {
        self.translations = Catalog::parse(files)?;
        Ok(self)
    }

    /// Send a message when the app comes to the front or leaves the screen.
    #[must_use]
    pub fn on_lifecycle(mut self, message: impl Fn(Lifecycle) -> M + 'static) -> Self {
        self.lifecycle = Some(Box::new(message));
        self
    }

    /// Send a message after the first window measurement and whenever it changes.
    /// For layout alone, read [`View::window`] instead.
    #[must_use]
    pub fn on_window(mut self, message: impl Fn(crate::WindowMetrics) -> M + 'static) -> Self {
        self.on_window = Some(Box::new(message));
        self
    }

    /// Send a message when a link opens the app, such as `notes://tasks/5`.
    ///
    /// Set `scheme` or `https-links` under `[package.metadata.phone]` and pass the
    /// URL to [`Router::open`](crate::Router::open). HTTPS links also need a website
    /// association. Any app or website can send a link; don't treat it as authorization.
    #[must_use]
    pub fn on_link(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.link = Some(Box::new(message));
        self
    }

    /// Receive push tokens, registration failures, foreground payloads and taps.
    ///
    /// Registers again at launch if notifications are already allowed. Never prompts.
    /// After the user grants permission, call [`Commands::register_push`].
    #[must_use]
    pub fn on_push(mut self, message: impl Fn(PushEvent) -> M + 'static) -> Self {
        self.push = Some(Box::new(message));
        self
    }

    /// Observe purchase updates from launch, including unfinished or delayed transactions.
    /// Results may repeat. Verify and deduplicate on your server before delivery.
    #[must_use]
    pub fn on_purchase_update(
        mut self,
        message: impl Fn(Result<Vec<crate::Purchase>, crate::StoreError>) -> M + 'static,
    ) -> Self {
        self.purchases = Some(Box::new(message));
        self
    }

    /// Receive background positions and region transitions independently of the current screen.
    /// Installing this handler never requests access, starts a session or registers a region.
    #[must_use]
    pub fn on_background_location(
        mut self,
        message: impl Fn(crate::BackgroundLocationEvent) -> M + 'static,
    ) -> Self {
        self.background_location = Some(Box::new(message));
        self
    }

    /// Receive the current APNs token and any changes, including for activities already running.
    #[cfg(not(target_os = "android"))]
    #[must_use]
    pub fn on_activity_token(
        mut self,
        message: impl Fn(crate::ActivityToken) -> M + 'static,
    ) -> Self {
        self.activity_token = Some(Box::new(message));
        self
    }

    /// Send a message at launch, before the first screen shows. Use it to load data.
    #[must_use]
    pub fn on_start(mut self, message: M) -> Self {
        self.start = Some(message);
        self
    }

    /// Set the thickness of screen titles instead of using the platform's own.
    #[must_use]
    pub fn title_weight(mut self, weight: Weight) -> Self {
        self.config.title_weight = Some(weight);
        self
    }

    /// Erase the app's types so a platform can run it.
    #[doc(hidden)]
    #[must_use]
    pub fn into_program(self, wake: Waker) -> Box<dyn Program> {
        Box::new(Running::new(self, wake))
    }
}

/// An app with its types erased.
#[doc(hidden)]
pub trait Program {
    /// Settings for the whole app.
    fn config(&self) -> Config;
    /// Run the launch hook.
    fn start(&mut self, language: &str) -> Outcome;
    /// Describe the current screen.
    fn view(&mut self) -> Drafts;
    /// Connect the described elements' handlers to their ids.
    fn bind(&mut self, ids: Vec<NodeId>, tree: &crate::Tree) -> Option<NodeId>;
    /// Turn an event into state changes. Returns `None` if nothing listens for it.
    fn handle(&mut self, event: Event) -> Option<Outcome>;
}

/// What an update asked for besides changing the state.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct Outcome {
    pub effects: Vec<Effect>,
    pub focus: Option<String>,
    pub accessibility_focus: Option<String>,
    pub scroll: Option<String>,
}

pub(crate) struct Running<S, M> {
    pub(crate) app: App<S, M>,
    window: Option<crate::WindowMetrics>,
    window_read: bool,
    handlers: Handlers<M>,
    /// The id of each described element, by its position.
    ids: Vec<NodeId>,
    replies: HashMap<Token, Callback<M>>,
    inbox: mpsc::Receiver<Delivery<M>>,
    #[cfg(feature = "async")]
    tasks: crate::tasks::Tasks,
    sender: Sender<M>,
}

impl<S: 'static, M: 'static> Running<S, M> {
    pub(crate) fn new(app: App<S, M>, wake: Waker) -> Self {
        let (messages, inbox) = mpsc::channel();
        Self {
            app,
            window: None,
            window_read: false,
            handlers: Vec::new(),
            ids: Vec::new(),
            replies: HashMap::new(),
            inbox,
            #[cfg(feature = "async")]
            tasks: Default::default(),
            sender: Sender::new(messages, wake),
        }
    }

    /// Find what an element does with an event. Setting a handler twice keeps the last one.
    fn take_handler(&mut self, node: NodeId, slot: Slot) -> Option<Handler<M>> {
        let element = self.ids.iter().position(|id| *id == node)?;
        let place = self
            .handlers
            .iter()
            .rposition(|(index, kind, _)| *index == element && *kind == slot)?;
        Some(self.handlers.swap_remove(place).2)
    }

    pub(crate) fn awaiting(&self, token: Token) -> bool {
        self.replies.contains_key(&token)
    }

    fn process(&mut self, event: Event) -> Option<Outcome> {
        let messages: Vec<M> = match event {
            Event::Input { node, slot, value } => self
                .take_handler(node, slot)
                .and_then(|handler| handler(value))
                .into_iter()
                .collect(),
            Event::Reply { token, reply } => match self.replies.remove(&token)? {
                Callback::Once(handler) => handler(reply).into_iter().collect(),
                Callback::Socket(mut handler) => {
                    let crate::Reply::WebSocket(event) = reply else {
                        self.replies.insert(token, Callback::Socket(handler));
                        return None;
                    };
                    let terminal = event.terminal();
                    let message = handler(event);
                    if !terminal {
                        self.replies.insert(token, Callback::Socket(handler));
                    }
                    vec![message]
                }
                Callback::Bluetooth(handler) => match reply {
                    crate::Reply::Radio(Ok(crate::RadioReply::Bluetooth(event))) => {
                        let message = handler(Ok(event));
                        self.replies.insert(token, Callback::Bluetooth(handler));
                        vec![message]
                    }
                    crate::Reply::Radio(Err(error)) => vec![handler(Err(error))],
                    _ => vec![handler(Err(crate::RadioError::Failed))],
                },
                Callback::Stream(mut stream) => {
                    let reading = matches!(reply, crate::Reply::Chunk(_));
                    let events = stream.receive(reply);
                    self.replies.insert(token, Callback::Stream(stream));
                    return self.stream_events(token, events, reading);
                }
            },
            Event::Lifecycle(change) => self
                .app
                .lifecycle
                .iter()
                .map(|message| message(change))
                .collect(),
            Event::Link(link) => self
                .app
                .link
                .iter()
                .map(|message| message(link.clone()))
                .collect(),
            Event::PurchaseUpdate(result) => self
                .app
                .purchases
                .as_ref()
                .map(|message| message(result))
                .into_iter()
                .collect(),
            Event::BackgroundLocation(event) => {
                vec![(self.app.background_location.as_ref()?)(event)]
            }
            Event::Push(event) => self
                .app
                .push
                .as_ref()
                .map(|message| message(event))
                .into_iter()
                .collect(),
            #[cfg(feature = "background-jobs")]
            Event::BackgroundJob(result) => self
                .app
                .job
                .as_ref()
                .map(|f| f(result))
                .into_iter()
                .collect(),
            #[cfg(not(target_os = "android"))]
            Event::ActivityToken(token) => self
                .app
                .activity_token
                .as_ref()
                .map(|message| message(token))
                .into_iter()
                .collect(),
            Event::Wake => {
                let mut outcome = None;
                for delivery in self.inbox.try_iter().collect::<Vec<_>>() {
                    let message = match delivery {
                        Delivery::Message(message) => Some(message),
                        #[cfg(feature = "async")]
                        Delivery::Task(id, result) => self.tasks.remove(&id).and(result),
                    };
                    if let Some(message) = message {
                        self.update_one(message, outcome.get_or_insert_default());
                    }
                }
                return outcome;
            }
            Event::Window(metrics) => {
                if self.window.replace(metrics) == Some(metrics) {
                    return None;
                }
                let Some(message) = &self.app.on_window else {
                    return self.window_read.then(Outcome::default);
                };
                vec![message(metrics)]
            }
            Event::DeviceLanguage(tag) => {
                return self
                    .app
                    .translations
                    .set_device_language(&tag)
                    .then(Outcome::default);
            }
        };
        (!messages.is_empty()).then(|| self.update(messages))
    }

    fn update(&mut self, messages: impl IntoIterator<Item = M>) -> Outcome {
        let mut outcome = Outcome::default();
        for message in messages {
            self.update_one(message, &mut outcome);
        }
        outcome
    }

    fn update_one(&mut self, message: M, outcome: &mut Outcome) {
        let mut commands = Commands::new(
            self.sender.clone(),
            std::mem::take(&mut self.app.translations),
        );
        #[cfg(feature = "async")]
        std::mem::swap(&mut self.tasks, &mut commands.tasks);
        (self.app.update)(&mut self.app.state, message, &mut commands);
        #[cfg(feature = "async")]
        std::mem::swap(&mut self.tasks, &mut commands.tasks);
        self.app.translations = commands.translations;
        if commands.focus.is_some() {
            outcome.focus = commands.focus;
        }
        if commands.accessibility_focus.is_some() {
            outcome.accessibility_focus = commands.accessibility_focus;
        }
        if commands.scroll.is_some() {
            outcome.scroll = commands.scroll;
        }
        for Pending { effect, reply } in commands.pending {
            if let EffectKind::WebSocket(operation) = &effect.kind
                && let Some(id) = operation.socket()
            {
                if !self.replies.contains_key(&id.0) {
                    continue;
                }
                if matches!(operation, crate::SocketOperation::Cancel(_)) {
                    self.replies.remove(&id.0);
                    let opened_here = outcome.effects.iter().any(|pending| pending.token == id.0);
                    outcome.effects.retain(|pending| {
                        pending.token != id.0
                            && !matches!(&pending.kind, EffectKind::WebSocket(op) if op.socket() == Some(id))
                    });
                    if opened_here {
                        continue;
                    }
                }
            }
            if let EffectKind::CancelRequest(token) | EffectKind::CancelAuthentication(token) =
                effect.kind
            {
                if self.replies.remove(&token).is_none() {
                    continue;
                }
                if let Some(index) = outcome.effects.iter().position(|e| e.token == token) {
                    outcome.effects.remove(index);
                    continue;
                }
            }
            if let Some(reply) = reply {
                self.replies.insert(effect.token, reply);
            }
            outcome.effects.push(effect);
        }
    }

    fn stream_events(
        &mut self,
        token: Token,
        events: Vec<StreamEvent>,
        reading: bool,
    ) -> Option<Outcome> {
        if events.is_empty() {
            return None;
        }
        let mut outcome = Outcome::default();
        for event in events {
            let Some(Callback::Stream(stream)) = self.replies.get_mut(&token) else {
                break;
            };
            let ended = matches!(event, StreamEvent::Finished | StreamEvent::Failed(_));
            let message = (stream.message)(event);
            if ended {
                self.replies.remove(&token);
            }
            if ended && reading {
                outcome.effects.push(Effect {
                    token: crate::effect::next_token(),
                    kind: EffectKind::CancelRequest(token),
                });
            }
            self.update_one(message, &mut outcome);
        }
        Some(outcome)
    }
}

impl<S: 'static, M: 'static> Program for Running<S, M> {
    fn config(&self) -> Config {
        self.app.config
    }

    fn start(&mut self, language: &str) -> Outcome {
        self.app.translations.set_device_language(language);
        let message = self.app.start.take();
        #[cfg(debug_assertions)]
        let message = message
            .into_iter()
            .chain(self.app.development.restore.take());
        let mut outcome = self.update(message);
        if self.app.purchases.is_some() {
            outcome.effects.insert(
                0,
                Effect {
                    token: crate::effect::next_token(),
                    kind: EffectKind::Store(crate::StoreRequest::Observe),
                },
            );
        }
        if self.app.push.is_some()
            && !outcome
                .effects
                .iter()
                .any(|effect| matches!(effect.kind, EffectKind::RegisterPush { .. }))
        {
            outcome.effects.push(Effect {
                token: crate::effect::next_token(),
                kind: EffectKind::RegisterPush { at_launch: true },
            });
        }
        outcome
    }

    fn view(&mut self) -> Drafts {
        let mut view = View::new();
        view.window = self.window;
        view.strings = self.app.translations.strings();
        (self.app.view)(&self.app.state, &mut view);
        self.window_read = view.window_read.get();
        let (drafts, handlers) = view.finish();
        self.handlers = handlers;
        drafts
    }

    fn bind(&mut self, ids: Vec<NodeId>, tree: &crate::Tree) -> Option<NodeId> {
        #[cfg(debug_assertions)]
        self.app.development.rendered(&self.app.state, tree);
        self.ids = ids;
        self.handlers.iter().rev().find_map(|(index, slot, _)| {
            let id = self.ids[*index];
            (*slot == Slot::Location && crate::location::visible(tree, id)).then_some(id)
        })
    }

    fn handle(&mut self, event: Event) -> Option<Outcome> {
        #[cfg(debug_assertions)]
        if let Event::Input { node, slot, .. } = &event {
            self.app.development.input(*node, *slot);
        }
        self.process(event)
    }
}

/// Lets a test keep looking at the state of a running app.
impl<P: Program> Program for std::rc::Rc<std::cell::RefCell<P>> {
    fn config(&self) -> Config {
        self.borrow().config()
    }

    fn start(&mut self, language: &str) -> Outcome {
        self.borrow_mut().start(language)
    }

    fn view(&mut self) -> Drafts {
        self.borrow_mut().view()
    }

    fn bind(&mut self, ids: Vec<NodeId>, tree: &crate::Tree) -> Option<NodeId> {
        self.borrow_mut().bind(ids, tree)
    }

    fn handle(&mut self, event: Event) -> Option<Outcome> {
        self.borrow_mut().handle(event)
    }
}

impl Event {
    /// Describe a user input.
    #[must_use]
    pub fn input(node: NodeId, slot: Slot, value: Value) -> Self {
        Self::Input { node, slot, value }
    }
}
