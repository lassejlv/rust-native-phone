use std::{fmt, marker::PhantomData, ops::RangeInclusive};

pub(crate) mod accessibility;
pub(crate) mod adaptive;
mod calendar;
pub(crate) mod gestures;
pub(crate) mod layers;
pub(crate) mod map;
mod menus;
mod scrolling;
pub use calendar::{CalendarOptions, DatePickerStyle, DateTime, Time, TimePicker};
pub use menus::Search;
pub use scrolling::Grid;

use crate::{
    Action, ActionSide, Align, Button, ButtonStyle, Color, Common, Date, DatePicker, Detent,
    Divider, Element, Fit, Icon, IconView, Image, ImageSource, Insets, Keyboard, Label, List,
    NativeView, Navigation, Picker, PickerStyle, Progress, Query, Role, Route, Router, Row, Screen,
    Section, Sheet, Slider, Spacer, Stack, Strings, SwipeAction, Tab, Tabs, TextAlign, TextArea,
    TextField, TextStyle, Toggle, Weight,
    element::{Props, Root},
    tree::Draft,
};
use crate::{Animation, Motion, Pressed};

/// Which of an element's events happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// A button, row or bar action was pressed.
    Press,
    /// A row or stack was held down.
    LongPress,
    /// The user changed the element's value.
    Change,
    /// Return was pressed in a text field.
    Submit,
    /// A sheet was dragged away.
    Dismiss,
    /// The user went back one screen.
    Back,
    /// A list was pulled down.
    Refresh,
    /// An app-provided native view emitted a string.
    NativeEvent,
    /// The user chose a command by title from this element's menu.
    Menu,
    /// The action at this position behind a row was pressed.
    Swipe(u8),
    /// A foreground location update.
    Location,
    /// A link in a rich label; the value is its index among the links.
    TextLink,
    /// Two taps recognized as one gesture.
    DoubleTap,
    /// A two-finger change in scale.
    Pinch,
    /// A two-finger rotation.
    Rotation,
    /// A directional swipe, not a list action.
    DirectionalSwipe,
    /// A matching local drag landed here.
    Drop,
    /// A row moved within this section.
    Reorder,
    /// A custom screen reader action; the value is its title.
    AccessibilityAction,
    /// A playback update.
    #[cfg(feature = "media")]
    Media,
}

/// The new value that came with an event.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The event says it all.
    None,
    /// Edited text.
    Text(String),
    /// The state of a switch.
    Bool(bool),
    /// The position of a slider.
    Number(f64),
    /// The position of a choice or tab.
    Index(usize),
    /// A picked date.
    Date(Date),
    /// A position or why it couldn't be read.
    Location(Result<crate::Coordinate, crate::LocationError>),
    /// Foreground position including its horizontal accuracy estimate.
    LocationFix(Result<crate::LocationFix, crate::LocationError>),
    /// A picked time of day.
    Time(Time),
    /// A picked calendar day and time.
    DateTime(DateTime),
    /// Scale or angle, relative to the start of this gesture.
    Gesture(crate::Gesture),
    /// Physical direction of a swipe.
    Direction(crate::SwipeDirection),
    /// Local item accepted by this destination.
    Drop(crate::DragItem),
    /// A proposed change to the order of a section.
    Reorder(crate::Reorder),
    /// A playback snapshot.
    #[cfg(feature = "media")]
    Media(crate::MediaEvent),
}

pub(crate) type Handler<M> = Box<dyn FnOnce(Value) -> Option<M>>;
pub(crate) type Handlers<M> = Vec<(usize, Slot, Handler<M>)>;

/// A finished description of the screen.
#[derive(Debug)]
pub struct Drafts(pub(crate) Vec<Draft>);

/// Describes the screen from the app's state.
///
/// Each call adds an element after the previous one. It returns a [`Handle`] whose methods
/// change how that element looks and behaves.
pub struct View<M> {
    pub(crate) strings: Strings,
    pub(crate) window: Option<crate::WindowMetrics>,
    pub(crate) window_read: std::cell::Cell<bool>,
    drafts: Vec<Draft>,
    parent: usize,
    handlers: Handlers<M>,
}

impl<M> fmt::Debug for View<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("View")
            .field("elements", &self.drafts.len())
            .finish_non_exhaustive()
    }
}

/// The element that was just added.
pub struct Handle<'view, M, E> {
    view: &'view mut View<M>,
    index: usize,
    kind: PhantomData<E>,
}

impl<M, E> fmt::Debug for Handle<'_, M, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Handle")
            .field(&self.view.drafts[self.index].element)
            .finish()
    }
}

impl<M: 'static> View<M> {
    pub(crate) fn new() -> Self {
        Self {
            strings: Strings::default(),
            window: None,
            window_read: std::cell::Cell::new(false),
            drafts: vec![draft(Element::Root(Root {}))],
            parent: 0,
            handlers: Vec::new(),
        }
    }

    /// Get the current translations for use throughout this view.
    #[must_use]
    pub fn strings(&self) -> Strings {
        self.strings.clone()
    }

    pub(crate) fn finish(self) -> (Drafts, Handlers<M>) {
        (Drafts(self.drafts), self.handlers)
    }

    /// Receive location changes while this screen or tab is open in the foreground.
    /// Omit the call to stop. The last visible listener wins.
    pub fn watch_location(
        &mut self,
        message: impl FnOnce(Result<crate::Coordinate, crate::LocationError>) -> M + 'static,
    ) {
        self.watch_location_fix(|result| message(result.map(|fix| fix.coordinate)));
    }

    /// Receive foreground fixes with accuracy. Shares the single visible listener
    /// with [`View::watch_location`]; omit the call to stop.
    pub fn watch_location_fix(
        &mut self,
        message: impl FnOnce(Result<crate::LocationFix, crate::LocationError>) -> M + 'static,
    ) {
        self.handlers.push((
            self.parent,
            Slot::Location,
            Box::new(move |value| match value {
                Value::Location(result) => Some(message(result.map(crate::LocationFix::from))),
                Value::LocationFix(result) => Some(message(result)),
                _ => None,
            }),
        ));
    }

    pub(crate) fn add<E>(&mut self, element: Element) -> Handle<'_, M, E> {
        let index = self.drafts.len();
        self.drafts.push(draft(element));
        let position = u32::try_from(index).expect("a screen has fewer than four billion elements");
        self.drafts[self.parent].children.push(position);
        Handle {
            view: self,
            index,
            kind: PhantomData,
        }
    }

    fn group<E>(&mut self, element: Element, body: impl FnOnce(&mut Self)) -> Handle<'_, M, E> {
        let index = self.add::<E>(element).index;
        let outer = std::mem::replace(&mut self.parent, index);
        body(self);
        self.parent = outer;
        Handle {
            view: self,
            index,
            kind: PhantomData,
        }
    }

    /// Stack children from top to bottom, stretched to the full width.
    pub fn column(&mut self, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Stack> {
        self.group(Element::Column(Stack::new(Align::Fill)), body)
    }

    /// Place children side by side, centered on each other.
    pub fn row(&mut self, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Stack> {
        self.group(Element::Row(Stack::new(Align::Center)), body)
    }

    /// Stack children from top to bottom and scroll when they don't fit.
    pub fn scroll(&mut self, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Stack> {
        self.group(Element::Scroll(Stack::new(Align::Fill)), body)
    }

    /// Push siblings apart by taking up spare space.
    pub fn spacer(&mut self) -> Handle<'_, M, Spacer> {
        self.add(Element::Spacer(Spacer {}))
    }

    /// Draw a thin line.
    pub fn divider(&mut self) -> Handle<'_, M, Divider> {
        self.add(Element::Divider(Divider {}))
    }

    /// Show text.
    pub fn label(&mut self, text: impl Into<String>) -> Handle<'_, M, Label> {
        self.add(Element::Label(Label {
            text: text.into(),
            style: TextStyle::Body,
            weight: None,
            color: Color::Primary,
            lines: 0,
            align: TextAlign::Start,
            strikethrough: false,
            font: None,
            font_size: None,
            line_height: None,
            scale_with: None,
            letter_spacing: None,
        }))
    }

    /// Show a symbol in the text color.
    pub fn icon(&mut self, icon: Icon) -> Handle<'_, M, IconView> {
        self.add(Element::Icon(IconView {
            icon,
            size: 24.0,
            color: Color::Primary,
        }))
    }

    /// A whole number with the same settings as a label. Add `.animate(…)` to count between values.
    pub fn number(&mut self, value: i32) -> Handle<'_, M, Label> {
        self.label(value.to_string())
            .accessibility(value.to_string())
            .motion(|m| m.number = Some(value))
    }

    /// A rounded loading bar that pulses gently until removed. Static under reduced motion.
    pub fn placeholder(&mut self) -> Handle<'_, M, Stack> {
        self.column(|_| {})
            .background(Color::Tertiary)
            .height(12.0)
            .radius(6.0)
            .opacity(0.6)
            .motion(|m| m.pulse = true)
    }

    /// Show a picture from the app's assets folder, an `https://` address or a file.
    ///
    /// Pictures from the web are kept in memory, not on disk. Set a height, or a width and a
    /// height in a row, so the page doesn't move when one arrives.
    pub fn image(&mut self, source: impl Into<ImageSource>) -> Handle<'_, M, Image> {
        self.add(Element::Image(Image {
            tint: None,
            blur: 0.0,
            source: source.into(),
            fit: Fit::Contain,
            radius: 0.0,
        }))
    }

    /// Send `message` on press.
    pub fn button(&mut self, title: impl Into<String>, message: M) -> Handle<'_, M, Button> {
        self.button_view(title.into()).send(Slot::Press, message)
    }

    fn button_view(&mut self, title: String) -> Handle<'_, M, Button> {
        self.add(Element::Button(Button {
            title,
            menu: Vec::new(),
            menu_on_press: false,
            icon: None,
            style: ButtonStyle::Filled,
            role: Role::Normal,
            enabled: true,
        }))
    }

    /// Show Apple's localized button. Handle its press with [`crate::Commands::sign_in_with_apple`].
    #[cfg(not(target_os = "android"))]
    pub fn apple_sign_in_button(&mut self, message: M) -> Handle<'_, M, crate::AppleSignInButton> {
        self.add(Element::AppleSignInButton(crate::AppleSignInButton {}))
            .height(48.0)
            .send(Slot::Press, message)
    }

    /// Show `value` in a field and map edits to messages.
    pub fn text_field(
        &mut self,
        value: impl Into<String>,
        change: impl FnOnce(String) -> M + 'static,
    ) -> Handle<'_, M, TextField> {
        self.add(Element::TextField(TextField {
            text: value.into(),
            placeholder: String::new(),
            keyboard: Keyboard::Text,
            secure: false,
            enabled: true,
            submits: false,
        }))
        .map_text(change)
    }

    /// Show `value` in a field with room for several lines.
    pub fn text_area(
        &mut self,
        value: impl Into<String>,
        change: impl FnOnce(String) -> M + 'static,
    ) -> Handle<'_, M, TextArea> {
        self.add(Element::TextArea(TextArea {
            text: value.into(),
            placeholder: String::new(),
        }))
        .map_text(change)
    }

    /// Show a titled switch. Leave the title empty for just the switch.
    pub fn toggle(
        &mut self,
        title: impl Into<String>,
        on: bool,
        change: impl FnOnce(bool) -> M + 'static,
    ) -> Handle<'_, M, Toggle> {
        self.add(Element::Toggle(Toggle {
            title: title.into(),
            on,
            enabled: true,
        }))
        .handle(Slot::Change, move |value| match value {
            Value::Bool(on) => Some(change(on)),
            _ => None,
        })
    }

    /// Pick a value from `range` by dragging.
    pub fn slider(
        &mut self,
        value: f64,
        range: RangeInclusive<f64>,
        change: impl FnOnce(f64) -> M + 'static,
    ) -> Handle<'_, M, Slider> {
        let (min, max) = range.into_inner();
        self.add(Element::Slider(Slider {
            value: value.clamp(min.min(max), max.max(min)),
            min,
            max,
            step: 0.0,
        }))
        .handle(Slot::Change, move |value| match value {
            Value::Number(number) => Some(change(number)),
            _ => None,
        })
    }

    /// Choose one of `options` from a menu.
    pub fn picker<T: Into<String>>(
        &mut self,
        title: impl Into<String>,
        options: impl IntoIterator<Item = T>,
        selected: usize,
        change: impl FnOnce(usize) -> M + 'static,
    ) -> Handle<'_, M, Picker> {
        self.add(Element::Picker(Picker {
            title: title.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            style: PickerStyle::Menu,
        }))
        .map_index(change)
    }

    /// Choose a date from the platform's calendar.
    pub fn date_picker(
        &mut self,
        title: impl Into<String>,
        date: Date,
        change: impl FnOnce(Date) -> M + 'static,
    ) -> Handle<'_, M, DatePicker> {
        self.add(Element::DatePicker(DatePicker {
            title: title.into(),
            date,
            time: None,
            min_date: None,
            max_date: None,
            options: CalendarOptions::default(),
            time_zone: None,
        }))
        .handle(Slot::Change, move |value| match value {
            Value::Date(date) => Some(change(date)),
            _ => None,
        })
    }

    /// Show progress from 0 to 1.
    pub fn progress(&mut self, value: f32) -> Handle<'_, M, Progress> {
        self.add(Element::Progress(Progress {
            value: Some(value.clamp(0.0, 1.0)),
        }))
    }

    /// Show that something is happening without saying how long it takes.
    pub fn spinner(&mut self) -> Handle<'_, M, Progress> {
        self.add(Element::Progress(Progress { value: None }))
    }

    /// Show scrolling rows in the platform's own list.
    ///
    /// Rows get native views when they first scroll into sight, so long lists open fast.
    pub fn list(&mut self, body: impl FnOnce(&mut ListBuilder<'_, M>)) -> Handle<'_, M, List> {
        self.group(Element::List(List::default()), |view| {
            body(&mut ListBuilder { view });
        })
    }

    /// Show a stack of screens. The last one is visible.
    ///
    /// Sends `back` when the user leaves the top screen with the back button or gesture.
    pub fn navigation(
        &mut self,
        back: M,
        body: impl FnOnce(&mut NavigationBuilder<'_, M>),
    ) -> Handle<'_, M, Navigation> {
        self.group(Element::Navigation(Navigation {}), |view| {
            body(&mut NavigationBuilder { view });
        })
        .send(Slot::Back, back)
    }

    /// Show the open places of a [`Router`] as a stack of screens.
    ///
    /// `screen` describes one place and must add exactly one screen. A `match` on the route
    /// makes the compiler point out places without one. Sends `back` when the user leaves the
    /// top screen, so call [`Router::back`] there.
    ///
    /// # Panics
    ///
    /// If `screen` adds no screen for a place, or more than one.
    pub fn router<R: Route>(
        &mut self,
        router: &Router<R>,
        back: M,
        mut screen: impl FnMut(&R, &mut NavigationBuilder<'_, M>),
    ) -> Handle<'_, M, Navigation> {
        self.navigation(back, |nav| {
            for (depth, route) in router.routes().iter().enumerate() {
                let place = nav.view.parent;
                let before = nav.view.drafts[place].children.len();
                screen(route, nav);
                let added = &nav.view.drafts[place].children[before..];
                let path = route.path();
                assert!(
                    added.len() == 1,
                    "the route {path} added {} screens instead of one",
                    added.len()
                );
                let added = added[0] as usize;
                nav.view.drafts[added].key = format!("{depth}{path}");
            }
        })
    }

    /// Show pages with a tab bar. The bar shows icons only unless you call `labels`.
    pub fn tabs(
        &mut self,
        selected: usize,
        change: impl FnOnce(usize) -> M + 'static,
        body: impl FnOnce(&mut TabsBuilder<'_, M>),
    ) -> Handle<'_, M, Tabs> {
        self.group(
            Element::Tabs(Tabs {
                selected,
                labels: false,
            }),
            |view| body(&mut TabsBuilder { view }),
        )
        .map_index(change)
    }

    /// Slide a page over the app for as long as the view function describes it.
    ///
    /// Sends `dismiss` when the user drags it away.
    pub fn sheet(&mut self, dismiss: M, body: impl FnOnce(&mut Self)) -> Handle<'_, M, Sheet> {
        self.group(Element::Sheet(Sheet::default()), body)
            .send(Slot::Dismiss, dismiss)
    }

    /// Show data from a [`Query`] once it is there.
    ///
    /// Until then it shows a spinner, or a short message with a button that sends `retry` if
    /// the request failed. When a refresh fails the old data stays, so check
    /// [`Query::error`] if the user should know.
    ///
    /// Data for a list belongs in [`ListBuilder::query`], so the page looks the same before and
    /// after it arrives.
    pub fn query<T>(&mut self, query: &Query<T>, retry: M, content: impl FnOnce(&T, &mut Self)) {
        if let Some(data) = query.data() {
            content(data, self);
        } else if query.is_loading() {
            self.spacer();
            self.row(|v| {
                v.spacer();
                v.spinner();
                v.spacer();
            });
            self.spacer();
        } else if query.error().is_some() {
            self.spacer();
            self.label("Couldn't load this")
                .align(TextAlign::Center)
                .color(Color::Secondary);
            self.button("Try again", retry).style(ButtonStyle::Plain);
            self.spacer();
        }
    }

    /// Show a view you made with the platform's own toolkit.
    pub fn native(&mut self, view: NativeView) -> Handle<'_, M, NativeView> {
        self.add(Element::Native(view))
    }
}

fn draft(element: Element) -> Draft {
    Draft {
        element,
        navigation_bar_hidden: false,
        common: Common::default(),
        key: String::new(),
        children: Vec::new(),
    }
}

impl<M: 'static, E> Handle<'_, M, E> {
    fn motion(self, apply: impl FnOnce(&mut Motion)) -> Self {
        apply(
            self.view.drafts[self.index]
                .common
                .motion
                .get_or_insert_default(),
        );
        self
    }

    /// Name the element. It keeps its native view when it moves, and commands can focus it.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "lets callers pass numbers directly"
    )]
    pub fn key(self, key: impl ToString) -> Self {
        self.view.drafts[self.index].key = key.to_string();
        self
    }

    /// Set what a screen reader says instead of the visible text.
    pub fn accessibility(self, text: impl Into<String>) -> Self {
        self.view.drafts[self.index].common.accessibility = Some(text.into());
        self
    }

    /// Fix the width in points.
    pub fn width(self, points: f32) -> Self {
        let common = &mut self.view.drafts[self.index].common;
        common.width = Some(points);
        common.width_weight = None;
        self
    }

    /// Share the row's spare width in proportion to positive weights, after gaps,
    /// padding and unweighted siblings. Replaces a fixed width.
    pub fn width_weight(self, weight: f32) -> Self {
        if weight.is_finite() && weight > 0.0 {
            let common = &mut self.view.drafts[self.index].common;
            common.width = None;
            common.width_weight = Some(weight.clamp(0.001, 1000.0));
        }
        self
    }

    /// Fix the height in points.
    pub fn height(self, points: f32) -> Self {
        self.view.drafts[self.index].common.height = Some(points);
        self
    }

    /// Set the opacity of this view and its children from transparent (0) to opaque (1).
    pub fn opacity(self, alpha: f32) -> Self {
        let opacity = alpha.is_finite().then_some(alpha.clamp(0.0, 1.0));
        self.view.drafts[self.index].common.opacity = opacity;
        self.motion(|m| m.opacity = opacity.unwrap_or(1.0))
    }

    /// Tune springs on this view, including scale feedback. Response is the undamped
    /// period in seconds (0.1–2). Damping ratio ranges from 0.2 (bouncy) to 1 (critical).
    pub fn spring(self, response: f32, damping_ratio: f32) -> Self {
        self.motion(|m| {
            m.spring =
                (response.is_finite() && damping_ratio.is_finite()).then_some(crate::Spring {
                    response: response.clamp(0.1, 2.0),
                    damping_ratio: damping_ratio.clamp(0.2, 1.0),
                });
        })
    }

    pub(crate) fn handle(
        self,
        slot: Slot,
        handler: impl FnOnce(Value) -> Option<M> + 'static,
    ) -> Self {
        self.view
            .handlers
            .push((self.index, slot, Box::new(handler)));
        self
    }

    fn send(self, slot: Slot, message: M) -> Self {
        self.handle(slot, move |_| Some(message))
    }

    fn map_text(self, change: impl FnOnce(String) -> M + 'static) -> Self {
        self.handle(Slot::Change, move |value| match value {
            Value::Text(text) => Some(change(text)),
            _ => None,
        })
    }

    fn map_index(self, change: impl FnOnce(usize) -> M + 'static) -> Self {
        self.handle(Slot::Change, move |value| match value {
            Value::Index(index) => Some(change(index)),
            _ => None,
        })
    }
}

macro_rules! motion {
    ($($element:ty),*) => {$(
        impl<M: 'static> Handle<'_, M, $element> {
            /// Animate this view's changes in position, size, opacity and numeric value.
            pub fn animate(self, animation: Animation) -> Self {
                self.motion(|m| m.animation = Some(animation))
            }

            /// Shift right and down in points without moving siblings. Animate with `animate`.
            pub fn translate(self, x: f32, y: f32) -> Self {
                self.motion(|m| m.translation = [x, y].map(crate::styling::finite))
            }

            /// Fade this view in and out when inserted into or removed from a stack.
            pub fn transition(self, animation: Animation) -> Self {
                self.slide(0.0, 0.0, animation)
            }

            /// Fade and slide from this offset on insertion and back to it on removal.
            pub fn slide(self, x: f32, y: f32, animation: Animation) -> Self {
                self.motion(|m| {
                    m.transition = Some(animation);
                    m.slide = [x, y].map(crate::styling::finite);
                })
            }
        }
    )*};
}

motion!(
    Stack, Label, IconView, Image, Button, Divider, TextField, TextArea, Toggle, Slider, Picker,
    DatePicker, Progress
);

macro_rules! press_feedback {
    ($($element:ty),*) => {$(
        impl<M: 'static> Handle<'_, M, $element> {
            /// Show feedback while pressed. This does not add a tap handler.
            pub fn pressed(self, feedback: Pressed) -> Self {
                self.motion(|m| {
                    m.pressed = Some(feedback);
                    m.press_feedback = None;
                })
            }

            /// Spring to this relative size and opacity while pressed. With reduced
            /// motion, dim immediately instead. Does not add a tap handler.
            pub fn press_feedback(self, scale: f32, opacity: f32) -> Self {
                self.motion(|m| {
                    m.pressed = Some(Pressed::Scale);
                    m.press_feedback = Some(crate::PressFeedback {
                        scale: if scale.is_finite() { scale.clamp(0.01, 1.0) } else { 1.0 },
                        opacity: if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 },
                    });
                })
            }
        }
    )*};
}

press_feedback!(Button, Stack, Row);

impl<M, E: Props> Handle<'_, M, E> {
    pub(crate) fn set(self, change: impl FnOnce(&mut E)) -> Self {
        if let Some(props) = E::of(&mut self.view.drafts[self.index].element) {
            change(props);
        }
        self
    }
}

impl<M: 'static> Handle<'_, M, Stack> {
    /// Set the space between children in points. The default is 8.
    pub fn spacing(self, points: f32) -> Self {
        self.set(|stack| stack.spacing = points)
    }

    /// Set the space inside all four edges in points.
    pub fn padding(self, points: f32) -> Self {
        self.padding_xy(points, points)
    }

    /// Set the space inside the sides and inside the top and bottom in points.
    pub fn padding_xy(self, horizontal: f32, vertical: f32) -> Self {
        self.insets(Insets {
            top: vertical,
            start: horizontal,
            bottom: vertical,
            end: horizontal,
        })
    }

    /// Set the space inside each edge.
    pub fn insets(self, insets: Insets) -> Self {
        self.set(|stack| stack.padding = insets)
    }

    /// Set where children sit across the stack.
    pub fn align(self, align: Align) -> Self {
        self.set(|stack| stack.align = align)
    }

    /// Fill the space behind the children.
    pub fn background(self, color: Color) -> Self {
        self.set(|stack| stack.background = Some(color))
    }

    /// Round the corners of the background.
    pub fn radius(self, points: f32) -> Self {
        self.set(|stack| {
            stack.radius = crate::styling::finite(points).max(0.0);
            if let Some(decoration) = &mut stack.decoration {
                decoration.corners = None;
            }
        })
    }

    /// Send `message` when any part of the stack is tapped.
    pub fn on_tap(self, message: M) -> Self {
        self.set(|stack| stack.tappable = true)
            .send(Slot::Press, message)
    }

    /// Send `message` when any part of the stack is held down. Offer the same action somewhere
    /// visible too, because nothing on the screen hints at it.
    pub fn on_long_press(self, message: M) -> Self {
        self.set(|stack| stack.holdable = true)
            .send(Slot::LongPress, message)
    }
}

impl<M> Handle<'_, M, Label> {
    /// Choose a platform text style. An explicit `font_size` overrides its size.
    pub fn style(self, style: TextStyle) -> Self {
        self.set(|label| label.style = style)
    }

    /// Set the thickness.
    pub fn weight(self, weight: Weight) -> Self {
        self.set(|label| label.weight = Some(weight))
    }

    /// Set the text color.
    pub fn color(self, color: Color) -> Self {
        self.set(|label| label.color = color)
    }

    /// Cut the text off with an ellipsis after this many lines.
    pub fn lines(self, count: u32) -> Self {
        self.set(|label| label.lines = count)
    }

    /// Set how lines line up.
    pub fn align(self, align: TextAlign) -> Self {
        self.set(|label| label.align = align)
    }

    /// Draw a line through the text.
    pub fn strikethrough(self, on: bool) -> Self {
        self.set(|label| label.strikethrough = on)
    }
}

impl<M> Handle<'_, M, IconView> {
    /// Set the width and height in points. The default is 24.
    pub fn size(self, points: f32) -> Self {
        self.set(|icon| icon.size = points)
    }

    /// Set the fill color.
    pub fn color(self, color: Color) -> Self {
        self.set(|icon| icon.color = color)
    }
}

impl<M> Handle<'_, M, Image> {
    /// Set how the picture fits its frame.
    pub fn fit(self, fit: Fit) -> Self {
        self.set(|image| image.fit = fit)
    }

    /// Round the corners.
    pub fn radius(self, points: f32) -> Self {
        self.set(|image| image.radius = points)
    }
}

impl<M> Handle<'_, M, Button> {
    /// Set the look.
    pub fn style(self, style: ButtonStyle) -> Self {
        self.set(|button| button.style = style)
    }

    /// Put a symbol before the title. With an empty title only the symbol shows.
    pub fn icon(self, icon: Icon) -> Self {
        self.set(|button| button.icon = Some(icon))
    }

    /// Mark the button as discarding something.
    pub fn destructive(self) -> Self {
        self.set(|button| button.role = Role::Destructive)
    }

    /// Set whether the button can be pressed.
    pub fn enabled(self, enabled: bool) -> Self {
        self.set(|button| button.enabled = enabled)
    }
}

impl<M: 'static> Handle<'_, M, TextField> {
    /// Show a hint while the field is empty.
    pub fn placeholder(self, text: impl Into<String>) -> Self {
        self.set(|field| field.placeholder = text.into())
    }

    /// Set which keyboard opens.
    pub fn keyboard(self, keyboard: Keyboard) -> Self {
        self.set(|field| field.keyboard = keyboard)
    }

    /// Hide the text, for passwords.
    pub fn secure(self) -> Self {
        self.set(|field| field.secure = true)
    }

    /// Set whether the text can be edited.
    pub fn enabled(self, enabled: bool) -> Self {
        self.set(|field| field.enabled = enabled)
    }

    /// Send `message` when Return is pressed. Without it, Return closes the keyboard.
    pub fn on_submit(self, message: M) -> Self {
        self.set(|field| field.submits = true)
            .send(Slot::Submit, message)
    }
}

impl<M> Handle<'_, M, TextArea> {
    /// Show a hint while the area is empty.
    pub fn placeholder(self, text: impl Into<String>) -> Self {
        self.set(|area| area.placeholder = text.into())
    }
}

impl<M> Handle<'_, M, Toggle> {
    /// Set whether the switch can be changed.
    pub fn enabled(self, enabled: bool) -> Self {
        self.set(|toggle| toggle.enabled = enabled)
    }
}

impl<M> Handle<'_, M, Slider> {
    /// Snap to multiples of `step` from the start of the range.
    pub fn step(self, step: f64) -> Self {
        self.set(|slider| slider.step = step)
    }
}

impl<M> Handle<'_, M, Picker> {
    /// Show all choices side by side. Best for two to four short ones.
    pub fn segmented(self) -> Self {
        self.set(|picker| picker.style = PickerStyle::Segmented)
    }
}

impl<M: 'static> Handle<'_, M, List> {
    /// Let the user pull down to refresh. Keep `refreshing` true until the new rows are in.
    pub fn on_refresh(self, refreshing: bool, message: M) -> Self {
        self.set(|list| list.refreshing = Some(refreshing))
            .send(Slot::Refresh, message)
    }
}

impl<M> Handle<'_, M, Section> {
    /// Explain the rows in small text below them.
    pub fn footer(self, text: impl Into<String>) -> Self {
        self.set(|section| section.footer = text.into())
    }
}

impl<M: 'static> Handle<'_, M, Row> {
    /// Send `message` when the row is tapped.
    pub fn on_tap(self, message: M) -> Self {
        self.set(|row| row.tappable = true)
            .send(Slot::Press, message)
    }

    /// Send `message` when the row is held down. Offer the same action somewhere visible too,
    /// because nothing on the screen hints at it.
    pub fn on_long_press(self, message: M) -> Self {
        self.set(|row| row.holdable = true)
            .send(Slot::LongPress, message)
    }

    /// Show an arrow that hints at another screen.
    pub fn chevron(self) -> Self {
        self.set(|row| row.chevron = true)
    }

    /// Add an action behind the row. The first one also runs on a full swipe.
    pub fn swipe(self, title: impl Into<String>, role: Role, message: M) -> Self {
        let position = match &self.view.drafts[self.index].element {
            Element::ListRow(row) => u8::try_from(row.swipes.len()).unwrap_or(u8::MAX),
            _ => 0,
        };
        let title = title.into();
        self.set(|row| row.swipes.push(SwipeAction { title, role }))
            .send(Slot::Swipe(position), message)
    }
}

impl<M: 'static> Handle<'_, M, Screen> {
    /// Hide this screen's title, actions and search field without disabling native Back.
    /// Use [`View::layers`] for floating controls and provide a visible way back too.
    pub fn navigation_bar_hidden(self, hidden: bool) -> Self {
        self.view.drafts[self.index].navigation_bar_hidden = hidden;
        self
    }

    /// Start with a large title that shrinks on scroll.
    pub fn large_title(self) -> Self {
        self.set(|screen| screen.large_title = true)
    }

    /// Add a button to the bar.
    pub fn action(self, action: impl Into<Action>, message: M) -> Self {
        let outer = std::mem::replace(&mut self.view.parent, self.index);
        self.view
            .add::<Action>(Element::Action(action.into()))
            .send(Slot::Press, message);
        self.view.parent = outer;
        self
    }
}

impl Action {
    /// Describe a bar button by its title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            side: ActionSide::End,
            enabled: true,
        }
    }

    /// Show a symbol instead of the title. Screen readers still say the title.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Move the button to the side reading starts from.
    #[must_use]
    pub fn leading(mut self) -> Self {
        self.side = ActionSide::Start;
        self
    }

    /// Set whether the button can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl From<&str> for Action {
    fn from(title: &str) -> Self {
        Self::new(title)
    }
}

impl<M> Handle<'_, M, Tabs> {
    /// Show titles under the icons.
    pub fn labels(self) -> Self {
        self.set(|tabs| tabs.labels = true)
    }
}

impl<M> Handle<'_, M, Tab> {
    /// Show a short count or word on the icon. An empty string shows nothing.
    pub fn badge(self, text: impl Into<String>) -> Self {
        self.set(|tab| tab.badge = text.into())
    }
}

impl<M> Handle<'_, M, Sheet> {
    /// Set how tall the sheet opens.
    pub fn detent(self, detent: Detent) -> Self {
        self.set(|sheet| {
            sheet.detent = detent;
            sheet.expanded = (detent == Detent::Medium).then_some(Detent::Large);
        })
    }

    /// Open at the first stop and allow dragging up to the second.
    ///
    /// # Panics
    /// Use two increasing point heights, or a point height or medium followed by large.
    pub fn detents(self, [first, second]: [Detent; 2]) -> Self {
        use Detent::{Height, Large, Medium};
        assert!(
            matches!((first, second), (Height(1..) | Medium, Large))
                || matches!((first, second), (Height(a), Height(b)) if a > 0 && a < b),
            "expected two increasing sheet detents, got {first:?}, {second:?}"
        );
        self.set(|sheet| {
            sheet.detent = first;
            sheet.expanded = Some(second);
        })
    }
}

/// Adds sections to a list.
#[derive(Debug)]
pub struct ListBuilder<'view, M> {
    view: &'view mut View<M>,
}

impl<M: 'static> ListBuilder<'_, M> {
    /// Add a group of rows. Leave the header empty for none.
    pub fn section(
        &mut self,
        header: impl Into<String>,
        body: impl FnOnce(&mut Rows<'_, M>),
    ) -> Handle<'_, M, Section> {
        let section = Section {
            header: header.into(),
            footer: String::new(),
        };
        self.view.group(Element::Section(section), |view| {
            body(&mut Rows { view });
        })
    }

    /// Add sections with data from a [`Query`] once it is there.
    ///
    /// Until then there is a row with a spinner, or one that sends `retry` if the request
    /// failed. When a refresh fails the old data stays, so check [`Query::error`] if the user
    /// should know.
    pub fn query<T>(&mut self, query: &Query<T>, retry: M, content: impl FnOnce(&T, &mut Self)) {
        if let Some(data) = query.data() {
            content(data, self);
        } else if query.is_loading() {
            self.section("", |rows| {
                rows.row("loading", |v| {
                    v.spacer();
                    v.spinner();
                    v.spacer();
                });
            });
        } else if query.error().is_some() {
            self.section("", |rows| {
                rows.row("Try again", |v| {
                    v.label("Couldn't load this").color(Color::Secondary);
                    v.spacer();
                    v.label("Try again").color(Color::Accent);
                })
                .on_tap(retry);
            });
        }
    }
}

/// Adds rows to a section.
#[derive(Debug)]
pub struct Rows<'view, M> {
    view: &'view mut View<M>,
}

impl<M: 'static> Rows<'_, M> {
    /// Add a row with its content side by side.
    ///
    /// The key should come from the data, not the position, so rows animate correctly.
    pub fn row(
        &mut self,
        key: impl ToString,
        body: impl FnOnce(&mut View<M>),
    ) -> Handle<'_, M, Row> {
        self.view
            .group(Element::ListRow(Row::default()), body)
            .key(key)
    }
}

/// Adds screens to a navigation stack.
#[derive(Debug)]
pub struct NavigationBuilder<'view, M> {
    view: &'view mut View<M>,
}

impl<M: 'static> NavigationBuilder<'_, M> {
    /// Add a screen on top of the ones before it.
    pub fn screen(
        &mut self,
        title: impl Into<String>,
        body: impl FnOnce(&mut View<M>),
    ) -> Handle<'_, M, Screen> {
        let screen = Screen {
            title: title.into(),
            large_title: false,
            search: None,
        };
        self.view.group(Element::Screen(screen), body)
    }
}

/// Adds pages to a tab bar.
#[derive(Debug)]
pub struct TabsBuilder<'view, M> {
    view: &'view mut View<M>,
}

impl<M: 'static> TabsBuilder<'_, M> {
    /// Add a page.
    pub fn tab(
        &mut self,
        title: impl Into<String>,
        icon: Icon,
        body: impl FnOnce(&mut View<M>),
    ) -> Handle<'_, M, Tab> {
        let tab = Tab {
            title: title.into(),
            icon,
            badge: String::new(),
        };
        self.view.group(Element::Tab(tab), body)
    }
}
