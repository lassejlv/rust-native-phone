use rust_native_phone::{
    Color, Commands, NotificationPermission, PushError, PushEvent, TextStyle, View,
};

use super::{Msg as AppMsg, Page, State};

#[derive(Default)]
pub(super) struct Settings {
    permission: Option<NotificationPermission>,
    registration: Option<String>,
    latest: Option<(&'static str, String)>,
}

pub(super) enum Msg {
    CheckPermission,
    AskPermission,
    PermissionRead(NotificationPermission),
    PermissionRequested(NotificationPermission),
    Register,
    Push(PushEvent),
}

pub(super) fn push(event: PushEvent) -> AppMsg {
    AppMsg::Alerts(Msg::Push(event))
}

pub(super) fn open(s: &mut State, commands: &mut Commands<AppMsg>) {
    s.page = Some(Page::Alerts);
    update(s, Msg::CheckPermission, commands);
}

pub(super) fn view(settings: &Settings, v: &mut View<AppMsg>) {
    let allowed = settings
        .permission
        .is_some_and(NotificationPermission::is_authorized);
    v.list(|list| {
        list.section("09:12 · Central Station to Harbour", |rows| {
            rows.row("permission", |v| {
                v.label("Notifications");
                v.label(match settings.permission {
                    None => "Checking…",
                    Some(NotificationPermission::NotDetermined) => "Not set",
                    Some(NotificationPermission::Denied) => "Off",
                    Some(NotificationPermission::Unavailable) => "Unavailable",
                    Some(NotificationPermission::Authorized) => "On",
                    #[cfg(not(target_os = "android"))]
                    Some(NotificationPermission::Provisional) => "Quiet",
                    #[cfg(not(target_os = "android"))]
                    Some(NotificationPermission::Ephemeral) => "Temporary",
                }).color(Color::Secondary);
            });
            if matches!(settings.permission, Some(NotificationPermission::NotDetermined)) {
                rows.row("allow", |v| {
                    v.label("Allow notifications").color(Color::Accent);
                }).on_tap(AppMsg::Alerts(Msg::AskPermission));
            }
            rows.row("check", |v| {
                v.label("Check permission").color(Color::Accent);
            }).on_tap(AppMsg::Alerts(Msg::CheckPermission));
        }).footer(if settings.permission == Some(NotificationPermission::Denied) {
            "Turn notifications on in Settings, then check permission again."
        } else {
            "Alerts can tell you about delays and platform changes. This sample doesn’t subscribe you to a service."
        });
        if allowed {
            list.section("Push delivery", |rows| {
                if let Some(status) = &settings.registration {
                    rows.row("registration", |v| {
                        v.label(status).color(Color::Secondary);
                    });
                }
                rows.row("register", |v| {
                    v.label("Register this device").color(Color::Accent);
                }).on_tap(AppMsg::Alerts(Msg::Register));
            });
        }
        if let Some((kind, body)) = &settings.latest {
            list.section("Latest alert", |rows| {
                rows.row("latest", |v| {
                    v.column(|v| {
                        v.label(body);
                        v.label(*kind).style(TextStyle::Callout).color(Color::Secondary);
                    }).spacing(4.0);
                });
            });
        }
    });
}

fn summary(json: &str) -> String {
    let payload = serde_json::from_str::<serde_json::Value>(json).unwrap_or_default();
    [
        "/aps/alert/body",
        "/aps/alert",
        "/body",
        "/gcm.n.body",
        "/aps/alert/title",
        "/title",
        "/gcm.n.title",
    ]
    .into_iter()
    .find_map(|path| payload.pointer(path)?.as_str())
    .unwrap_or("Trip update")
    .to_owned()
}

pub(super) fn update(s: &mut State, msg: Msg, commands: &mut Commands<AppMsg>) {
    match msg {
        Msg::CheckPermission => {
            commands.notification_permission(|status| AppMsg::Alerts(Msg::PermissionRead(status)));
        }
        Msg::AskPermission => {
            commands.request_notification_permission(|status| {
                AppMsg::Alerts(Msg::PermissionRequested(status))
            });
        }
        Msg::PermissionRead(status) => s.alerts.permission = Some(status),
        Msg::PermissionRequested(status) => {
            s.alerts.permission = Some(status);
            if status.is_authorized() {
                update(s, Msg::Register, commands);
            }
        }
        Msg::Register => {
            s.alerts.registration = Some("Registering…".into());
            commands.register_push();
        }
        Msg::Push(PushEvent::Registered { service, .. }) => {
            s.alerts.registration = Some(format!("Registered with {service}"));
        }
        Msg::Push(PushEvent::RegistrationFailed(error)) => {
            s.alerts.registration = Some(match error {
                PushError::NotConfigured => "Push delivery isn’t set up for this build.".into(),
                _ => error.to_string(),
            });
        }
        Msg::Push(PushEvent::Received(json)) => {
            s.alerts.latest = Some(("Received in Journey", summary(&json)));
        }
        Msg::Push(PushEvent::Opened(json)) => {
            s.alerts.latest = Some(("Opened from a notification", summary(&json)));
            open(s, commands);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{EffectKind, PushService, Reply, Tester, platform};

    #[test]
    fn permission_precedes_registration() {
        let mut app = Tester::new(crate::app());
        app.tap("alerts");
        app.reply(Reply::NotificationPermission(
            NotificationPermission::NotDetermined,
        ));
        app.tap("Allow notifications");
        app.reply(Reply::NotificationPermission(
            NotificationPermission::Authorized,
        ));
        assert!(
            app.take_effects()
                .contains(&EffectKind::RegisterPush { at_launch: false })
        );
        let service = platform! {ios => PushService::ApnsSandbox, android => PushService::Fcm};
        app.push_event(PushEvent::Registered {
            service,
            token: "test".into(),
        });
        assert!(app.shows(&format!("Registered with {service}")));
        assert!(!app.shows("test"));
        app.push_event(PushEvent::Received(
            r#"{"body":"Line 4 is five minutes late"}"#.into(),
        ));
        assert!(app.shows("Line 4 is five minutes late"));
    }

    #[test]
    fn opening_an_alert_at_launch_shows_the_update() {
        let mut app = Tester::new(crate::app());
        app.push_event(PushEvent::Opened(
            r#"{"aps":{"alert":{"body":"Use platform 2"}}}"#.into(),
        ));
        assert!(app.shows("Use platform 2"));
        app.reply(Reply::NotificationPermission(
            NotificationPermission::Denied,
        ));
        assert!(app.shows("Off"));
        assert!(!app.shows("Register this device"));
    }
}
