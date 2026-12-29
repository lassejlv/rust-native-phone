use std::{error::Error, fmt};

/// Whether the app can show notifications, independent of push registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationPermission {
    /// The user has not been asked yet.
    NotDetermined,
    /// The user has turned notifications off.
    Denied,
    /// The user allows notifications.
    Authorized,
    /// iOS allows quiet delivery.
    #[cfg(not(target_os = "android"))]
    Provisional,
    /// iOS allows notifications for a limited time.
    #[cfg(not(target_os = "android"))]
    Ephemeral,
    /// The app lacks a required declaration or the system could not answer.
    Unavailable,
}

impl NotificationPermission {
    /// Whether the system allows delivery, including quiet or temporary delivery.
    #[must_use]
    pub fn is_authorized(self) -> bool {
        match self {
            Self::Authorized => true,
            #[cfg(not(target_os = "android"))]
            Self::Provisional | Self::Ephemeral => true,
            _ => false,
        }
    }
}

/// The service a server must send this token to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushService {
    /// Apple Push Notification service, development environment.
    #[cfg(not(target_os = "android"))]
    ApnsSandbox,
    /// Apple Push Notification service, production environment.
    #[cfg(not(target_os = "android"))]
    ApnsProduction,
    /// Firebase Cloud Messaging.
    #[cfg(not(target_os = "ios"))]
    Fcm,
}

impl fmt::Display for PushService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            #[cfg(not(target_os = "android"))]
            Self::ApnsSandbox => "APNs sandbox",
            #[cfg(not(target_os = "android"))]
            Self::ApnsProduction => "APNs production",
            #[cfg(not(target_os = "ios"))]
            Self::Fcm => "Firebase Cloud Messaging",
        })
    }
}

/// Why the phone could not register for push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    /// The app lacks push configuration.
    NotConfigured,
    /// Notification permission is missing.
    NotAuthorized,
    /// The push service could not issue a token.
    Failed(String),
}

impl fmt::Display for PushError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConfigured => f.write_str("Push is not configured for this build"),
            Self::NotAuthorized => f.write_str("Notifications are off"),
            Self::Failed(reason) => f.write_str(reason),
        }
    }
}

impl Error for PushError {}

/// A push registration or notification delivered through [`App::on_push`](crate::App::on_push).
#[derive(Clone, PartialEq, Eq)]
pub enum PushEvent {
    /// A new or refreshed token. Send it to your server, not to the log.
    Registered {
        /// The push service and, for Apple, the signing environment.
        service: PushService,
        /// Lowercase hexadecimal APNs device token or opaque FCM registration token.
        token: String,
    },
    /// Registration did not return a token.
    RegistrationFailed(PushError),
    /// JSON payload received while the app was open.
    Received(String),
    /// JSON payload of a notification the user tapped, including at launch.
    Opened(String),
}

impl fmt::Debug for PushEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registered { service, .. } => f
                .debug_struct("Registered")
                .field("service", service)
                .finish_non_exhaustive(),
            Self::RegistrationFailed(_) => f.write_str("RegistrationFailed(..)"),
            Self::Received(_) => f.write_str("Received(..)"),
            Self::Opened(_) => f.write_str("Opened(..)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, EffectKind, Reply, Tester};

    #[test]
    fn reading_and_asking_never_schedule_a_notification() {
        enum Msg {
            Read,
            Ask,
            Status(NotificationPermission),
        }
        let start = || {
            Tester::new(App::new(
                None,
                |_, v| {
                    v.button("Read", Msg::Read);
                    v.button("Ask", Msg::Ask);
                },
                |state, msg, commands| match msg {
                    Msg::Read => commands.notification_permission(Msg::Status),
                    Msg::Ask => commands.request_notification_permission(Msg::Status),
                    Msg::Status(status) => *state = Some(status),
                },
            ))
        };
        let mut app = start();
        assert!(app.take_effects().is_empty());
        app.tap("Read");
        assert_eq!(app.take_effects(), [EffectKind::NotificationPermission]);
        app.tap("Ask");
        assert_eq!(
            app.take_effects(),
            [EffectKind::RequestNotificationPermission]
        );
        app.tap("Ask");
        app.reply(Reply::NotificationPermission(
            NotificationPermission::Denied,
        ));
        assert_eq!(*app.state(), Some(NotificationPermission::Denied));
    }

    #[test]
    fn explicit_registration_at_start_does_not_register_twice() {
        let app = App::new((), |_, _| {}, |_, (), commands| commands.register_push())
            .on_push(|_| ())
            .on_start(());
        assert_eq!(
            Tester::new(app).take_effects(),
            [EffectKind::RegisterPush { at_launch: false }]
        );
    }

    #[test]
    fn push_events_outlive_registration_and_redact_private_values() {
        let mut app = Tester::new(
            App::new(Vec::new(), |_, _| {}, |events, event, _| events.push(event))
                .on_push(|event| event),
        );
        assert_eq!(
            app.take_effects(),
            [EffectKind::RegisterPush { at_launch: true }]
        );
        let json = r#"{"aps":{"alert":"Private message"},"stops":[3,4]}"#;
        let events = [
            PushEvent::Opened(json.into()),
            PushEvent::RegistrationFailed(PushError::NotAuthorized),
            PushEvent::Registered {
                #[cfg(not(target_os = "android"))]
                service: PushService::ApnsProduction,
                #[cfg(target_os = "android")]
                service: PushService::Fcm,
                token: "Private token".into(),
            },
            PushEvent::Received(json.into()),
        ];
        for event in &events {
            assert!(!format!("{event:?}").contains("Private"));
            app.push_event(event.clone());
        }
        assert_eq!(app.state().as_slice(), events);
    }
}
