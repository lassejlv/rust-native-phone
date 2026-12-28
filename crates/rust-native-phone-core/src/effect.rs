use std::{error::Error, fmt, time::Duration};

use crate::Role;

/// Pairs a finished effect with the message it should send.
pub type Token = u32;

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
    /// Put text on the clipboard.
    Copy(String),
    /// Read text from the clipboard. Replies with [`Reply::Text`].
    Paste,
    /// Open a link in the app that handles it. Replies with [`Reply::Flag`].
    OpenUrl(String),
    /// Hand text to another app.
    Share(String),
    /// Send an HTTP request. Replies with [`Reply::Response`].
    Fetch(Request),
    /// Wait. Replies with [`Reply::Done`].
    After(Duration),
    /// Close the keyboard.
    HideKeyboard,
    /// Show a short message at the bottom of the screen. Doesn't exist in iOS builds.
    #[cfg(not(target_os = "ios"))]
    Toast(String),
}

/// What came back from an effect.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// It happened.
    Done,
    /// The user backed out.
    Cancelled,
    /// The user picked the choice at this position.
    Index(usize),
    /// Text, if there was any.
    Text(Option<String>),
    /// Whether it worked.
    Flag(bool),
    /// The answer to an HTTP request.
    Response(Result<Response, FetchError>),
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The kind of request.
    pub method: Method,
    /// Where to send it.
    pub url: String,
    /// Header names and values.
    pub headers: Vec<(String, String)>,
    /// The content to send, if any.
    pub body: Vec<u8>,
}

impl Request {
    /// Start a request.
    pub fn new(method: Method, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// Read from `url`.
    pub fn get(url: impl Into<String>) -> Self {
        Self::new(Method::Get, url)
    }

    /// Send `body` to `url`.
    pub fn post(url: impl Into<String>, body: impl Into<Vec<u8>>) -> Self {
        Self {
            body: body.into(),
            ..Self::new(Method::Post, url)
        }
    }

    /// Add a header.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// An answer from a server, including error statuses such as 404.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// The HTTP status code.
    pub status: u16,
    /// The content.
    pub body: Vec<u8>,
}

impl Response {
    /// Whether the status is in the 200s.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Read the content as text, replacing anything that isn't UTF-8.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A request that never got an answer, such as when the phone is offline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchError {
    message: String,
}

impl FetchError {
    /// Describe what went wrong. Platforms do this themselves; it's here for tests.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for FetchError {}
