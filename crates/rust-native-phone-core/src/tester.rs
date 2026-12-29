use std::{
    cell::{Ref, RefCell},
    fmt,
    rc::Rc,
    sync::Arc,
};

use crate::{
    App, Backend, Config, Effect, EffectKind, Element, Event, Node, NodeId, PushEvent, Reply,
    Runtime, Slot, Token, Tree, Value, app::Running,
};

/// Runs an app without a phone, so `cargo test` can press its buttons.
///
/// Elements are found by what the user would read: a button's title, a field's placeholder,
/// a row's first label, or the accessibility text if there is one. Keys work too.
pub struct Tester<S, M> {
    app: Rc<RefCell<Running<S, M>>>,
    runtime: Runtime<Headless>,
    wakes: std::sync::mpsc::Receiver<()>,
}

impl<S, M> fmt::Debug for Tester<S, M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tester")
            .field("runtime", &self.runtime)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Headless {
    language: RefCell<String>,
    effects: RefCell<Vec<Effect>>,
    focused: RefCell<Option<NodeId>>,
    accessibility_focus: RefCell<Option<NodeId>>,
    scrolled: RefCell<Option<NodeId>>,
}

impl Backend for Headless {
    fn create(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn update(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn set_children(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn remove(&self, _: NodeId) {}
    fn commit(&self, _: &Tree) {}
    fn configure(&self, _: Config) {}
    fn watch_location(&self, _: bool) {}

    fn language(&self) -> String {
        self.language.borrow().clone()
    }

    fn focus(&self, id: NodeId) {
        *self.focused.borrow_mut() = Some(id);
    }

    fn accessibility_focus(&self, id: NodeId) {
        *self.accessibility_focus.borrow_mut() = Some(id);
    }

    fn scroll_to(&self, _: NodeId, child: NodeId) {
        *self.scrolled.borrow_mut() = Some(child);
    }

    fn perform(&self, effect: Effect) {
        if matches!(effect.kind, EffectKind::HideKeyboard) {
            self.focused.take();
        }
        self.effects.borrow_mut().push(effect);
    }
}

impl<S: 'static, M: 'static> Tester<S, M> {
    /// Launch a named debug preview without starting the main app.
    #[cfg(debug_assertions)]
    pub fn preview(app: App<S, M>, name: &str) -> Option<Self> {
        app.development.preview(name).map(Self::new)
    }

    /// Restart with the supplied app, transferring only the explicit debug checkpoint in memory.
    #[cfg(debug_assertions)]
    #[must_use]
    pub fn reload(&self, mut app: App<S, M>) -> Self {
        let previous = self.app.borrow();
        let bytes = previous.app.development.snapshot(&previous.app.state);
        app.development.recover(bytes.as_deref());
        Self::with_device_language(app, &self.runtime.backend().language())
    }

    /// The same redacted view tree that `cargo phone run --inspect` prints.
    #[cfg(debug_assertions)]
    #[must_use]
    pub fn inspect(&self) -> String {
        crate::devtools::inspect(&self.runtime.renderer().tree())
    }

    /// Launch the app.
    pub fn new(app: App<S, M>) -> Self {
        Self::with_device_language(app, "en")
    }

    /// Launch with the given device language, including for the start hook.
    pub fn with_device_language(app: App<S, M>, language: &str) -> Self {
        let (wake, wakes) = std::sync::mpsc::sync_channel(1);
        let app = Rc::new(RefCell::new(Running::new(
            app,
            Arc::new(move || {
                let _ = wake.try_send(());
            }),
        )));
        let backend = Headless {
            language: RefCell::new(language.to_owned()),
            ..Headless::default()
        };
        let runtime = Runtime::new(backend, Box::new(Rc::clone(&app)));
        runtime.start();
        Self {
            app,
            runtime,
            wakes,
        }
    }

    /// Simulate a device language change without restarting the app.
    pub fn set_device_language(&mut self, language: &str) {
        self.runtime.backend().language.replace(language.to_owned());
        self.runtime.remount();
    }

    /// Deliver the first layout or resize the window without restarting the app.
    pub fn resize(&mut self, metrics: crate::WindowMetrics) {
        self.runtime.send(Event::Window(metrics));
    }

    /// Whether the current view describes a side-by-side split.
    pub fn is_split(&self) -> bool {
        self.find(|node, _, _| matches!(node.element, Element::Split))
            .is_some()
    }

    /// Look at the app's state.
    pub fn state(&self) -> Ref<'_, S> {
        Ref::map(self.app.borrow(), |app| &app.app.state)
    }

    /// Whether any element shows exactly this text.
    pub fn shows(&self, text: &str) -> bool {
        self.find(|_, tree, id| own_text(tree, id).contains(&text))
            .is_some()
    }

    /// Inspect a screen's bar setting by key or title, including screens lower in the stack.
    pub fn navigation_bar_hidden(&self, name: &str) -> Option<bool> {
        let id = self.find(|node, _, _| {
            matches!(&node.element, Element::Screen(screen) if node.key == name || screen.title == name)
        })?;
        Some(self.runtime.renderer().tree().navigation_bar_hidden(id))
    }

    /// Inspect a map's current coordinates, lines and camera by its key.
    pub fn map(&self, key: &str) -> Option<crate::Map> {
        let tree = self.runtime.renderer().tree();
        match &tree.get(tree.find_key(key)?)?.element {
            Element::Map(map) => Some((**map).clone()),
            _ => None,
        }
    }

    /// Inspect an audio or video player without opening the source.
    #[cfg(feature = "media")]
    pub fn media(&self, key: &str) -> Option<crate::Media> {
        let tree = self.runtime.renderer().tree();
        match &tree.get(tree.find_key(key)?)?.element {
            Element::Media(media) => Some(media.clone()),
            _ => None,
        }
    }

    /// Deliver a native playback snapshot to the keyed player.
    ///
    /// # Panics
    /// If no such player is present.
    #[cfg(feature = "media")]
    pub fn media_event(&mut self, key: &str, event: crate::MediaEvent) {
        self.input(key, Slot::Media, Value::Media(event));
    }

    /// Whether a screen is currently listening for positions.
    pub fn is_watching_location(&self) -> bool {
        self.runtime.is_watching_location()
    }

    /// Simulate a position or error for the active watch. One-time requests use `reply`.
    pub fn location(&mut self, result: Result<crate::Coordinate, crate::LocationError>) {
        self.runtime.location(result);
    }

    /// Send a position with accuracy to the active foreground watch.
    pub fn location_fix(&mut self, result: Result<crate::LocationFix, crate::LocationError>) {
        self.runtime.location_fix(result);
    }

    /// Inspect a view's motion settings by key or name, without waiting for a display frame.
    /// Returns `None` for a missing view or one with no motion settings.
    pub fn motion(&self, name: &str) -> Option<crate::Motion> {
        let id = self.find(|node, tree, id| {
            node.common.motion.is_some() && (node.key == name || names(tree, id).contains(&name))
        })?;
        self.runtime
            .renderer()
            .tree()
            .get(id)?
            .common
            .motion
            .as_deref()
            .copied()
    }

    /// Press a button, bar action or row.
    ///
    /// # Panics
    ///
    /// If there is no such element, or it can't be pressed right now.
    #[track_caller]
    pub fn tap(&mut self, name: &str) {
        self.input(name, Slot::Press, Value::None);
    }

    /// Recognize a double tap without first sending a single tap.
    #[track_caller]
    pub fn double_tap(&mut self, name: &str) {
        self.input(name, Slot::DoubleTap, Value::None);
    }

    /// Send one pinch sample, including cancellation.
    #[track_caller]
    pub fn pinch(&mut self, name: &str, sample: crate::Gesture) {
        self.input(name, Slot::Pinch, Value::Gesture(sample));
    }

    /// Send one rotation sample, in radians.
    #[track_caller]
    pub fn rotate(&mut self, name: &str, sample: crate::Gesture) {
        self.input(name, Slot::Rotation, Value::Gesture(sample));
    }

    /// Swipe a surface rather than choosing an action behind a row.
    #[track_caller]
    pub fn swipe_direction(&mut self, name: &str, direction: crate::SwipeDirection) {
        self.input(name, Slot::DirectionalSwipe, Value::Direction(direction));
    }

    /// Drag between named surfaces or list rows. Returns false for a rejected drop.
    pub fn drag_and_drop(&mut self, source: &str, target: &str) -> bool {
        let lookup = |name| {
            self.find(|node, tree, id| {
                (matches!(node.element, Element::ListRow(_)) || node.element.gestures().is_some())
                    && (node.key == name || names(tree, id).contains(&name))
            })
        };
        let (Some(source), Some(target)) = (lookup(source), lookup(target)) else {
            return false;
        };
        let event = {
            let tree = self.runtime.renderer().tree();
            let item = tree.get(source).and_then(|node| node.element.drag_item());
            tree.drop_event(source, target, item)
        };
        if let Some(event) = event {
            self.runtime.send(event);
            true
        } else {
            false
        }
    }

    /// Inspect a rendered element's properties by its key.
    pub fn node(&self, key: &str) -> Option<Ref<'_, Node>> {
        let tree = self.runtime.renderer().tree();
        let id = tree.find_key(key)?;
        Ref::filter_map(tree, |tree| tree.get(id)).ok()
    }

    /// Follow a rich label's link by its visible words.
    #[track_caller]
    pub fn tap_link(&mut self, text: &str) {
        let link = |node: &Node| match &node.element {
            Element::RichLabel(label) => label
                .spans
                .iter()
                .find_map(|span| span.link.filter(|_| span.text == text)),
            _ => None,
        };
        let id = self
            .find(|node, _, _| link(node).is_some())
            .unwrap_or_else(|| panic!("no inline link called {text:?}"));
        let index = self
            .runtime
            .renderer()
            .tree()
            .get(id)
            .and_then(link)
            .expect("found a link");
        self.runtime
            .send(Event::input(id, Slot::TextLink, Value::Index(index)));
    }

    /// Hold down a row or stack.
    ///
    /// # Panics
    ///
    /// If there is no such element, or it doesn't listen for long presses.
    #[track_caller]
    pub fn long_press(&mut self, name: &str) {
        self.input(name, Slot::LongPress, Value::None);
    }

    /// Choose a command by title from a button or a long-press menu.
    ///
    /// # Panics
    /// If the element or command isn't available.
    #[track_caller]
    pub fn choose_menu(&mut self, name: &str, command: &str) {
        self.input(name, Slot::Menu, Value::Text(command.to_owned()));
    }

    /// Inspect additional accessibility properties by key or name. Use keys for hidden views.
    pub fn semantics(&self, name: &str) -> Option<crate::Accessibility> {
        let id = self.find(|node, tree, id| {
            node.common
                .semantics
                .as_ref()
                .is_some_and(|s| node.key == name || (!s.hidden && names(tree, id).contains(&name)))
        })?;
        self.runtime
            .renderer()
            .tree()
            .get(id)?
            .common
            .semantics
            .as_deref()
            .cloned()
    }

    /// Invoke a named custom action by element key or accessible name.
    ///
    /// # Panics
    /// If the element or action isn't available to the screen reader.
    #[track_caller]
    pub fn accessibility_action(&mut self, name: &str, title: &str) {
        let id = self
            .find(|node, tree, id| {
                tree.accepts_action(id, title)
                    && (node.key == name || names(tree, id).contains(&name))
            })
            .unwrap_or_else(|| panic!("no accessibility action {title:?} on {name:?}"));
        self.runtime.send(Event::input(
            id,
            Slot::AccessibilityAction,
            Value::Text(title.to_owned()),
        ));
    }

    /// Replace the text in a field.
    ///
    /// # Panics
    ///
    /// If there is no such field.
    #[track_caller]
    pub fn type_text(&mut self, name: &str, text: &str) {
        self.input(name, Slot::Change, Value::Text(text.to_owned()));
    }

    /// Press Return in a field.
    ///
    /// # Panics
    ///
    /// If there is no such field, or it doesn't listen for Return.
    #[track_caller]
    pub fn submit(&mut self, name: &str) {
        self.input(name, Slot::Submit, Value::None);
    }

    /// Flip a switch.
    ///
    /// # Panics
    ///
    /// If there is no such switch.
    #[track_caller]
    pub fn set_toggle(&mut self, name: &str, on: bool) {
        self.input(name, Slot::Change, Value::Bool(on));
    }

    /// Choose the option at a position in a picker.
    ///
    /// # Panics
    ///
    /// If there is no such picker.
    #[track_caller]
    pub fn pick(&mut self, name: &str, index: usize) {
        self.input(name, Slot::Change, Value::Index(index));
    }

    /// Pick a day, clamped to the calendar's bounds.
    ///
    /// # Panics
    /// If there is no such date picker.
    #[track_caller]
    pub fn pick_date(&mut self, name: &str, date: crate::Date) {
        self.input(name, Slot::Change, Value::Date(date));
    }

    /// Pick hours and minutes.
    ///
    /// # Panics
    /// If there is no such time picker.
    #[track_caller]
    pub fn pick_time(&mut self, name: &str, time: crate::Time) {
        self.input(name, Slot::Change, Value::Time(time));
    }

    /// Pick both parts of a combined calendar and clock.
    ///
    /// # Panics
    /// If there is no such combined picker.
    #[track_caller]
    pub fn pick_date_time(&mut self, name: &str, value: crate::DateTime) {
        self.input(name, Slot::Change, Value::DateTime(value));
    }

    /// Press the action at a position behind a row.
    ///
    /// # Panics
    ///
    /// If there is no such row or action.
    #[track_caller]
    pub fn swipe(&mut self, row: &str, action: u8) {
        self.input(row, Slot::Swipe(action), Value::None);
    }

    /// Switch to the tab at a position.
    ///
    /// # Panics
    ///
    /// If the app has no tabs.
    #[track_caller]
    pub fn select_tab(&mut self, index: usize) {
        let tabs = self
            .find(|node, _, _| matches!(node.element, Element::Tabs(_)))
            .expect("the app has tabs");
        self.runtime
            .send(Event::input(tabs, Slot::Change, Value::Index(index)));
    }

    /// Leave the top screen, as the back gesture does. A full-screen cover blocks
    /// the back gesture on the screen behind it.
    ///
    /// # Panics
    ///
    /// If only the first screen is showing.
    #[track_caller]
    pub fn go_back(&mut self) {
        let navigation = self.find(|node, tree, id| {
            matches!(node.element, Element::Navigation(_))
                && screens(node, tree) > 1
                && crate::location::visible(tree, id)
        });
        if navigation.is_none() && self.cover().is_some() {
            return;
        }
        let navigation = navigation.expect("there is a screen to go back from");
        self.runtime
            .send(Event::input(navigation, Slot::Back, Value::None));
    }

    /// Deliver a push event just as the platform would, including taps at launch.
    pub fn push_event(&mut self, event: PushEvent) {
        self.runtime.send(Event::Push(event));
    }

    /// Send a synthetic position, geofence transition or background service event.
    pub fn background_location_event(&mut self, event: crate::BackgroundLocationEvent) {
        self.runtime.send(Event::BackgroundLocation(event));
    }

    /// Open the app through a link.
    pub fn open_link(&mut self, link: &str) {
        self.runtime.send(Event::Link(link.to_owned()));
    }

    /// Simulate an HTTPS handoff. Returns whether a rule accepted the link.
    /// This tests dispatch, not OS verification of the website.
    pub fn open_https_link(&mut self, link: &str, rules: &[crate::HttpsLink<'_>]) -> bool {
        let Some(event) = Event::matched_link(link.to_owned(), rules.iter().copied()) else {
            return false;
        };
        self.runtime.send(event);
        true
    }

    /// Inspect how a keyed child is placed in its layers.
    pub fn layer(&self, key: &str) -> Option<crate::Layer> {
        let id = self.find(|node, tree, _| {
            node.key == key
                && tree
                    .get(node.parent)
                    .is_some_and(|parent| matches!(parent.element, Element::Layers(_)))
        })?;
        Some(self.runtime.renderer().tree().get(id)?.common.layer)
    }

    /// Tap an in-page sheet's handle to cycle to its next height.
    ///
    /// # Panics
    ///
    /// If there is no such sheet.
    #[track_caller]
    pub fn tap_sheet_handle(&mut self, key: &str) {
        let next = {
            let node = self.node(key).expect("a sheet has the requested key");
            let Element::DragSheet(sheet) = &node.element else {
                panic!("{key:?} is not a draggable sheet");
            };
            (sheet.selected + 1) % sheet.heights.len()
        };
        self.drag_sheet(key, next);
    }

    /// Move an in-page sheet to a height by index.
    ///
    /// # Panics
    ///
    /// If there is no such sheet or the index is outside its heights.
    #[track_caller]
    pub fn drag_sheet(&mut self, key: &str, index: usize) {
        let id = self
            .find(|node, _, _| {
                node.key == key
                    && matches!(&node.element, Element::DragSheet(s) if index < s.heights.len())
            })
            .expect("a draggable sheet has the requested height");
        self.runtime
            .send(Event::input(id, Slot::Change, Value::Index(index)));
    }

    /// Send an event from an app-provided native view.
    ///
    /// # Panics
    ///
    /// If there is no such native view listening for events.
    #[track_caller]
    pub fn native_event(&mut self, name: &str, value: &str) {
        self.input(name, Slot::NativeEvent, Value::Text(value.to_owned()));
    }

    /// The opening height of the frontmost sheet, or `None` for a full-screen cover
    /// or when nothing is presented.
    pub fn sheet_detent(&self) -> Option<crate::Detent> {
        let (_, sheet) = self.presentation()?;
        (!sheet.full_screen).then_some(sheet.detent)
    }

    /// The modal sheet's stops in order, excluding full-screen covers.
    pub fn sheet_detents(&self) -> Option<Vec<crate::Detent>> {
        let (_, sheet) = self.presentation()?;
        (!sheet.full_screen).then(|| {
            std::iter::once(sheet.detent)
                .chain(sheet.expanded)
                .collect()
        })
    }

    /// Drag the sheet away. A full-screen cover stays on screen.
    ///
    /// # Panics
    ///
    /// If no sheet is showing.
    #[track_caller]
    pub fn dismiss_sheet(&mut self) {
        let (id, sheet) = self.presentation().expect("a sheet is showing");
        if sheet.full_screen {
            return;
        }
        self.runtime
            .send(Event::input(id, Slot::Dismiss, Value::None));
    }

    /// The key of the field or search screen with the keyboard, or an empty string if unkeyed.
    pub fn focused(&self) -> Option<String> {
        let id = (*self.runtime.backend().focused.borrow())?;
        Some(self.runtime.renderer().tree().get(id)?.key.clone())
    }

    /// Last requested screen reader focus, if the element is still accessible.
    pub fn accessibility_focused(&self) -> Option<String> {
        let id = (*self.runtime.backend().accessibility_focus.borrow())?;
        let tree = self.runtime.renderer().tree();
        tree.get(id)
            .filter(|_| tree.accessibility_target(id))
            .map(|node| node.key.clone())
    }

    /// Deliver an iOS Live Activity token, including a rotation or a token from before launch.
    #[cfg(not(target_os = "android"))]
    pub fn activity_token(&mut self, token: crate::ActivityToken) {
        self.runtime.send(Event::ActivityToken(token));
    }

    /// The key last revealed by [`Commands::scroll_to`](crate::Commands::scroll_to).
    pub fn scrolled_to(&self) -> Option<String> {
        let id = (*self.runtime.backend().scrolled.borrow())?;
        Some(self.runtime.renderer().tree().get(id)?.key.clone())
    }

    /// Number of columns in a keyed grid.
    pub fn grid_columns(&self, key: &str) -> Option<u8> {
        let tree = self.runtime.renderer().tree();
        match tree.get(tree.find_key(key)?)?.element {
            Element::Grid(grid) => Some(grid.columns),
            _ => None,
        }
    }

    /// Start dragging a scroll view or list, dismissing the keyboard if requested.
    ///
    /// # Panics
    /// If the key doesn't name a scrolling element.
    #[track_caller]
    pub fn drag(&mut self, key: &str) {
        let tree = self.runtime.renderer().tree();
        let element = tree
            .find_key(key)
            .and_then(|id| tree.get(id))
            .map(|n| &n.element);
        let dismiss = match element {
            Some(Element::Scroll(stack) | Element::HorizontalScroll(stack)) => {
                stack.dismiss_keyboard_on_drag
            }
            Some(Element::List(list)) => list.dismiss_keyboard_on_drag,
            _ => panic!("no scroll view or list with key {key:?}"),
        };
        if dismiss {
            self.runtime.backend().focused.take();
        }
    }

    /// Take the effects requested since the last call.
    pub fn take_effects(&mut self) -> Vec<EffectKind> {
        self.runtime
            .backend()
            .effects
            .take()
            .into_iter()
            .map(|effect| effect.kind)
            .collect()
    }

    /// Answer the oldest outstanding effect. A stream accepts a [`Reply::Response`] with
    /// empty body, any number of [`Reply::Chunk`]s, then [`Reply::Done`] or an error response.
    /// Socket and job replies are matched independently of other outstanding effects.
    ///
    /// # Panics
    ///
    /// If nothing was requested.
    #[track_caller]
    pub fn reply(&mut self, reply: Reply) {
        let token = self.next_token(&reply).expect("an effect was requested");
        self.runtime.send(Event::Reply { token, reply });
    }

    /// Take requests (including line streams) sent since the last call, to answer them in
    /// any order with [`answer`](Self::answer). Leaves other effects alone.
    pub fn take_requests(&mut self) -> Vec<Effect> {
        let mut effects = self.runtime.backend().effects.borrow_mut();
        effects
            .extract_if(.., |effect| {
                matches!(
                    effect.kind,
                    EffectKind::Fetch(_) | EffectKind::StreamLines(_)
                )
            })
            .collect()
    }

    /// Take sign-in requests, including credential checks, to inspect and [`answer`](Self::answer)
    /// individually. For browser flows, copy the generated state into the simulated redirect.
    pub fn take_sign_ins(&mut self) -> Vec<Effect> {
        self.runtime
            .backend()
            .effects
            .borrow_mut()
            .extract_if(.., |effect| matches!(effect.kind, EffectKind::SignIn(_)))
            .collect()
    }

    /// Take availability checks and authentication prompts to inspect and answer individually.
    pub fn take_authentications(&mut self) -> Vec<Effect> {
        self.runtime
            .backend()
            .effects
            .borrow_mut()
            .extract_if(.., |effect| {
                matches!(
                    effect.kind,
                    EffectKind::AuthenticationAvailability(_) | EffectKind::Authenticate { .. }
                )
            })
            .collect()
    }

    /// Take document requests to inspect and [`answer`](Self::answer) individually.
    pub fn take_document_requests(&mut self) -> Vec<Effect> {
        self.runtime
            .backend()
            .effects
            .borrow_mut()
            .extract_if(.., |effect| {
                matches!(
                    effect.kind,
                    EffectKind::PickDocuments(_) | EffectKind::ExportDocument(_)
                )
            })
            .collect()
    }

    /// Take radio effects. Use `answer` repeatedly on a connect effect until a terminal error.
    pub fn take_radio_requests(&mut self) -> Vec<Effect> {
        self.runtime
            .backend()
            .effects
            .borrow_mut()
            .extract_if(.., |effect| matches!(effect.kind, EffectKind::Radio(_)))
            .collect()
    }

    /// Deliver a store update independently of any pending checkout.
    pub fn purchase_update(&mut self, result: Result<Vec<crate::Purchase>, crate::StoreError>) {
        self.runtime.send(Event::PurchaseUpdate(result));
    }

    /// Take store commands to answer individually. Leaves the launch observer alone.
    pub fn take_store_requests(&mut self) -> Vec<Effect> {
        self.runtime
            .backend()
            .effects
            .borrow_mut()
            .extract_if(.., |effect| {
                matches!(effect.kind, EffectKind::Store(_)) && effect.kind.has_reply()
            })
            .collect()
    }

    /// Answer a specific effect taken from the tester, ignoring cancelled or completed ones.
    pub fn answer(&mut self, request: &Effect, reply: Reply) {
        let token = request.token;
        self.runtime.send(Event::Reply { token, reply });
    }

    /// Handle messages that other threads have sent so far.
    pub fn receive(&mut self) {
        let _ = self.wakes.try_recv();
        self.runtime.send(Event::Wake);
    }

    /// Wait for a worker to wake the app, then deliver queued messages.
    /// Returns false on timeout. A wake can race with cancellation.
    pub fn wait_for_wake(&mut self, timeout: std::time::Duration) -> bool {
        if self.wakes.recv_timeout(timeout).is_err() {
            return false;
        }
        self.receive();
        true
    }

    /// Take WebSocket connections for interleaved [`answer`](Self::answer) calls.
    pub fn take_sockets(&mut self) -> Vec<Effect> {
        self.runtime
            .backend()
            .effects
            .borrow_mut()
            .extract_if(.., |effect| {
                matches!(
                    effect.kind,
                    EffectKind::WebSocket(crate::SocketOperation::Open(_))
                )
            })
            .collect()
    }

    /// Deliver an OS job's final result, separately from scheduling it.
    #[cfg(feature = "background-jobs")]
    pub fn background_job(&mut self, result: Result<(), crate::JobError>) {
        self.runtime.send(Event::BackgroundJob(result));
    }

    fn next_token(&self, reply: &Reply) -> Option<Token> {
        let mut effects = self.runtime.backend().effects.borrow_mut();
        let next = effects.iter().position(|effect| {
            if matches!(effect.kind, EffectKind::WebSocket(_))
                != matches!(reply, Reply::WebSocket(_))
            {
                return false;
            }
            #[cfg(feature = "background-jobs")]
            if matches!(
                effect.kind,
                EffectKind::ScheduleJob(_) | EffectKind::CancelJob
            ) != matches!(reply, Reply::Job(_))
            {
                return false;
            }
            if let EffectKind::Radio(request) = &effect.kind {
                if !request.accepts(reply) {
                    return false;
                }
            } else if matches!(reply, Reply::Radio(_)) {
                return false;
            }
            effect.kind.has_reply() && self.app.borrow().awaiting(effect.token)
        })?;
        if matches!(reply, Reply::Radio(Ok(crate::RadioReply::Bluetooth(_)))) {
            return Some(effects[next].token);
        }
        if matches!(effects[next].kind, EffectKind::StreamLines(_))
            && matches!(reply, Reply::Response(Ok(_)) | Reply::Chunk(_))
            || matches!(effects[next].kind, EffectKind::WebSocket(_))
                && matches!(reply, Reply::WebSocket(event) if !event.terminal())
        {
            return Some(effects[next].token);
        }
        Some(effects.remove(next).token)
    }

    #[track_caller]
    fn input(&mut self, name: &str, slot: Slot, value: Value) {
        let found = self.find(|node, tree, id| {
            accepts(&node.element, slot, &value)
                && (node.key == name || names(tree, id).contains(&name))
        });
        let Some(id) = found else {
            panic!("nothing called {name:?} accepts {slot:?} right now");
        };
        if slot == Slot::Change && matches!(value, Value::Text(_)) {
            self.runtime.backend().focus(id);
        }
        self.runtime.send(Event::input(id, slot, value));
    }

    fn presentation(&self) -> Option<(NodeId, crate::Sheet)> {
        let id = self.find_in(Tree::ROOT, |node, _, _| {
            matches!(node.element, Element::Sheet(_))
        })?;
        match self.runtime.renderer().tree().get(id)?.element {
            Element::Sheet(sheet) => Some((id, sheet)),
            _ => None,
        }
    }

    fn cover(&self) -> Option<NodeId> {
        let (id, sheet) = self.presentation()?;
        sheet.full_screen.then_some(id)
    }

    fn find(&self, matches: impl Fn(&Node, &Tree, NodeId) -> bool) -> Option<NodeId> {
        self.find_in(self.cover().unwrap_or(Tree::ROOT), matches)
    }

    fn find_in(
        &self,
        root: NodeId,
        matches: impl Fn(&Node, &Tree, NodeId) -> bool,
    ) -> Option<NodeId> {
        fn search(
            tree: &Tree,
            id: NodeId,
            matches: &impl Fn(&Node, &Tree, NodeId) -> bool,
        ) -> Option<NodeId> {
            let node = tree.get(id)?;
            if matches!(node.element, Element::Action(_)) && tree.navigation_bar_hidden(node.parent)
            {
                return None;
            }
            let inside = node
                .children
                .iter()
                .rev()
                .find_map(|child| search(tree, *child, matches));
            inside.or_else(|| matches(node, tree, id).then_some(id))
        }
        search(&self.runtime.renderer().tree(), root, &matches)
    }
}

fn screens(node: &Node, tree: &Tree) -> usize {
    node.children
        .iter()
        .filter_map(|id| tree.get(*id))
        .filter(|child| matches!(child.element, Element::Screen(_)))
        .count()
}

fn accepts(element: &Element, slot: Slot, value: &Value) -> bool {
    match (element, slot) {
        (_, Slot::DoubleTap) => element.gestures().is_some_and(|g| g.double_tap),
        (_, Slot::Pinch) => element.gestures().is_some_and(|g| g.pinch),
        (_, Slot::Rotation) => element.gestures().is_some_and(|g| g.rotation),
        (_, Slot::DirectionalSwipe) => element.gestures().is_some_and(|g| g.swipe),
        (Element::Button(button), Slot::Press) => button.enabled && !button.menu_on_press,
        #[cfg(not(target_os = "android"))]
        (Element::AppleSignInButton(_), Slot::Press) => true,
        (Element::Native(view), Slot::NativeEvent) => view.listens,
        #[cfg(feature = "media")]
        (Element::Media(_), Slot::Media) => true,
        (Element::Action(action), Slot::Press) => action.enabled,
        (Element::ListRow(row), Slot::Press) => row.tappable,
        (Element::ListRow(row), Slot::LongPress) => row.holdable && row.menu.is_empty(),
        (
            Element::Column(stack)
            | Element::Row(stack)
            | Element::Scroll(stack)
            | Element::HorizontalScroll(stack),
            Slot::LongPress,
        ) => stack.holdable && stack.menu.is_empty(),
        (
            Element::Column(stack)
            | Element::Row(stack)
            | Element::Scroll(stack)
            | Element::HorizontalScroll(stack),
            Slot::Press,
        ) => stack.tappable,
        (Element::ListRow(row), Slot::Swipe(index)) => usize::from(index) < row.swipes.len(),
        (Element::TextField(field), Slot::Submit) => field.enabled && field.submits,
        (_, Slot::Change) => match (element, value) {
            (Element::TextField(field), Value::Text(_)) => field.enabled,
            (Element::Screen(screen), Value::Text(_)) => screen.search.is_some(),
            (Element::Toggle(toggle), Value::Bool(_)) => toggle.enabled,
            (Element::DatePicker(picker), Value::Date(_)) => picker.time.is_none(),
            (Element::DatePicker(picker), Value::DateTime(_)) => picker.time.is_some(),
            (Element::TextArea(_), Value::Text(_))
            | (Element::Slider(_), Value::Number(_))
            | (Element::Picker(_), Value::Index(_))
            | (Element::TimePicker(_), Value::Time(_)) => true,
            _ => false,
        },
        (_, Slot::Menu) => {
            let Value::Text(title) = value else {
                return false;
            };
            match element {
                Element::Button(button) => button.enabled && button.menu.contains(title),
                Element::ListRow(row) => row.menu.contains(title),
                Element::Row(stack)
                | Element::Column(stack)
                | Element::Scroll(stack)
                | Element::HorizontalScroll(stack) => stack.menu.contains(title),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Text the element itself shows.
fn own_text(tree: &Tree, id: NodeId) -> Vec<&str> {
    let Some(node) = tree.get(id) else {
        return Vec::new();
    };
    match &node.element {
        Element::Label(label) => vec![&label.text],
        Element::RichLabel(label) => std::iter::once(label.text.as_str())
            .chain(label.spans.iter().map(|span| span.text.as_str()))
            .collect(),
        Element::Button(button) => vec![&button.title],
        #[cfg(not(target_os = "android"))]
        Element::AppleSignInButton(_) => vec!["Sign in with Apple"],
        Element::Action(action) => vec![&action.title],
        Element::Toggle(toggle) => vec![&toggle.title],
        Element::Picker(picker) => vec![&picker.title],
        Element::DatePicker(picker) => vec![&picker.title],
        Element::TimePicker(picker) => vec![&picker.title],
        Element::Screen(_) if tree.navigation_bar_hidden(id) => Vec::new(),
        Element::Screen(screen) => match &screen.search {
            None => vec![&screen.title],
            Some(search) => vec![&screen.title, &search.placeholder, &search.text],
        },
        Element::Tab(tab) => vec![&tab.title],
        Element::Section(section) => vec![&section.header, &section.footer],
        Element::TextField(field) => vec![&field.text, &field.placeholder],
        Element::TextArea(area) => vec![&area.text, &area.placeholder],
        _ => Vec::new(),
    }
}

/// What a user would call the element.
fn names(tree: &Tree, id: NodeId) -> Vec<&str> {
    let Some(node) = tree.get(id) else {
        return Vec::new();
    };
    if let Some(text) = &node.common.accessibility {
        return vec![text];
    }
    match &node.element {
        Element::TextField(field) => vec![&field.placeholder],
        Element::TextArea(area) => vec![&area.placeholder],
        Element::ListRow(_)
        | Element::Column(_)
        | Element::Row(_)
        | Element::Scroll(_)
        | Element::HorizontalScroll(_) => first_label(tree, node).into_iter().collect(),
        _ => own_text(tree, id),
    }
}

fn first_label<'tree>(tree: &'tree Tree, node: &Node) -> Option<&'tree str> {
    node.children.iter().find_map(|id| {
        let child = tree.get(*id)?;
        match &child.element {
            Element::Label(label) => Some(label.text.as_str()),
            Element::RichLabel(label) => Some(label.text.as_str()),
            _ => first_label(tree, child),
        }
    })
}

#[cfg(test)]
mod location_tests {
    use super::*;
    use crate::{Coordinate, Lifecycle};

    #[test]
    fn background_sessions_are_independent_of_foreground_watch_lifetime() {
        use crate::BackgroundLocationEvent as Update;
        let mut app = Tester::new(
            App::new(
                Vec::new(),
                |_, v| v.watch_location(|_| Update::Stopped),
                |events, event, _| events.push(event),
            )
            .on_background_location(|event| event),
        );
        let point = Coordinate::new(50.0, 1.0);
        app.runtime.send(Event::Lifecycle(Lifecycle::Background));
        app.location(Ok(point));
        app.background_location_event(Update::Position(point));
        app.background_location_event(Update::Entered("Garden".into()));
        app.runtime.send(Event::Lifecycle(Lifecycle::Foreground));
        assert!(app.is_watching_location());
        assert_eq!(
            *app.state(),
            [Update::Position(point), Update::Entered("Garden".into())]
        );
    }

    #[test]
    fn a_watch_pauses_without_an_app_lifecycle_handler() {
        let mut app = Tester::new(App::new(
            0,
            |_, v| v.watch_location(|_| ()),
            |count, (), _| *count += 1,
        ));
        let position = Ok(Coordinate::new(50.0, 1.0));
        app.runtime.send(Event::Lifecycle(Lifecycle::Background));
        assert!(!app.is_watching_location());
        app.location(position);
        assert_eq!(*app.state(), 0);
        app.runtime.send(Event::Lifecycle(Lifecycle::Foreground));
        app.location(position);
        assert_eq!(*app.state(), 1);
    }
}
