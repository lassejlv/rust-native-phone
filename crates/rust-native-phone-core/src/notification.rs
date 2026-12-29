use std::time::{Duration, SystemTime};

/// A message from the app that the phone shows on its own, even when the app is closed.
///
/// ```
/// use std::time::Duration;
///
/// use rust_native_phone_core::Notification;
///
/// let reminder = Notification::new("task-5", "Water the plants")
///     .body("They've been dry since Monday")
///     .after(Duration::from_secs(60 * 60))
///     .link("/tasks/5");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Notification {
    /// Tells it apart from others. A new one replaces an older one with the same name.
    pub id: String,
    /// The first line.
    pub title: String,
    /// The text below, if any.
    pub body: String,
    /// The link that opens the app when the user taps it.
    pub link: Option<String>,
    /// When it shows.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub time: SystemTime,
    /// Progress in percent for an Android ongoing notification.
    #[cfg(not(target_os = "ios"))]
    pub ongoing_progress: Option<u8>,
}

impl Notification {
    /// Show a notification right away, unless [`after`](Self::after) or [`at`](Self::at) says
    /// otherwise.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: String::new(),
            link: None,
            time: SystemTime::now(),
            #[cfg(not(target_os = "ios"))]
            ongoing_progress: None,
        }
    }

    /// Keep an Android progress notification visible. Reuse the id to update it.
    /// Android 16 and later use `Notification.ProgressStyle`. Values above 100 become 100.
    #[cfg(not(target_os = "ios"))]
    #[must_use]
    pub fn ongoing(mut self, percent: u8) -> Self {
        self.ongoing_progress = Some(percent.min(100));
        self
    }

    /// Say more below the title.
    #[must_use]
    pub fn body(mut self, text: impl Into<String>) -> Self {
        self.body = text.into();
        self
    }

    /// Open the app with a link or the path of a route when the user taps it. It arrives like any
    /// other link, through [`App::on_link`](crate::App::on_link).
    #[must_use]
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// Wait before showing it.
    #[must_use]
    pub fn after(self, delay: Duration) -> Self {
        self.at(SystemTime::now() + delay)
    }

    /// Show it at a certain time. Android may be some minutes late to save power.
    #[must_use]
    pub fn at(mut self, time: SystemTime) -> Self {
        self.time = time;
        self
    }
}

#[cfg(all(test, not(target_os = "ios")))]
#[test]
fn ongoing_notifications_update_and_cancel_by_id() {
    use crate::{App, EffectKind, Reply, Tester};

    enum Msg {
        LookUp,
        Found(Option<u8>),
        Posted(bool),
        Stop,
    }
    let app = App::new(
        false,
        |_, v| {
            v.button("Stop", Msg::Stop);
        },
        |posted, msg, commands| match msg {
            Msg::LookUp => commands.ongoing_progress("transfer", Msg::Found),
            Msg::Found(progress) => commands.notify(
                Notification::new("transfer", "Uploading").ongoing(progress.unwrap_or(0) + 25),
                Msg::Posted,
            ),
            Msg::Posted(allowed) => *posted = allowed,
            Msg::Stop => commands.cancel_notification("transfer"),
        },
    )
    .on_start(Msg::LookUp);
    let mut tester = Tester::new(app);
    tester.reply(Reply::OngoingProgress(Some(90)));
    assert!(
        matches!(tester.take_effects().as_slice(), [EffectKind::Notify(item)]
        if item.id == "transfer" && item.ongoing_progress == Some(100))
    );
    tester.tap("Stop");
    assert_eq!(
        tester.take_effects(),
        [EffectKind::CancelNotification("transfer".into())]
    );
}
