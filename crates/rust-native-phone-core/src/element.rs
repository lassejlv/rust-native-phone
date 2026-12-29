use std::{
    any::Any,
    fmt,
    path::{Path, PathBuf},
    rc::Rc,
};

use crate::{Align, Color, DragSheet, Icon, Layer, Layers, Photo, TextAlign, TextStyle, Weight};

/// One native control or container and everything needed to draw it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Element {
    /// The whole app window.
    Root(Root),
    /// Children from top to bottom.
    Column(Stack),
    /// Children side by side.
    Row(Stack),
    /// A column that scrolls.
    Scroll(Stack),
    /// Children layered back to front.
    Layers(Layers),
    /// A draggable sheet inside the page.
    DragSheet(DragSheet),
    /// A row that scrolls sideways.
    HorizontalScroll(Stack),
    /// Equal-width cells arranged in rows.
    Grid(crate::Grid),
    /// Side-by-side primary and detail navigation stacks.
    Split,
    /// Empty space that pushes siblings apart.
    Spacer(Spacer),
    /// A thin line.
    Divider(Divider),
    /// Text.
    Label(Label),
    /// Styled runs and inline links in one block of text.
    RichLabel(crate::RichLabel),
    /// Vector paths drawn in a shared coordinate space.
    Drawing(crate::Drawing),
    /// A symbol.
    Icon(IconView),
    /// A picture from the app's assets.
    Image(Image),
    /// An audio player or an inline video.
    #[cfg(feature = "media")]
    Media(crate::Media),
    /// A native map whose children are marker views.
    Map(Box<crate::Map>),
    /// A push button.
    Button(Button),
    /// Apple's own Sign in with Apple control.
    #[cfg(not(target_os = "android"))]
    AppleSignInButton(AppleSignInButton),
    /// One line of editable text.
    TextField(TextField),
    /// Several lines of editable text.
    TextArea(TextArea),
    /// An on and off switch.
    Toggle(Toggle),
    /// A value picked by dragging.
    Slider(Slider),
    /// One choice out of several.
    Picker(Picker),
    /// A calendar date.
    DatePicker(DatePicker),
    /// A wall-clock time.
    TimePicker(crate::TimePicker),
    /// Progress towards a known end, or a spinner.
    Progress(Progress),
    /// Scrolling rows. Rows get native views when they first scroll into sight.
    List(List),
    /// A group of rows in a list.
    Section(Section),
    /// A row in a list.
    ListRow(Row),
    /// A stack of screens with a bar and a way back.
    Navigation(Navigation),
    /// A screen in a navigation stack.
    Screen(Screen),
    /// A button in a screen's bar.
    Action(Action),
    /// Pages with a bar to switch between them.
    Tabs(Tabs),
    /// A page behind a tab.
    Tab(Tab),
    /// A page that slides over the rest of the app.
    Sheet(Sheet),
    /// A view made by app code for one platform.
    Native(NativeView),
}

macro_rules! element {
    ($($variant:ident($props:ty)),* $(,)?) => {
        $(impl Props for $props {
            fn of(element: &mut Element) -> Option<&mut Self> {
                match element {
                    Element::$variant(props) => Some(props),
                    _ => None,
                }
            }
        })*
    };
}

/// The properties of one kind of element.
pub trait Props: Sized {
    /// Borrow the properties if `element` is of this kind.
    fn of(element: &mut Element) -> Option<&mut Self>;
}

element! {
    Layers(Layers),
    DragSheet(DragSheet),
    Grid(crate::Grid),
    Spacer(Spacer),
    Divider(Divider),
    Label(Label),
    Icon(IconView),
    Image(Image),
    Button(Button),
    TextField(TextField),
    TextArea(TextArea),
    Toggle(Toggle),
    Slider(Slider),
    Picker(Picker),
    DatePicker(DatePicker),
    TimePicker(crate::TimePicker),
    Progress(Progress),
    List(List),
    Section(Section),
    ListRow(Row),
    Navigation(Navigation),
    Screen(Screen),
    Tabs(Tabs),
    Tab(Tab),
    Sheet(Sheet),
    Native(NativeView),
}

#[cfg(not(target_os = "android"))]
element!(AppleSignInButton(AppleSignInButton));

#[cfg(feature = "media")]
element!(Media(crate::Media));

/// The system draws and localizes this button.
#[cfg(not(target_os = "android"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AppleSignInButton {}

impl Props for Stack {
    fn of(element: &mut Element) -> Option<&mut Self> {
        match element {
            Element::Column(stack)
            | Element::Row(stack)
            | Element::Scroll(stack)
            | Element::HorizontalScroll(stack) => Some(stack),
            _ => None,
        }
    }
}

impl Props for crate::Map {
    fn of(element: &mut Element) -> Option<&mut Self> {
        match element {
            Element::Map(map) => Some(map),
            _ => None,
        }
    }
}

/// Settings every element has.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Common {
    /// Placement when the parent is a stack of layers.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "default_layer"))]
    pub layer: Layer,
    /// Follow the top edge of an in-page sheet in the same layers.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "std::ops::Not::not"))]
    pub above_sheet: bool,
    /// Optional motion settings. Ordinary elements need no animation state.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub motion: Option<Box<crate::Motion>>,
    /// What a screen reader says instead of the visible text.
    pub accessibility: Option<String>,
    /// Additional screen reader properties, only allocated when requested.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub semantics: Option<Box<crate::Accessibility>>,
    /// A fixed width in points.
    pub width: Option<f32>,
    /// Relative share of a row's remaining width.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub width_weight: Option<f32>,
    /// A fixed height in points.
    pub height: Option<f32>,
    /// Alpha multiplier for the view and its contents, or full opacity when absent.
    pub opacity: Option<f32>,
}

#[cfg(feature = "serde")]
fn default_layer(layer: &Layer) -> bool {
    *layer == Layer::default()
}

/// The app window has no settings of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Root {}

/// Space between siblings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Spacer {}

/// A line between siblings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Divider {}

/// Space inside the edges of a container, in points.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Insets {
    /// Above the content.
    pub top: f32,
    /// On the side reading starts from.
    pub start: f32,
    /// Below the content.
    pub bottom: f32,
    /// On the side reading ends on.
    pub end: f32,
}

/// Layout and surface of a column, row or scroll view.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Stack {
    /// Extra input to recognize on this surface.
    pub gestures: Option<Box<crate::Gestures>>,
    /// Actions available on a long press.
    pub menu: Vec<String>,
    /// Hide the keyboard as soon as a scroll drag starts.
    pub dismiss_keyboard_on_drag: bool,
    /// Points between children.
    pub spacing: f32,
    /// Points inside the edges.
    pub padding: Insets,
    /// Where children sit across the stack.
    pub align: Align,
    /// The fill behind the children.
    pub background: Option<Color>,
    /// Additional surface treatments, only allocated when requested.
    pub decoration: Option<Box<crate::Decoration>>,
    /// Corner radius of the fill in points.
    pub radius: f32,
    /// Whether the whole stack can be tapped.
    pub tappable: bool,
    /// Whether the whole stack can be held down.
    pub holdable: bool,
}

impl Stack {
    pub(crate) fn new(align: Align) -> Self {
        Self {
            gestures: None,
            dismiss_keyboard_on_drag: false,
            menu: Vec::new(),
            spacing: 8.0,
            padding: Insets::default(),
            align,
            background: None,
            decoration: None,
            radius: 0.0,
            tappable: false,
            holdable: false,
        }
    }
}

/// Text and how it looks.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Label {
    /// The words.
    pub text: String,
    /// Size from the platform's type scale.
    pub style: TextStyle,
    /// Thickness, or the style's own when empty.
    pub weight: Option<Weight>,
    /// Text color.
    pub color: Color,
    /// The most lines to show, or 0 for all of them.
    pub lines: u32,
    /// How lines line up.
    pub align: TextAlign,
    /// Whether a line runs through the text.
    pub strikethrough: bool,
    /// A font file in the app's assets, or the platform font.
    pub font: Option<String>,
    /// Point size before scaling, or the style's native size.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub font_size: Option<f32>,
    /// Height of each line in points before scaling, or the font's own metrics.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub line_height: Option<f32>,
    /// Scale explicit sizes with this text style, or leave them fixed.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub scale_with: Option<TextStyle>,
    /// Additional space between letters in points.
    pub letter_spacing: Option<f32>,
}

/// A symbol with a size.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IconView {
    /// Which symbol.
    pub icon: Icon,
    /// Width and height in points.
    pub size: f32,
    /// Fill color.
    pub color: Color,
}

/// How a picture fits its frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Fit {
    /// Show all of it.
    #[default]
    Contain,
    /// Fill the frame and crop the rest.
    Cover,
}

/// Where a picture comes from.
///
/// Text turns into one by itself: a web address if it starts with `https://`, and otherwise a
/// path inside the app's assets folder. A [`Photo`] or a [`Path`] is a file on the phone.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ImageSource {
    /// A path inside the app's assets folder.
    Asset(String),
    /// An address on the web.
    Web(String),
    /// A file on the phone.
    File(PathBuf),
}

impl From<&Photo> for ImageSource {
    fn from(photo: &Photo) -> Self {
        photo.path().into()
    }
}

impl From<&Path> for ImageSource {
    fn from(path: &Path) -> Self {
        Self::File(path.to_owned())
    }
}

impl From<PathBuf> for ImageSource {
    fn from(path: PathBuf) -> Self {
        Self::File(path)
    }
}

impl From<String> for ImageSource {
    fn from(text: String) -> Self {
        // Unencrypted addresses count too, so the platform refuses them instead of the app
        // looking for a file with that name.
        if text.starts_with("https://") || text.starts_with("http://") {
            Self::Web(text)
        } else {
            Self::Asset(text)
        }
    }
}

impl From<&str> for ImageSource {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<&String> for ImageSource {
    fn from(text: &String) -> Self {
        text.clone().into()
    }
}

/// A picture.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Image {
    /// Draw just the alpha channel in this color.
    pub tint: Option<Color>,
    /// Blur radius in points.
    pub blur: f32,
    /// Where it comes from.
    pub source: ImageSource,
    /// How it fits its frame.
    pub fit: Fit,
    /// Corner radius in points.
    pub radius: f32,
}

/// What an action does to the user's data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Role {
    /// Nothing special.
    #[default]
    Normal,
    /// Discards something. Shown in red.
    Destructive,
}

/// The look of a button.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ButtonStyle {
    /// Filled with the accent. Use it for the one main action on a screen.
    #[default]
    Filled,
    /// A quiet fill.
    Tonal,
    /// Text only.
    Plain,
    /// Liquid Glass. Doesn't exist in Android builds. Before iOS 26 it looks like `Tonal`.
    #[cfg(not(target_os = "android"))]
    Glass,
    /// A Material outline. Doesn't exist in iOS builds.
    #[cfg(not(target_os = "ios"))]
    Outlined,
}

/// A push button.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Button {
    /// Commands offered by this button.
    pub menu: Vec<String>,
    /// Open the menu on a tap rather than on a long press.
    pub menu_on_press: bool,
    /// The words on it.
    pub title: String,
    /// A symbol before the title.
    pub icon: Option<Icon>,
    /// The look.
    pub style: ButtonStyle,
    /// What it does to data.
    pub role: Role,
    /// Whether it can be pressed.
    pub enabled: bool,
}

/// Which keyboard a field opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Keyboard {
    /// Sentences.
    #[default]
    Text,
    /// Whole numbers.
    Number,
    /// Numbers with a decimal separator.
    Decimal,
    /// Email addresses.
    Email,
    /// Phone numbers.
    Phone,
    /// Web addresses.
    Url,
}

/// One line of editable text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TextField {
    /// The current text.
    pub text: String,
    /// Shown while the field is empty.
    pub placeholder: String,
    /// Which keyboard opens.
    pub keyboard: Keyboard,
    /// Whether the text is hidden, for passwords.
    pub secure: bool,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Whether the app listens for Return.
    pub submits: bool,
}

/// Several lines of editable text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TextArea {
    /// The current text.
    pub text: String,
    /// Shown while the area is empty.
    pub placeholder: String,
}

/// An on and off switch.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Toggle {
    /// What it turns on.
    pub title: String,
    /// The current state.
    pub on: bool,
    /// Whether it can be changed.
    pub enabled: bool,
}

/// A value picked by dragging.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Slider {
    /// The current value.
    pub value: f64,
    /// The smallest value.
    pub min: f64,
    /// The largest value.
    pub max: f64,
    /// Distance between allowed values, or 0 for any value.
    pub step: f64,
}

/// How choices are shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum PickerStyle {
    /// A button that opens a menu.
    #[default]
    Menu,
    /// All choices side by side.
    Segmented,
}

/// One choice out of several.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Picker {
    /// What is being chosen.
    pub title: String,
    /// The choices.
    pub options: Vec<String>,
    /// Position of the current choice.
    pub selected: usize,
    /// How choices are shown.
    pub style: PickerStyle,
}

/// A day in the Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Date {
    /// The year.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A calendar date.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct DatePicker {
    /// What the date is for.
    pub title: String,
    /// The current date.
    pub date: Date,
    /// Also pick the time when present.
    pub time: Option<crate::Time>,
    /// Earliest selectable day, inclusive.
    pub min_date: Option<Date>,
    /// Latest selectable day, inclusive.
    pub max_date: Option<Date>,
    /// Picker appearance and limits on the first and last day.
    pub options: crate::CalendarOptions,
    /// IANA zone for interpreting the displayed calendar components.
    pub time_zone: Option<String>,
}

/// Progress from 0 to 1, or a spinner when the end is unknown.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Progress {
    /// How far along, or nothing for a spinner.
    pub value: Option<f32>,
}

/// Scrolling rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct List {
    /// Hide the keyboard as soon as a scroll drag starts.
    pub dismiss_keyboard_on_drag: bool,
    /// Whether pulling down refreshes, and if so whether that is happening now.
    pub refreshing: Option<bool>,
}

/// A group of rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Section {
    /// Shown above the rows.
    pub header: String,
    /// Shown below the rows.
    pub footer: String,
}

/// An action behind a swiped row.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SwipeAction {
    /// The words on it.
    pub title: String,
    /// What it does to data.
    pub role: Role,
}

/// A row in a list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Row {
    /// This section accepts drops of its own rows.
    pub reorderable: bool,
    /// Actions available on a long press.
    pub menu: Vec<String>,
    /// Whether it can be tapped.
    pub tappable: bool,
    /// Whether it can be held down.
    pub holdable: bool,
    /// Whether an arrow hints at another screen.
    pub chevron: bool,
    /// Actions revealed by swiping towards the start.
    pub swipes: Vec<SwipeAction>,
}

/// A stack of screens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Navigation {}

/// A screen in a navigation stack.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Screen {
    /// Search in the navigation bar.
    pub search: Option<crate::Search>,
    /// The title in the bar.
    pub title: String,
    /// Whether the title starts large and shrinks on scroll.
    pub large_title: bool,
}

/// Which end of the bar an action sits at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ActionSide {
    /// Where reading ends. The usual place.
    #[default]
    End,
    /// Where reading starts, for Cancel and Close.
    Start,
}

/// A button in a screen's bar.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Action {
    /// Shown when there is no icon, and read by screen readers when there is.
    pub title: String,
    /// The symbol.
    pub icon: Option<Icon>,
    /// Which end of the bar it sits at.
    pub side: ActionSide,
    /// Whether it can be pressed.
    pub enabled: bool,
}

/// Pages with a bar to switch between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tabs {
    /// Position of the visible page.
    pub selected: usize,
    /// Whether titles show under the icons. Screen readers always get them.
    pub labels: bool,
}

/// A page behind a tab.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tab {
    /// The name of the page.
    pub title: String,
    /// The symbol in the bar.
    pub icon: Icon,
    /// A short count or word on the symbol.
    pub badge: String,
}

/// How tall a sheet opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Detent {
    /// A custom sheet height in points, capped to fit the window.
    Height(u16),
    /// About half the screen, and it can be dragged to full height.
    Medium,
    /// Full height.
    #[default]
    Large,
}

/// A page that slides over the rest of the app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Sheet {
    /// Cover the entire window, without interactive dismissal.
    pub full_screen: bool,
    /// How tall it opens.
    pub detent: Detent,
    /// The second stop, when the sheet can expand.
    pub expanded: Option<Detent>,
}

/// A view made by app code for one platform.
#[derive(Clone)]
pub struct NativeView {
    factory: Rc<dyn Any>,
    pub(crate) listens: bool,
}

impl NativeView {
    /// Wrap a platform's factory type. App code uses the constructors in the `ios` and
    /// `android` modules instead.
    #[doc(hidden)]
    #[must_use]
    pub fn from_factory(factory: impl Any) -> Self {
        Self {
            factory: Rc::new(factory),
            listens: false,
        }
    }

    /// An empty view, for tests on a computer where the platforms' views don't exist.
    #[must_use]
    pub fn placeholder() -> Self {
        Self::from_factory(())
    }

    /// Borrow the factory if it has type `T`.
    #[doc(hidden)]
    #[must_use]
    pub fn factory<T: Any>(&self) -> Option<&T> {
        self.factory.downcast_ref()
    }
}

impl fmt::Debug for NativeView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeView")
    }
}

impl PartialEq for NativeView {
    fn eq(&self, other: &Self) -> bool {
        self.listens == other.listens && Rc::ptr_eq(&self.factory, &other.factory)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for NativeView {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        serializer.serialize_struct("NativeView", 0)?.end()
    }
}
