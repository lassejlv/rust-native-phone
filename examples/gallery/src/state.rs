use std::{
    fs, thread,
    time::{Duration, Instant},
};

use rust_native_phone::{
    Answer, Commands, Confirm, Date, FetchError, Haptic, Lifecycle, Notification, Photo,
    PhotoError, Query, Request, Response, Role, SecretError, secrets,
};
use serde::Deserialize;

/// How many updates the speed test runs.
const ROUNDS: u32 = 100;
const SECRET: &str = "token";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Bundle,
    Text,
    Styling,
    Buttons,
    Inputs,
    Choices,
    Calendar,
    Scrolling,
    Adaptive,
    FloatingMap,
    Menus,
    Progress,
    Motion,
    Surface,
    Gestures,
    Reorder,
    Accessibility,
    LongList,
    Dialogs,
    Translations,
    Phone,
    Links,
    Push,
    Activities,
    Account,
    Biometrics,
    Purchases,
    Haptics,
    Network,
    Streaming,
    Work,
    WebSocket,
    Search,
    Photos,
    Camera,
    Media,
    Documents,
    Layers,
    LinkedSheet,
    Native,
    Maps,
    MapControls,
    Bluetooth,
    Nfc,
    BackgroundLocation,
}

impl Page {
    pub const ALL: [Self; 45] = [
        Self::Bundle,
        Self::Text,
        Self::Styling,
        Self::Buttons,
        Self::Inputs,
        Self::Choices,
        Self::Calendar,
        Self::Scrolling,
        Self::Adaptive,
        Self::FloatingMap,
        Self::Menus,
        Self::Progress,
        Self::Motion,
        Self::Surface,
        Self::Gestures,
        Self::Reorder,
        Self::Accessibility,
        Self::LongList,
        Self::Dialogs,
        Self::Translations,
        Self::Phone,
        Self::Links,
        Self::Push,
        Self::Activities,
        Self::Account,
        Self::Biometrics,
        Self::Purchases,
        Self::Haptics,
        Self::Network,
        Self::Streaming,
        Self::Work,
        Self::WebSocket,
        Self::Search,
        Self::Photos,
        Self::Camera,
        Self::Media,
        Self::Documents,
        Self::Layers,
        Self::LinkedSheet,
        Self::Native,
        Self::Maps,
        Self::MapControls,
        Self::Bluetooth,
        Self::Nfc,
        Self::BackgroundLocation,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Bundle => "App bundle",
            Self::Text => "Text and images",
            Self::Styling => "Styling and drawing",
            Self::Buttons => "Buttons",
            Self::Inputs => "Text fields",
            Self::Choices => "Switches and pickers",
            Self::Calendar => "Dates and times",
            Self::Scrolling => "Scrolling and grids",
            Self::Adaptive => "Adaptive layout",
            Self::FloatingMap => "Floating map controls",
            Self::Menus => "Search and menus",
            Self::Progress => "Progress and timers",
            Self::Motion => "Motion",
            Self::Surface => "Color balance",
            Self::Gestures => "Gestures",
            Self::Reorder => "Reorder a list",
            Self::Accessibility => "Accessibility",
            Self::LongList => "Long list",
            Self::Dialogs => "Dialogs and sheets",
            Self::Translations => "Translations",
            Self::Phone => "Phone features",
            Self::Links => "App links",
            Self::Push => "Push notifications",
            Self::Activities => rust_native_phone::platform! {
                ios => "Live Activities",
                android => "Ongoing notifications",
            },
            Self::Account => "Sign-in and preferences",
            Self::Biometrics => "Biometrics",
            Self::Purchases => "Purchases and subscriptions",
            Self::Haptics => "Haptics",
            Self::Network => "Network and threads",
            Self::Streaming => "Streaming and cancellation",
            Self::Work => "Async and background jobs",
            Self::WebSocket => "WebSockets",
            Self::Search => "Data from a server",
            Self::Photos => "Pictures from the web",
            Self::Camera => "Photo library and camera",
            Self::Media => "Audio and video",
            Self::Documents => "Documents",
            Self::Layers => "Layers and draggable sheets",
            Self::LinkedSheet => "Linked sheet",
            Self::Native => "Your own native views",
            Self::Maps => "Maps and location",
            Self::MapControls => "Map controls",
            Self::Bluetooth => "Bluetooth accessories",
            Self::Nfc => "NFC tags",
            Self::BackgroundLocation => "Background location",
        }
    }
}

/// The part of crates.io's answer that the app shows.
#[derive(Debug, Deserialize)]
pub struct Crates {
    pub crates: Vec<Crate>,
}

#[derive(Debug, Deserialize)]
pub struct Crate {
    pub name: String,
    pub description: Option<String>,
    pub downloads: u64,
}

/// A photo on picsum.photos.
#[derive(Debug, Deserialize)]
pub struct WebPhoto {
    pub id: String,
    pub author: String,
}

impl WebPhoto {
    /// The address of a copy with this many pixels.
    pub fn address(&self, width: u32, height: u32) -> String {
        format!("https://picsum.photos/id/{}/{width}/{height}", self.id)
    }
}

const PHOTOS: &str = "https://picsum.photos/v2/list?page=2&limit=60";

/// Look for crates by a word.
fn search(word: &str) -> Request {
    let word: String = word.chars().filter(char::is_ascii_alphanumeric).collect();
    Request::get(format!(
        "https://crates.io/api/v1/crates?per_page=20&q={word}"
    ))
    .header("User-Agent", "rust-native-phone gallery")
    .timeout(Duration::from_secs(10))
}

#[derive(Debug)]
pub struct State {
    pub layers: crate::layers::State,
    pub sheet_demo: crate::sheet::State,
    pub floating_map: crate::floating_map::State,
    pub links: crate::links::State,
    pub account: crate::account::Account,
    pub biometrics: crate::biometrics::State,
    pub purchases: crate::purchases::Store,
    pub open: Option<Page>,
    pub translations: crate::translations::State,
    pub log: String,
    pub presses: u32,
    pub name: String,
    pub email: String,
    pub password: String,
    pub amount: String,
    pub notes: String,
    pub airplane: bool,
    pub volume: f64,
    pub rating: f64,
    pub size: usize,
    pub theme: usize,
    pub blurred: bool,
    pub blur_panel: bool,
    pub date: Date,
    pub controls: crate::controls::Demo,
    pub metric: Option<crate::adaptive::Metric>,
    pub progress: f32,
    pub motion: crate::motion::Demo,
    pub warm: bool,
    pub gestures: crate::gestures::Demo,
    pub accessibility: crate::accessibility::Demo,
    pub rows: u32,
    pub refreshing: bool,
    pub sheet: bool,
    pub second_sheet: bool,
    pub times_opened: u32,
    pub measuring: Option<Measure>,
    pub word: String,
    pub found: Query<Crates>,
    pub streaming: crate::streaming::State,
    pub work: crate::work::State,
    pub web_socket: crate::web_socket::State,
    pub media: crate::media::State,
    pub photos: Query<Vec<WebPhoto>>,
    pub photo: Option<Photo>,
    pub documents: crate::documents::State,
    pub push: crate::push::State,
    pub activities: crate::activities::State,
    pub maps: crate::maps::State,
    pub map_controls: crate::map_controls::Demo,
    pub radios: crate::radios::State,
    pub background_location: crate::background_location::Demo,
}

/// A speed test that is under way.
#[derive(Debug)]
pub struct Measure {
    started: Instant,
    pub left: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            layers: crate::layers::State::default(),
            sheet_demo: crate::sheet::State::default(),
            floating_map: crate::floating_map::State::default(),
            links: crate::links::State::default(),
            open: None,
            account: crate::account::Account::default(),
            biometrics: crate::biometrics::State::default(),
            purchases: crate::purchases::Store::default(),
            translations: crate::translations::State::default(),
            log: "Nothing yet".into(),
            presses: 0,
            name: String::new(),
            email: String::new(),
            password: String::new(),
            amount: String::new(),
            notes: String::new(),
            airplane: false,
            volume: 40.0,
            rating: 3.0,
            size: 1,
            theme: 0,
            blurred: false,
            blur_panel: false,
            date: Date {
                year: 2026,
                month: 12,
                day: 24,
            },
            progress: 0.3,
            motion: crate::motion::Demo::default(),
            warm: false,
            gestures: crate::gestures::Demo::default(),
            accessibility: crate::accessibility::Demo::default(),
            controls: crate::controls::Demo::default(),
            metric: None,
            rows: 5000,
            refreshing: false,
            sheet: false,
            second_sheet: false,
            times_opened: 1,
            measuring: None,
            word: "serde".into(),
            found: Query::new(),
            streaming: crate::streaming::State::default(),
            work: crate::work::State::default(),
            web_socket: crate::web_socket::State::default(),
            media: crate::media::State::default(),
            photos: Query::new(),
            photo: None,
            documents: crate::documents::State::default(),
            push: crate::push::State::default(),
            activities: crate::activities::State::default(),
            maps: crate::maps::State::default(),
            map_controls: crate::map_controls::Demo::default(),
            radios: crate::radios::State::default(),
            background_location: crate::background_location::Demo::default(),
        }
    }
}

#[derive(Debug)]
pub enum Msg {
    Layers(crate::layers::Message),
    Swatches(crate::sheet::Message),
    FloatingMap(crate::floating_map::Msg),
    Link(String),
    PreviewLink(String),
    Maps(crate::maps::Msg),
    MapControls(crate::map_controls::Edit),
    Radio(crate::radios::Msg),
    BackgroundLocation(crate::background_location::Step),
    Account(crate::account::Action),
    Biometrics(crate::biometrics::Msg),
    Purchases(crate::purchases::Action),
    Open(Page),
    Back,
    Press,
    #[cfg(debug_assertions)]
    RestorePresses(u32),
    Name(String),
    Email(String),
    Password(String),
    Amount(String),
    Notes(String),
    Airplane(bool),
    Volume(f64),
    Rating(f64),
    Size(usize),
    Theme(usize),
    ToggleImageBlur,
    PanelBlur(bool),
    Date(Date),
    Controls(crate::controls::Edit),
    Metric(Option<crate::adaptive::Metric>),
    StartProgress,
    Motion(crate::motion::Msg),
    SwapBalance,
    Gestures(crate::gestures::Msg),
    Accessibility(crate::accessibility::Msg),
    Tick,
    Refresh,
    Refreshed,
    AddRow,
    StartMeasure,
    Measure,
    KeepSecret,
    ReadSecret,
    ForgetSecret,
    Alert,
    Ask,
    AskMany,
    Translations(crate::translations::Msg),
    Answer(&'static str),
    Sheet(bool),
    SecondSheet(bool),
    Haptic(Haptic),
    Copy,
    Paste,
    Pasted(Option<String>),
    Share,
    Notify,
    Notified(bool),
    CancelNotification,
    Push(crate::push::Msg),
    Activities(crate::activities::Action),
    OpenUrl(&'static str),
    Opened(bool),
    Fetch(&'static str),
    Fetched(Result<Response, FetchError>),
    Streaming(crate::streaming::Msg),
    Work(crate::work::Msg),
    WebSocket(crate::web_socket::Msg),
    Media(crate::media::Msg),
    Word(String),
    Search,
    Found(Answer<Crates>),
    LoadPhotos,
    Photos(Answer<Vec<WebPhoto>>),
    PickPhoto,
    TakePhoto,
    GotPhoto(Result<Photo, PhotoError>),
    Documents(crate::documents::Msg),
    Compute,
    Computed(u64),
    Lifecycle(Lifecycle),
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Maps(msg) => crate::maps::update(&mut s.maps, msg, commands),
        Msg::MapControls(edit) => s.map_controls.update(edit),
        Msg::Documents(msg) => crate::documents::update(&mut s.documents, msg, commands),
        Msg::Radio(msg) => s.radios.update(s.open, msg, commands),
        Msg::PreviewLink(url) => s.links.preview = url,
        Msg::Link(url) => {
            if let Some(id) = crate::links::item(&url) {
                update(s, Msg::Back, commands);
                s.open = Some(Page::Links);
                s.links.received = Some(id);
            }
        }
        Msg::BackgroundLocation(step) => s.background_location.advance(step),
        Msg::Account(action) => crate::account::update(&mut s.account, action, commands),
        Msg::Biometrics(msg) => s.biometrics.update(msg, commands),
        Msg::Purchases(action) => s.purchases.update(action, commands),
        Msg::Open(page) => {
            s.open = Some(page);
            if page == Page::Maps {
                s.maps = crate::maps::State::default();
            }
            s.log = "Nothing yet".into();
            if page == Page::Push {
                crate::push::update(&mut s.push, crate::push::Msg::ReadPermission, commands);
            }
            if page == Page::Activities {
                crate::activities::refresh(&mut s.activities, commands);
            }
            if page == Page::Search && s.found.data().is_none() {
                s.found.fetch(search(&s.word), commands, Msg::Found);
            }
            if page == Page::Photos && s.photos.data().is_none() {
                s.photos.fetch(Request::get(PHOTOS), commands, Msg::Photos);
            }
        }
        Msg::Push(message) => crate::push::update(&mut s.push, message, commands),
        Msg::Translations(msg) => crate::translations::update(&mut s.translations, msg, commands),
        Msg::Layers(message) => s.layers.update(message),
        Msg::Swatches(message) => s.sheet_demo.update(message),
        Msg::FloatingMap(message) => s.floating_map.update(message),
        Msg::Motion(msg) => s.motion.update(msg),
        Msg::SwapBalance => s.warm = !s.warm,
        Msg::Gestures(msg) => s.gestures.update(msg),
        Msg::Accessibility(msg) => s.accessibility.update(msg, commands),
        Msg::Controls(edit) => crate::controls::update(&mut s.controls, edit, commands),
        Msg::Metric(metric) => s.metric = metric,
        Msg::Back => match s.open.take() {
            Some(Page::Adaptive) => s.metric = None,
            Some(Page::FloatingMap) => s.floating_map = crate::floating_map::State::default(),
            Some(Page::Biometrics) => s.biometrics.close(commands),
            Some(Page::Streaming) => s.streaming.cancel(commands),
            Some(Page::Work) => s.work.cancel(commands),
            Some(Page::WebSocket) => s.web_socket.cancel(commands),
            Some(Page::Media) => s.media = crate::media::State::default(),
            Some(Page::Search) => s.found.cancel(commands),
            Some(Page::Bluetooth | Page::Nfc) => s.radios.close(commands),
            _ => {}
        },
        Msg::Streaming(msg) => s.streaming.update(msg, commands),
        Msg::Work(msg) => s.work.update(msg, commands),
        Msg::WebSocket(msg) => s.web_socket.update(msg, commands),
        Msg::Media(msg) => s.media.update(msg, commands),
        Msg::Press => s.presses += 1,
        #[cfg(debug_assertions)]
        Msg::RestorePresses(count) => {
            s.open = Some(Page::Buttons);
            s.presses = count;
        }
        Msg::Name(text) => s.name = text,
        Msg::Email(text) => s.email = text,
        Msg::Password(text) => s.password = text,
        Msg::Amount(text) => {
            if text.chars().all(|c| c.is_ascii_digit()) && text.len() <= 5 {
                s.amount = text;
            }
        }
        Msg::Notes(text) => s.notes = text,
        Msg::Airplane(on) => s.airplane = on,
        Msg::Volume(value) => s.volume = value,
        Msg::Rating(value) => s.rating = value,
        Msg::Size(index) => s.size = index,
        Msg::Theme(index) => crate::styling::appearance(s, index, commands),
        Msg::ToggleImageBlur => s.blurred = !s.blurred,
        Msg::PanelBlur(on) => s.blur_panel = on,
        Msg::Date(date) => s.date = date,
        Msg::StartProgress => {
            s.progress = 0.0;
            commands.after(Duration::from_millis(100), Msg::Tick);
        }
        Msg::Tick => {
            s.progress = (s.progress + 0.05).min(1.0);
            if s.progress < 1.0 {
                commands.after(Duration::from_millis(100), Msg::Tick);
            }
        }
        Msg::Refresh => {
            s.refreshing = true;
            commands.after(Duration::from_millis(1200), Msg::Refreshed);
        }
        Msg::Refreshed => {
            s.refreshing = false;
            s.rows += 1;
        }
        Msg::AddRow => s.rows += 1,
        Msg::StartMeasure => {
            s.measuring = Some(Measure {
                started: Instant::now(),
                left: ROUNDS,
            });
            commands.after(Duration::ZERO, Msg::Measure);
        }
        Msg::Measure => {
            let Some(measure) = &mut s.measuring else {
                return;
            };
            measure.left -= 1;
            if measure.left > 0 {
                commands.after(Duration::ZERO, Msg::Measure);
                return;
            }
            let each = measure.started.elapsed() / ROUNDS;
            println!("{} rows: {each:?} per update", s.rows);
            commands.alert(
                format!("{each:.1?} per update"),
                format!("Average of {ROUNDS} updates with {} rows.", s.rows),
            );
            s.measuring = None;
        }
        Msg::KeepSecret => s.log = outcome(secrets::set(SECRET, "s3cr3t"), "Kept"),
        Msg::ForgetSecret => s.log = outcome(secrets::remove(SECRET), "Forgotten"),
        Msg::ReadSecret => {
            s.log = match secrets::get(SECRET) {
                Ok(Some(secret)) => format!("The secret is {secret}"),
                Ok(None) => "There is no secret".into(),
                Err(error) => format!("Failed: {error}"),
            };
        }
        Msg::Alert => commands.alert("Saved", "Your changes are on this phone."),
        Msg::Ask => commands.confirm(
            Confirm::new("Delete the draft?")
                .message("You can't undo this.")
                .choice("Delete", Role::Destructive, Msg::Answer("Deleted"))
                .on_cancel(Msg::Answer("Kept")),
        ),
        Msg::AskMany => commands.confirm(
            Confirm::new("Move to")
                .choice("Inbox", Role::Normal, Msg::Answer("Inbox"))
                .choice("Archive", Role::Normal, Msg::Answer("Archive"))
                .choice("Trash", Role::Destructive, Msg::Answer("Trash"))
                .on_cancel(Msg::Answer("Stayed")),
        ),
        Msg::Answer(answer) => s.log = answer.into(),
        Msg::Sheet(open) => {
            s.sheet = open;
            s.second_sheet &= open;
        }
        Msg::SecondSheet(open) => s.second_sheet = open,
        Msg::Haptic(haptic) => {
            commands.haptic(haptic);
            s.log = format!("Played {haptic:?}");
        }
        Msg::Copy => {
            commands.copy("Copied from Rust");
            s.log = "Copied".into();
        }
        Msg::Paste => commands.paste(Msg::Pasted),
        Msg::Pasted(text) => s.log = text.unwrap_or_else(|| "The clipboard is empty".into()),
        Msg::Share => commands.share("Sent from a Rust app"),
        Msg::Activities(action) => crate::activities::update(&mut s.activities, action, commands),
        Msg::Notify => {
            let soon = Notification::new("gallery", "Hello from Rust")
                .body("This also shows when the app is closed.")
                .after(Duration::from_secs(5));
            commands.notify(soon, Msg::Notified);
        }
        Msg::Notified(true) => s.log = "It shows in 5 seconds".into(),
        Msg::Notified(false) => s.log = "Notifications are off".into(),
        Msg::CancelNotification => {
            commands.cancel_notification("gallery");
            s.log = "Taken back".into();
        }
        Msg::OpenUrl(url) => commands.open_url(url, Msg::Opened),
        Msg::Opened(opened) => {
            s.log = if opened {
                "Opened"
            } else {
                "Nothing can open that"
            }
            .into();
        }
        Msg::Fetch(url) => {
            s.log = "Loading…".into();
            commands.fetch(
                Request::get(url).header("Accept", "application/json"),
                Msg::Fetched,
            );
        }
        Msg::Fetched(Ok(response)) => {
            let text = response.text();
            let start: String = text.chars().take(120).collect();
            s.log = format!("{} · {start}", response.status);
        }
        Msg::Fetched(Err(error)) => s.log = format!("Failed: {error}"),
        Msg::Word(word) => s.word = word,
        Msg::Search => {
            commands.hide_keyboard();
            s.found.fetch(search(&s.word), commands, Msg::Found);
        }
        Msg::Found(answer) => {
            s.found.receive(answer);
        }
        Msg::LoadPhotos => s.photos.fetch(Request::get(PHOTOS), commands, Msg::Photos),
        Msg::Photos(answer) => {
            s.photos.receive(answer);
        }
        Msg::PickPhoto => commands.pick_photo(Msg::GotPhoto),
        Msg::TakePhoto => commands.take_photo(Msg::GotPhoto),
        Msg::GotPhoto(Ok(photo)) => {
            let size = fs::metadata(photo.path()).map_or(0, |about| about.len());
            s.log = format!("A JPEG of {} KB", size / 1000);
            s.photo = Some(photo);
        }
        Msg::GotPhoto(Err(PhotoError::Cancelled)) => s.log = "You changed your mind".into(),
        Msg::GotPhoto(Err(error)) => s.log = format!("Failed: {error}"),
        Msg::Compute => {
            s.log = "Counting…".into();
            commands.run(|| {
                thread::sleep(Duration::from_millis(600));
                Msg::Computed((1..=1_000_000_u64).sum())
            });
        }
        Msg::Computed(sum) => s.log = format!("The sum is {sum}"),
        Msg::Lifecycle(Lifecycle::Foreground) => s.times_opened += 1,
        Msg::Lifecycle(Lifecycle::Background) => s.radios.close(commands),
    }
}

fn outcome(result: Result<(), SecretError>, done: &str) -> String {
    result.map_or_else(|error| format!("Failed: {error}"), |()| done.to_owned())
}
