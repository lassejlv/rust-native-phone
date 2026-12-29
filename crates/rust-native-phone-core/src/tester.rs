use std::{
    cell::{Ref, RefCell},
    fmt,
    rc::Rc,
    sync::Arc,
};

use crate::{
    App, Backend, Config, Effect, EffectKind, Element, Event, Node, NodeId, Reply, Runtime, Slot,
    Token, Tree, Value, app::Running,
};

/// Runs an app without a phone, so `cargo test` can press its buttons.
///
/// Elements are found by what the user would read: a button's title, a field's placeholder,
/// a row's first label, or the accessibility text if there is one. Keys work too.
pub struct Tester<S, M> {
    app: Rc<RefCell<Running<S, M>>>,
    runtime: Runtime<Headless>,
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
    effects: RefCell<Vec<Effect>>,
    focused: RefCell<Option<NodeId>>,
    scrolled: RefCell<Option<NodeId>>,
}

impl Backend for Headless {
    fn create(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn update(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn set_children(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn remove(&self, _: NodeId) {}
    fn commit(&self, _: &Tree) {}
    fn configure(&self, _: Config) {}

    fn focus(&self, id: NodeId) {
        *self.focused.borrow_mut() = Some(id);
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
    /// Launch the app.
    pub fn new(app: App<S, M>) -> Self {
        let app = Rc::new(RefCell::new(Running::new(app, Arc::new(|| {}))));
        let runtime = Runtime::new(Headless::default(), Box::new(Rc::clone(&app)));
        runtime.start();
        Self { app, runtime }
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

    /// Press a button, bar action or row.
    ///
    /// # Panics
    ///
    /// If there is no such element, or it can't be pressed right now.
    #[track_caller]
    pub fn tap(&mut self, name: &str) {
        self.input(name, Slot::Press, Value::None);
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

    /// Leave the top screen, as the back gesture does.
    ///
    /// # Panics
    ///
    /// If only the first screen is showing.
    #[track_caller]
    pub fn go_back(&mut self) {
        let navigation = self
            .find(|node, tree, _| {
                matches!(node.element, Element::Navigation(_)) && screens(node, tree) > 1
            })
            .expect("there is a screen to go back from");
        self.runtime
            .send(Event::input(navigation, Slot::Back, Value::None));
    }

    /// Open the app through a link.
    pub fn open_link(&mut self, link: &str) {
        self.runtime.send(Event::Link(link.to_owned()));
    }

    /// Drag the sheet away.
    ///
    /// # Panics
    ///
    /// If no sheet is showing.
    #[track_caller]
    pub fn dismiss_sheet(&mut self) {
        let sheet = self
            .find(|node, _, _| matches!(node.element, Element::Sheet(_)))
            .expect("a sheet is showing");
        self.runtime
            .send(Event::input(sheet, Slot::Dismiss, Value::None));
    }

    /// The key of the field or search screen with the keyboard, or an empty string if unkeyed.
    pub fn focused(&self) -> Option<String> {
        let id = (*self.runtime.backend().focused.borrow())?;
        Some(self.runtime.renderer().tree().get(id)?.key.clone())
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

    /// Answer the oldest requested effect.
    ///
    /// # Panics
    ///
    /// If nothing was requested.
    #[track_caller]
    pub fn reply(&mut self, reply: Reply) {
        let token = self.next_token().expect("an effect was requested");
        self.runtime.send(Event::Reply { token, reply });
    }

    /// Take the requests sent since the last call, to answer them in any order with
    /// [`answer`](Self::answer). Leaves other effects alone.
    pub fn take_requests(&mut self) -> Vec<Effect> {
        let mut effects = self.runtime.backend().effects.borrow_mut();
        effects
            .extract_if(.., |effect| matches!(effect.kind, EffectKind::Fetch(_)))
            .collect()
    }

    /// Answer one of the [requests](Self::take_requests).
    pub fn answer(&mut self, request: &Effect, reply: Reply) {
        let token = request.token;
        self.runtime.send(Event::Reply { token, reply });
    }

    /// Handle messages that other threads have sent so far.
    pub fn receive(&mut self) {
        self.runtime.send(Event::Wake);
    }

    fn next_token(&self) -> Option<Token> {
        let mut effects = self.runtime.backend().effects.borrow_mut();
        let next = effects.iter().position(|effect| effect.kind.has_reply())?;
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

    fn find(&self, matches: impl Fn(&Node, &Tree, NodeId) -> bool) -> Option<NodeId> {
        fn search(
            tree: &Tree,
            id: NodeId,
            matches: &impl Fn(&Node, &Tree, NodeId) -> bool,
        ) -> Option<NodeId> {
            let node = tree.get(id)?;
            let inside = node
                .children
                .iter()
                .rev()
                .find_map(|child| search(tree, *child, matches));
            inside.or_else(|| matches(node, tree, id).then_some(id))
        }
        search(&self.runtime.renderer().tree(), Tree::ROOT, &matches)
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
        (Element::Button(button), Slot::Press) => button.enabled && !button.menu_on_press,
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
        Element::Button(button) => vec![&button.title],
        Element::Action(action) => vec![&action.title],
        Element::Toggle(toggle) => vec![&toggle.title],
        Element::Picker(picker) => vec![&picker.title],
        Element::DatePicker(picker) => vec![&picker.title],
        Element::TimePicker(picker) => vec![&picker.title],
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
            _ => first_label(tree, child),
        }
    })
}
