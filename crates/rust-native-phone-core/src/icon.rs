/// An icon drawn by the platform: SF Symbols on iOS, Material Symbols on Android.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Icon {
    /// A plus.
    Add,
    /// The platform's bell icon.
    Bell,
    /// The platform's bookmark icon.
    Bookmark,
    /// The platform's calendar icon.
    Calendar,
    /// The platform's camera icon.
    Camera,
    /// The platform's chart icon.
    Chart,
    /// The platform's check icon.
    Check,
    /// The platform's checklist icon.
    Checklist,
    /// An arrow pointing right.
    ChevronRight,
    /// An empty circle.
    Circle,
    /// A filled circle with a checkmark.
    CircleCheck,
    /// The platform's clock icon.
    Clock,
    /// The platform's close icon.
    Close,
    /// The platform's copy icon.
    Copy,
    /// The platform's delete icon.
    Delete,
    /// The platform's download icon.
    Download,
    /// The platform's edit icon.
    Edit,
    /// The platform's folder icon.
    Folder,
    /// The platform's globe icon.
    Globe,
    /// The platform's heart icon.
    Heart,
    /// The platform's home icon.
    Home,
    /// The platform's info icon.
    Info,
    /// The platform's link icon.
    Link,
    /// The platform's list icon.
    List,
    /// The platform's location icon.
    Location,
    /// The platform's lock icon.
    Lock,
    /// The platform's mail icon.
    Mail,
    /// The platform's moon icon.
    Moon,
    /// Three dots.
    More,
    /// The platform's pause icon.
    Pause,
    /// The platform's person icon.
    Person,
    /// The platform's phone icon.
    Phone,
    /// The platform's photo icon.
    Photo,
    /// The platform's play icon.
    Play,
    /// The platform's refresh icon.
    Refresh,
    /// The platform's search icon.
    Search,
    /// The platform's send icon.
    Send,
    /// The platform's settings icon.
    Settings,
    /// The platform's share icon.
    Share,
    /// The platform's star icon.
    Star,
    /// The platform's sun icon.
    Sun,
    /// The platform's sliders icon.
    Sliders,
    /// The platform's warning icon.
    Warning,
    /// Any [SF Symbol](https://developer.apple.com/sf-symbols/) by name. Doesn't exist in Android builds.
    #[cfg(not(target_os = "android"))]
    Symbol(&'static str),
    /// A drawable from the app's `android/res` folder by name. Doesn't exist in iOS builds.
    #[cfg(not(target_os = "ios"))]
    Drawable(&'static str),
}

impl Icon {
    /// The SF Symbol for this icon.
    #[cfg(not(target_os = "android"))]
    #[must_use]
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "plus",
            Self::Bell => "bell",
            Self::Bookmark => "bookmark",
            Self::Calendar => "calendar",
            Self::Camera => "camera",
            Self::Chart => "chart.bar",
            Self::Check => "checkmark",
            Self::Checklist => "checklist",
            Self::ChevronRight => "chevron.right",
            Self::Circle => "circle",
            Self::CircleCheck => "checkmark.circle.fill",
            Self::Clock => "clock",
            Self::Close => "xmark",
            Self::Copy => "doc.on.doc",
            Self::Delete => "trash",
            Self::Download => "arrow.down.circle",
            Self::Edit => "pencil",
            Self::Folder => "folder",
            Self::Globe => "globe",
            Self::Heart => "heart",
            Self::Home => "house",
            Self::Info => "info.circle",
            Self::Link => "link",
            Self::List => "list.bullet",
            Self::Location => "location",
            Self::Lock => "lock",
            Self::Mail => "envelope",
            Self::Moon => "moon",
            Self::More => "ellipsis",
            Self::Pause => "pause.fill",
            Self::Person => "person",
            Self::Phone => "phone",
            Self::Photo => "photo",
            Self::Play => "play.fill",
            Self::Refresh => "arrow.clockwise",
            Self::Search => "magnifyingglass",
            Self::Send => "paperplane",
            Self::Settings => "gearshape",
            Self::Share => "square.and.arrow.up",
            Self::Star => "star",
            Self::Sun => "sun.max",
            Self::Sliders => "slider.horizontal.3",
            Self::Warning => "exclamationmark.triangle",
            Self::Symbol(name) => name,
            #[cfg(not(target_os = "ios"))]
            Self::Drawable(_) => "questionmark",
        }
    }

    /// The Android drawable for this icon.
    #[cfg(not(target_os = "ios"))]
    #[must_use]
    pub fn drawable(self) -> &'static str {
        match self {
            Self::Add => "rnp_add",
            Self::Bell => "rnp_notifications",
            Self::Bookmark => "rnp_bookmark",
            Self::Calendar => "rnp_calendar_today",
            Self::Camera => "rnp_photo_camera",
            Self::Chart => "rnp_bar_chart",
            Self::Check => "rnp_check",
            Self::Checklist => "rnp_checklist",
            Self::ChevronRight => "rnp_chevron_right",
            Self::Circle => "rnp_circle",
            Self::CircleCheck => "rnp_check_circle",
            Self::Clock => "rnp_schedule",
            Self::Close => "rnp_close",
            Self::Copy => "rnp_content_copy",
            Self::Delete => "rnp_delete",
            Self::Download => "rnp_download",
            Self::Edit => "rnp_edit",
            Self::Folder => "rnp_folder",
            Self::Globe => "rnp_public",
            Self::Heart => "rnp_favorite",
            Self::Home => "rnp_home",
            Self::Info => "rnp_info",
            Self::Link => "rnp_link",
            Self::List => "rnp_format_list_bulleted",
            Self::Location => "rnp_location_on",
            Self::Lock => "rnp_lock",
            Self::Mail => "rnp_mail",
            Self::Moon => "rnp_dark_mode",
            Self::More => "rnp_more_vert",
            Self::Pause => "rnp_pause",
            Self::Person => "rnp_person",
            Self::Phone => "rnp_call",
            Self::Photo => "rnp_image",
            Self::Play => "rnp_play_arrow",
            Self::Refresh => "rnp_refresh",
            Self::Search => "rnp_search",
            Self::Send => "rnp_send",
            Self::Settings => "rnp_settings",
            Self::Share => "rnp_share",
            Self::Star => "rnp_star",
            Self::Sun => "rnp_light_mode",
            Self::Sliders => "rnp_tune",
            Self::Warning => "rnp_warning",
            Self::Drawable(name) => name,
            #[cfg(not(target_os = "android"))]
            Self::Symbol(_) => "rnp_info",
        }
    }
}

#[cfg(all(feature = "serde", not(target_os = "ios")))]
impl serde::Serialize for Icon {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.drawable())
    }
}
