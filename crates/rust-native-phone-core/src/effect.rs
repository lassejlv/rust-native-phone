use std::{
    error::Error,
    fmt,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use crate::{Notification, NotificationPermission, Photo, PhotoError, Role};

/// Pairs a finished effect with the message it should send.
pub type Token = u32;

pub(crate) fn next_token() -> Token {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Something for the platform to do outside the view tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    /// Sent back with the [`Reply`].
    pub token: Token,
    /// What to do.
    pub kind: EffectKind,
}

/// The kinds of effects a platform can carry out.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum EffectKind {
    /// Ask or tell the user something. Replies with [`Reply::Index`] or [`Reply::Cancelled`].
    Dialog(Dialog),
    /// Tap the user's finger.
    Haptic(Haptic),
    /// Ask the screen reader to speak a short message.
    Announce(String),
    /// Control the player with this view key.
    #[cfg(feature = "media")]
    Media(String, crate::MediaCommand),
    /// Change the app's light or dark appearance.
    Appearance(crate::Appearance),
    /// Put text on the clipboard.
    Copy(String),
    /// Read text from the clipboard. Replies with [`Reply::Text`].
    Paste,
    /// Open a link in the app that handles it. Replies with [`Reply::Flag`].
    OpenUrl(String),
    /// Present an HTTPS page in the app. Replies with [`Reply::Flag`].
    OpenWebPage(String),
    /// Request a browser or native credential, or check one.
    SignIn(crate::SignInRequest),
    /// Check a local authentication policy without prompting.
    AuthenticationAvailability(crate::AuthenticationPolicy),
    /// Ask the system to verify the device owner.
    Authenticate {
        /// Which methods the system may accept.
        policy: crate::AuthenticationPolicy,
        /// Localized explanation of why the app is asking.
        reason: String,
    },
    /// Dismiss this local authentication prompt.
    CancelAuthentication(Token),
    /// Query or interact with the app store.
    Store(crate::StoreRequest),
    /// Read a typed value from the app's preferences.
    ReadPreference(String),
    /// Hand text to another app.
    Share(String),
    /// Send an HTTP request. Replies with [`Reply::Response`].
    Fetch(Request),
    /// Send a request for lines. Replies with headers, chunks and completion or an error.
    StreamLines(Request),
    /// Stop the network task for this token.
    CancelRequest(Token),
    /// Open, write or close a secure WebSocket.
    WebSocket(crate::SocketOperation),
    /// Wait. Replies with [`Reply::Done`].
    After(Duration),
    /// Ask the OS to run the registered job no sooner than this delay.
    #[cfg(feature = "background-jobs")]
    ScheduleJob(Duration),
    /// Cancel a queued or running background job.
    #[cfg(feature = "background-jobs")]
    CancelJob,
    /// Close the keyboard.
    HideKeyboard,
    /// Show a notification at its time. Replies with [`Reply::Flag`].
    Notify(Notification),
    /// Take back the notification with this name.
    CancelNotification(String),
    /// Read the current [`Reply::NotificationPermission`] without prompting.
    NotificationPermission,
    /// Ask for permission without scheduling a notification.
    RequestNotificationPermission,
    /// Register with the push service. Results arrive through `App::on_push`.
    RegisterPush {
        /// At launch, skip registration silently if permission is missing.
        at_launch: bool,
    },
    /// Manage a Live Activity. Lists reply with [`Reply::Activities`], changes with [`Reply::Activity`].
    #[cfg(not(target_os = "android"))]
    Activity(crate::ActivityOperation),
    /// Look up an Android notification. Replies with [`Reply::OngoingProgress`].
    #[cfg(not(target_os = "ios"))]
    OngoingProgress(String),
    /// Let the user pick a photo. Replies with [`Reply::Photo`].
    PickPhoto,
    /// Let the user take a photo. Replies with [`Reply::Photo`].
    TakePhoto,
    /// Import selected files. Replies with [`Reply::Documents`].
    PickDocuments(crate::DocumentPicker),
    /// Save a copy. Replies with [`Reply::DocumentExported`].
    ExportDocument(crate::DocumentExport),
    /// Check foreground location permission without prompting.
    LocationPermission,
    /// Request a single position with a timeout.
    Location(Duration),
    /// A foreground Bluetooth or NFC operation.
    Radio(crate::RadioRequest),
    /// Inspect or change an app-wide location session or geofence.
    BackgroundLocation(crate::BackgroundLocationOperation),
    /// Show a short message at the bottom of the screen. Doesn't exist in iOS builds.
    #[cfg(not(target_os = "ios"))]
    Toast(String),
}

impl EffectKind {
    /// Whether the app waits for what comes back.
    pub(crate) fn has_reply(&self) -> bool {
        match self {
            Self::Dialog(dialog) => !dialog.choices.is_empty(),
            Self::WebSocket(operation) => matches!(operation, crate::SocketOperation::Open(_)),
            #[cfg(feature = "background-jobs")]
            Self::ScheduleJob(_) | Self::CancelJob => true,
            #[cfg(feature = "media")]
            Self::Media(..) => false,
            Self::Radio(request) => !matches!(
                request,
                crate::RadioRequest::CloseBle | crate::RadioRequest::CancelNdef
            ),
            Self::Store(request) => !matches!(request, crate::StoreRequest::Observe),
            #[cfg(not(target_os = "android"))]
            Self::Activity(_) => true,
            #[cfg(not(target_os = "ios"))]
            Self::OngoingProgress(_) => true,
            Self::Paste
            | Self::OpenUrl(_)
            | Self::OpenWebPage(_)
            | Self::SignIn(_)
            | Self::AuthenticationAvailability(_)
            | Self::Authenticate { .. }
            | Self::ReadPreference(_)
            | Self::Fetch(_)
            | Self::StreamLines(_)
            | Self::After(_)
            | Self::Notify(_)
            | Self::NotificationPermission
            | Self::RequestNotificationPermission
            | Self::LocationPermission
            | Self::Location(_)
            | Self::BackgroundLocation(_)
            | Self::PickPhoto
            | Self::PickDocuments(_)
            | Self::ExportDocument(_)
            | Self::TakePhoto => true,
            Self::Haptic(_)
            | Self::Announce(_)
            | Self::Appearance(_)
            | Self::CancelRequest(_)
            | Self::CancelAuthentication(_)
            | Self::Copy(_)
            | Self::Share(_)
            | Self::HideKeyboard
            | Self::RegisterPush { .. }
            | Self::CancelNotification(_) => false,
            #[cfg(not(target_os = "ios"))]
            Self::Toast(_) => false,
        }
    }
}

/// What came back from an effect.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Answer from StoreKit or Google Play.
    Store(crate::StoreReply),
    /// It happened.
    Done,
    /// Whether the scheduler accepted a request, not the work's eventual result.
    #[cfg(feature = "background-jobs")]
    Job(Result<(), crate::JobError>),
    /// The user backed out.
    Cancelled,
    /// The user picked the choice at this position.
    Index(usize),
    /// Text, if there was any.
    Text(Option<String>),
    /// Whether it worked.
    Flag(bool),
    /// Whether the policy can be attempted. This never authenticates the user.
    AuthenticationAvailability(Result<(), crate::AuthenticationError>),
    /// Terminal result of a local authentication prompt.
    Authentication(Result<(), crate::AuthenticationError>),
    /// The current authorization for showing notifications.
    NotificationPermission(NotificationPermission),
    /// The answer to an HTTP request.
    Response(Result<Response, FetchError>),
    /// More bytes from a line stream. A chunk needn't end on a UTF-8 or line boundary.
    Chunk(Vec<u8>),
    /// A WebSocket connection, message or terminal event.
    WebSocket(crate::SocketEvent),
    /// The photo the user picked or took.
    Photo(Result<Photo, PhotoError>),
    /// Private copies of the selected files, in picker order.
    Documents(Result<Vec<crate::Document>, crate::DocumentError>),
    /// Whether the system saved a copy.
    DocumentExported(Result<(), crate::DocumentError>),
    /// The id of the activity started, updated or ended.
    #[cfg(not(target_os = "android"))]
    Activity(Result<String, String>),
    /// Live Activities for the configured Swift attributes type.
    #[cfg(not(target_os = "android"))]
    Activities(Result<Vec<crate::LiveActivity>, String>),
    /// Current Android ongoing notification progress, if it is still visible.
    #[cfg(not(target_os = "ios"))]
    OngoingProgress(Option<u8>),
    /// Current foreground permission.
    LocationPermission(crate::LocationPermission),
    /// A single position or why it couldn't be obtained.
    Location(Result<crate::Coordinate, crate::LocationError>),
    /// One foreground position including its horizontal accuracy estimate.
    LocationFix(Result<crate::LocationFix, crate::LocationError>),
    /// A Bluetooth or NFC answer. Connection events share the original token.
    Radio(Result<crate::RadioReply, crate::RadioError>),
    /// Current session and regions, or why the operation failed.
    BackgroundLocation(crate::BackgroundLocationResult),
    /// Raw browser callback, checked by the sign-in command before delivery.
    BrowserSignIn(Result<crate::BrowserLink, crate::SignInError>),
    /// Credential from Apple's authorization controller.
    #[cfg(not(target_os = "android"))]
    AppleSignIn(Result<crate::AppleCredential, crate::SignInError>),
    /// Result of asking Apple about an earlier sign-in.
    #[cfg(not(target_os = "android"))]
    AppleCredentialState(Result<crate::AppleCredentialState, crate::SignInError>),
    /// ID token from Credential Manager.
    #[cfg(not(target_os = "ios"))]
    GoogleSignIn(Result<crate::GoogleCredential, crate::SignInError>),
    /// Saved value, if present and supported.
    Preference(Option<crate::Preference>),
}

/// A button in a dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Choice {
    /// The words on it.
    pub title: String,
    /// What it does to data.
    pub role: Role,
}

/// A question or message on top of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Dialog {
    /// The question.
    pub title: String,
    /// What the user needs to know to answer.
    pub message: String,
    /// The answers.
    pub choices: Vec<Choice>,
    /// The button that backs out.
    pub cancel: String,
}

/// A short vibration with a meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Haptic {
    /// A choice changed.
    Selection,
    /// Something light landed.
    Light,
    /// Something heavy landed.
    Heavy,
    /// It worked.
    Success,
    /// Careful.
    Warning,
    /// It failed.
    Error,
}

/// The kind of HTTP request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Method {
    /// Read something.
    Get,
    /// Send something.
    Post,
    /// Replace something.
    Put,
    /// Change part of something.
    Patch,
    /// Remove something.
    Delete,
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        })
    }
}

/// An HTTP request sent with the platform's own networking.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// The kind of request.
    pub method: Method,
    /// Where to send it.
    pub url: String,
    /// Header names and values.
    pub headers: Vec<(String, String)>,
    /// The content to send, if any.
    pub body: Vec<u8>,
    /// How long the server may stay silent before the request fails.
    pub timeout: Duration,
}

impl fmt::Debug for Request {
    /// Leaves out header values and the body, which can hold passwords and tokens.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("headers", &names)
            .field("body_length", &self.body.len())
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl Request {
    /// How long a server may stay silent unless the request says otherwise.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// Start a request.
    pub fn new(method: Method, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: Vec::new(),
            body: Vec::new(),
            timeout: Self::PATIENCE,
        }
    }

    /// Read from `url`.
    pub fn get(url: impl Into<String>) -> Self {
        Self::new(Method::Get, url)
    }

    /// Send something to `url`. Add it with [`body`](Self::body) or [`json`](Self::json).
    pub fn post(url: impl Into<String>) -> Self {
        Self::new(Method::Post, url)
    }

    /// Add a header.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Prove who the user is with a token. Keep the token in `secrets`.
    #[must_use]
    pub fn bearer(self, token: &str) -> Self {
        self.header("Authorization", format!("Bearer {token}"))
    }

    /// Set the content to send.
    #[must_use]
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Send a value as JSON.
    ///
    /// # Panics
    ///
    /// If the value can't be written as JSON, such as a map whose keys aren't text.
    #[cfg(feature = "json")]
    #[must_use]
    pub fn json(self, value: &impl serde::Serialize) -> Self {
        let body = serde_json::to_vec(value).expect("the value can be written as JSON");
        self.header("Content-Type", "application/json").body(body)
    }

    /// Set how long the server may stay silent before the request fails. The default is 30
    /// seconds.
    #[must_use]
    pub fn timeout(mut self, silence: Duration) -> Self {
        self.timeout = silence;
        self
    }
}

/// An answer from a server, including error statuses such as 404.
#[derive(Clone, PartialEq, Eq)]
pub struct Response {
    /// The HTTP status code.
    pub status: u16,
    /// Names and values as reported by the platform. It may combine repeated fields.
    pub headers: Vec<(String, String)>,
    /// The content.
    pub body: Vec<u8>,
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("headers", &names)
            .field("body_length", &self.body.len())
            .finish()
    }
}

impl Response {
    /// The first value for this header name, ignoring ASCII case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Whether the status is in the 200s.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Turn an error status such as 404 into an error.
    ///
    /// # Errors
    ///
    /// If the status isn't in the 200s.
    pub fn ok(self) -> Result<Self, FetchError> {
        if self.is_success() {
            Ok(self)
        } else {
            Err(FetchError {
                kind: Problem::Status(self.status),
            })
        }
    }

    /// Read the content as text, replacing anything that isn't UTF-8.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Read the content as JSON.
    ///
    /// # Errors
    ///
    /// If it isn't JSON or doesn't fit the type.
    #[cfg(feature = "json")]
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, FetchError> {
        serde_json::from_slice(&self.body).map_err(|error| FetchError {
            kind: Problem::Content(error.to_string()),
        })
    }
}

/// A request that didn't bring back anything useful.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchError {
    kind: Problem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Problem {
    /// No answer, in the platform's words.
    Connection(String),
    /// An answer with an error status.
    Status(u16),
    /// An answer that didn't make sense.
    Content(String),
}

impl FetchError {
    /// Describe why there was no answer. Platforms do this themselves; it's here for tests.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            kind: Problem::Connection(message.into()),
        }
    }

    /// Describe why an answer didn't make sense, for formats you read yourself.
    pub fn content(message: impl Into<String>) -> Self {
        Self {
            kind: Problem::Content(message.into()),
        }
    }

    /// The error status the server answered with, such as 401 when the user has to sign in.
    #[must_use]
    pub fn status(&self) -> Option<u16> {
        match self.kind {
            Problem::Status(status) => Some(status),
            _ => None,
        }
    }

    /// Whether there was no answer at all, such as when the phone is offline.
    #[must_use]
    pub fn is_connection(&self) -> bool {
        matches!(self.kind, Problem::Connection(_))
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            Problem::Connection(message) => f.write_str(message),
            Problem::Status(status) => write!(f, "the server answered with status {status}"),
            Problem::Content(message) => write!(f, "couldn't read the answer: {message}"),
        }
    }
}

impl Error for FetchError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_and_bodies_stay_out_of_logs() {
        let request = Request::post("https://example.com/login")
            .bearer("s3cr3t")
            .body("password=hunter2");
        let logged = format!("{request:?} {:?}", EffectKind::Fetch(request.clone()));
        assert!(logged.contains("Authorization"));
        assert!(!logged.contains("s3cr3t"));
        assert!(!logged.contains("hunter2"));
    }

    #[test]
    fn error_statuses_become_errors() {
        let response = |status| Response {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        };
        assert!(response(204).ok().is_ok());
        let error = response(401).ok().expect_err("401 is an error");
        assert_eq!(error.status(), Some(401));
        assert!(!error.is_connection());
        assert!(FetchError::new("offline").is_connection());
    }
}
