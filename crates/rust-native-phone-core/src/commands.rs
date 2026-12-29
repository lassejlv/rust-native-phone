use std::{
    fmt,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use crate::{
    Choice, Dialog, Effect, EffectKind, FetchError, Haptic, Notification, NotificationPermission,
    Photo, PhotoError, Reply, Request, RequestId, Response, Role, StreamEvent, Strings, Token,
    effect::next_token, network::Stream, strings::Catalog,
};

/// Wakes the UI thread so it picks up messages sent from other threads.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

pub(crate) enum Callback<M> {
    Once(Box<dyn FnOnce(Reply) -> Option<M>>),
    Stream(Stream<M>),
    Socket(Box<dyn FnMut(crate::SocketEvent) -> M>),
    Bluetooth(Box<dyn Fn(Result<crate::BleEvent, crate::RadioError>) -> M>),
}

pub(crate) struct Pending<M> {
    pub effect: Effect,
    pub reply: Option<Callback<M>>,
}

/// Collects what should happen after an update, such as dialogs and requests.
pub struct Commands<M> {
    pub(crate) translations: Catalog,
    pub(crate) pending: Vec<Pending<M>>,
    pub(crate) focus: Option<String>,
    pub(crate) accessibility_focus: Option<String>,
    pub(crate) scroll: Option<String>,
    #[cfg(feature = "async")]
    pub(crate) tasks: crate::tasks::Tasks,
    sender: Sender<M>,
}

impl<M> fmt::Debug for Commands<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.pending.iter().map(|pending| &pending.effect.kind))
            .finish()
    }
}

impl<M: 'static> Commands<M> {
    pub(crate) fn new(sender: Sender<M>, translations: Catalog) -> Self {
        Self {
            translations,
            pending: Vec::new(),
            focus: None,
            accessibility_focus: None,
            scroll: None,
            #[cfg(feature = "async")]
            tasks: Default::default(),
            sender,
        }
    }

    pub(crate) fn push(&mut self, kind: EffectKind) {
        self.pending.push(Pending {
            effect: Effect {
                token: next_token(),
                kind,
            },
            reply: None,
        });
    }

    pub(crate) fn ask(
        &mut self,
        kind: EffectKind,
        reply: impl FnOnce(Reply) -> Option<M> + 'static,
    ) -> Token {
        let token = next_token();
        self.pending.push(Pending {
            effect: Effect { token, kind },
            reply: Some(Callback::Once(Box::new(reply))),
        });
        token
    }

    /// Get the current translations, for instance for a dialog or notification.
    #[must_use]
    pub fn strings(&self) -> Strings {
        self.translations.strings()
    }

    /// Switch the app's translations now. `None` follows the device again.
    /// This leaves app state and system-owned UI alone.
    pub fn set_language(&mut self, language: Option<&str>) {
        self.translations.select(language);
    }

    /// Tell the user something. The only button uses the `OK` translation.
    pub fn alert(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push(EffectKind::Dialog(Dialog {
            title: title.into(),
            message: message.into(),
            choices: Vec::new(),
            cancel: self.strings().get("OK").into(),
        }));
    }

    /// Ask the user to choose.
    pub fn confirm(&mut self, confirm: Confirm<M>) {
        let Confirm {
            mut dialog,
            messages,
            cancelled,
            cancel_title,
        } = confirm;
        dialog.cancel = cancel_title.unwrap_or_else(|| self.strings().get("Cancel").into());
        self.ask(EffectKind::Dialog(dialog), move |reply| match reply {
            Reply::Index(index) => messages.into_iter().nth(index),
            _ => cancelled,
        });
    }

    /// Put the insertion point in the text field with this key and open the keyboard.
    pub fn focus(&mut self, key: impl Into<String>) {
        self.focus = Some(key.into());
    }

    /// Ask the screen reader to focus a visible keyed element after rendering.
    /// This doesn't open the keyboard or scroll unmounted list rows into view.
    pub fn accessibility_focus(&mut self, key: impl Into<String>) {
        self.accessibility_focus = Some(key.into());
    }

    /// Request a short screen reader announcement without moving focus.
    pub fn announce(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !text.trim().is_empty() {
            self.push(EffectKind::Announce(text));
        }
    }

    /// Reveal the keyed child in its nearest scroll view or list after rendering.
    ///
    /// The last request wins. An absent key or non-scrolling target does nothing.
    pub fn scroll_to(&mut self, key: impl Into<String>) {
        self.scroll = Some(key.into());
    }

    /// Close the keyboard.
    pub fn hide_keyboard(&mut self) {
        self.push(EffectKind::HideKeyboard);
    }

    /// Tap the user's finger. Nothing happens on a phone that can't, or where the user has
    /// turned touch vibration off.
    pub fn haptic(&mut self, haptic: Haptic) {
        self.push(EffectKind::Haptic(haptic));
    }

    /// Override light or dark mode for this app, or follow the system again.
    pub fn appearance(&mut self, appearance: crate::Appearance) {
        self.push(EffectKind::Appearance(appearance));
    }

    /// Put text on the clipboard.
    pub fn copy(&mut self, text: impl Into<String>) {
        self.push(EffectKind::Copy(text.into()));
    }

    /// Read text from the clipboard. The platform may ask the user first.
    pub fn paste(&mut self, message: impl FnOnce(Option<String>) -> M + 'static) {
        self.ask(EffectKind::Paste, |reply| match reply {
            Reply::Text(text) => Some(message(text)),
            _ => None,
        });
    }

    /// Open a link in the app that handles it. The message says whether one did.
    pub fn open_url(&mut self, url: impl Into<String>, message: impl FnOnce(bool) -> M + 'static) {
        self.ask(EffectKind::OpenUrl(url.into()), |reply| match reply {
            Reply::Flag(opened) => Some(message(opened)),
            _ => None,
        });
    }

    /// Hand text to another app through the platform's share sheet.
    pub fn share(&mut self, text: impl Into<String>) {
        self.push(EffectKind::Share(text.into()));
    }

    /// Send an HTTP request with the platform's own networking. Keep the id to
    /// [cancel it](Self::cancel_request) before the answer arrives.
    pub fn fetch(
        &mut self,
        request: Request,
        message: impl FnOnce(Result<Response, FetchError>) -> M + 'static,
    ) -> RequestId {
        let id = RequestId(next_token());
        self.fetch_request(id, request, message);
        id
    }

    pub(crate) fn fetch_request(
        &mut self,
        id: RequestId,
        request: Request,
        message: impl FnOnce(Result<Response, FetchError>) -> M + 'static,
    ) {
        self.pending.push(Pending {
            effect: Effect {
                token: id.0,
                kind: EffectKind::Fetch(request),
            },
            reply: Some(Callback::Once(Box::new(|reply| match reply {
                Reply::Response(response) => Some(message(response)),
                _ => None,
            }))),
        });
    }

    /// Read an HTTPS response a line at a time, including empty lines. For server-sent
    /// events set `Accept` to `text/event-stream` and handle the fields in `message`.
    /// Lines over 1 MiB fail the stream. See [`StreamEvent`] for the sequence.
    pub fn stream_lines(
        &mut self,
        request: Request,
        message: impl FnMut(StreamEvent) -> M + 'static,
    ) -> RequestId {
        let token = next_token();
        self.pending.push(Pending {
            effect: Effect {
                token,
                kind: EffectKind::StreamLines(request),
            },
            reply: Some(Callback::Stream(Stream::new(message))),
        });
        RequestId(token)
    }

    /// Stop a fetch, JSON fetch or line stream. No more messages will arrive for it,
    /// even if a reply is already on its way. Cancelling a finished request does nothing.
    pub fn cancel_request(&mut self, request: RequestId) {
        self.push(EffectKind::CancelRequest(request.0));
    }

    /// Send an HTTP request and read the answer as JSON. An error status is an error.
    ///
    /// Use a [`Query`](crate::Query) instead for data that a screen shows.
    #[cfg(feature = "json")]
    pub fn fetch_json<T: serde::de::DeserializeOwned>(
        &mut self,
        request: Request,
        message: impl FnOnce(Result<T, FetchError>) -> M + 'static,
    ) -> RequestId {
        let request = request.header("Accept", "application/json");
        self.fetch(request, |answer| {
            message(
                answer
                    .and_then(Response::ok)
                    .and_then(|response| response.json()),
            )
        })
    }

    /// Read notification permission without asking the user.
    pub fn notification_permission(
        &mut self,
        message: impl FnOnce(NotificationPermission) -> M + 'static,
    ) {
        self.permission(EffectKind::NotificationPermission, message);
    }

    /// Ask for permission without scheduling a notification or registering for push.
    pub fn request_notification_permission(
        &mut self,
        message: impl FnOnce(NotificationPermission) -> M + 'static,
    ) {
        self.permission(EffectKind::RequestNotificationPermission, message);
    }

    fn permission(
        &mut self,
        kind: EffectKind,
        message: impl FnOnce(NotificationPermission) -> M + 'static,
    ) {
        self.ask(kind, |reply| match reply {
            Reply::NotificationPermission(status) => Some(message(status)),
            _ => None,
        });
    }

    /// Register without prompting. [`App::on_push`](crate::App::on_push) receives
    /// the token, later changes and failures.
    pub fn register_push(&mut self) {
        self.push(EffectKind::RegisterPush { at_launch: false });
    }

    /// Show a notification, now or later. The message says whether the user allows them.
    ///
    /// The phone asks the user the first time, so wait until they do something that needs it.
    /// Set `notifications = true` under `[package.metadata.phone]`.
    pub fn notify(
        &mut self,
        notification: Notification,
        message: impl FnOnce(bool) -> M + 'static,
    ) {
        self.ask(EffectKind::Notify(notification), |reply| match reply {
            Reply::Flag(allowed) => Some(message(allowed)),
            _ => None,
        });
    }

    /// Read the percentage on a visible Android ongoing notification, or `None` if gone.
    #[cfg(not(target_os = "ios"))]
    pub fn ongoing_progress(
        &mut self,
        id: impl Into<String>,
        message: impl FnOnce(Option<u8>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::OngoingProgress(id.into()),
            |reply| match reply {
                Reply::OngoingProgress(progress) => Some(message(progress)),
                _ => None,
            },
        );
    }

    /// Take back a notification by its name, whether it already shows or not.
    pub fn cancel_notification(&mut self, id: impl Into<String>) {
        self.push(EffectKind::CancelNotification(id.into()));
    }

    /// Let the user pick one of their photos.
    ///
    /// The app needs no permission, because it only gets the photo they pick.
    pub fn pick_photo(&mut self, message: impl FnOnce(Result<Photo, PhotoError>) -> M + 'static) {
        self.ask_for_photo(EffectKind::PickPhoto, message);
    }

    /// Let the user take a photo.
    ///
    /// iOS asks the user first, with the text that the app has for `NSCameraUsageDescription`.
    pub fn take_photo(&mut self, message: impl FnOnce(Result<Photo, PhotoError>) -> M + 'static) {
        self.ask_for_photo(EffectKind::TakePhoto, message);
    }

    fn ask_for_photo(
        &mut self,
        kind: EffectKind,
        message: impl FnOnce(Result<Photo, PhotoError>) -> M + 'static,
    ) {
        self.ask(kind, |reply| match reply {
            Reply::Photo(photo) => Some(message(photo)),
            _ => None,
        });
    }

    /// Send `message` once `delay` has passed.
    pub fn after(&mut self, delay: Duration, message: M) {
        self.ask(EffectKind::After(delay), |_| Some(message));
    }

    /// Show a short message at the bottom of the screen. Doesn't exist in iOS builds.
    #[cfg(not(target_os = "ios"))]
    pub fn toast(&mut self, text: impl Into<String>) {
        self.push(EffectKind::Toast(text.into()));
    }

    /// Get a sender that other threads can use to send messages.
    #[must_use]
    pub fn sender(&self) -> Sender<M> {
        self.sender.clone()
    }
}

impl<M: Send + 'static> Commands<M> {
    /// Do slow work on another thread and send the message it returns.
    pub fn run(&mut self, work: impl FnOnce() -> M + Send + 'static) {
        let sender = self.sender();
        thread::spawn(move || sender.send(work()));
    }
}

/// A question with one or more answers and a way to back out.
#[derive(Debug)]
pub struct Confirm<M> {
    dialog: Dialog,
    cancel_title: Option<String>,
    messages: Vec<M>,
    cancelled: Option<M>,
}

impl<M> Confirm<M> {
    /// Ask a question. Add at least one [`choice`](Self::choice).
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            dialog: Dialog {
                title: title.into(),
                message: String::new(),
                choices: Vec::new(),
                cancel: String::new(),
            },
            cancel_title: None,
            messages: Vec::new(),
            cancelled: None,
        }
    }

    /// Say what the user needs to know to answer.
    #[must_use]
    pub fn message(mut self, text: impl Into<String>) -> Self {
        self.dialog.message = text.into();
        self
    }

    /// Add an answer.
    #[must_use]
    pub fn choice(mut self, title: impl Into<String>, role: Role, message: M) -> Self {
        self.dialog.choices.push(Choice {
            title: title.into(),
            role,
        });
        self.messages.push(message);
        self
    }

    /// Rename the button that backs out.
    #[must_use]
    pub fn cancel(mut self, title: impl Into<String>) -> Self {
        self.cancel_title = Some(title.into());
        self
    }

    /// Send a message when the user backs out.
    #[must_use]
    pub fn on_cancel(mut self, message: M) -> Self {
        self.cancelled = Some(message);
        self
    }
}

pub(crate) enum Delivery<M> {
    Message(M),
    #[cfg(feature = "async")]
    Task(crate::TaskId, Option<M>),
}

/// Sends messages to the app from any thread.
pub struct Sender<M> {
    messages: mpsc::Sender<Delivery<M>>,
    wake: Waker,
}

impl<M> Sender<M> {
    pub(crate) fn new(messages: mpsc::Sender<Delivery<M>>, wake: Waker) -> Self {
        Self { messages, wake }
    }

    /// Send a message. It is dropped if the app has closed.
    pub fn send(&self, message: M) {
        self.deliver(Delivery::Message(message));
    }

    pub(crate) fn deliver(&self, message: Delivery<M>) {
        if self.messages.send(message).is_ok() {
            (self.wake)();
        }
    }
}

impl<M> Clone for Sender<M> {
    fn clone(&self) -> Self {
        Self {
            messages: self.messages.clone(),
            wake: Arc::clone(&self.wake),
        }
    }
}

impl<M> fmt::Debug for Sender<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Sender")
    }
}
