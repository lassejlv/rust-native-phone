use rust_native_phone::{
    ButtonStyle, Color, Commands, NotificationPermission, PushEvent, TextStyle, View,
};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct State {
    permission: Option<NotificationPermission>,
    registration: Option<String>,
    latest: Option<String>,
}

#[derive(Debug)]
pub enum Msg {
    ReadPermission,
    RequestPermission,
    Permission(NotificationPermission),
    Register,
    Event(PushEvent),
}

pub fn event(push: PushEvent) -> AppMsg {
    AppMsg::Push(Msg::Event(push))
}

pub fn view(s: &State, v: &mut View<AppMsg>) {
    v.label("Permission").style(TextStyle::Headline);
    v.label(match s.permission {
        None => "Checking…",
        Some(NotificationPermission::NotDetermined) => "Not requested",
        Some(NotificationPermission::Denied) => "Denied",
        Some(NotificationPermission::Authorized) => "Allowed",
        Some(NotificationPermission::Unavailable) => "Unavailable",
        #[cfg(not(target_os = "android"))]
        Some(NotificationPermission::Provisional) => "Allowed quietly",
        #[cfg(not(target_os = "android"))]
        Some(NotificationPermission::Ephemeral) => "Allowed temporarily",
    })
    .color(Color::Secondary);
    v.button("Check permission", AppMsg::Push(Msg::ReadPermission))
        .style(ButtonStyle::Tonal);
    v.button("Request permission", AppMsg::Push(Msg::RequestPermission));
    v.divider();
    v.label("Push service").style(TextStyle::Headline);
    v.label(s.registration.as_deref().unwrap_or("No token yet"))
        .color(Color::Secondary);
    v.button("Register for push", AppMsg::Push(Msg::Register))
        .enabled(
            s.permission
                .is_some_and(NotificationPermission::is_authorized),
        );
    v.label(s.latest.as_deref().unwrap_or("No pushes received"))
        .color(Color::Secondary);
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<AppMsg>) {
    let permission = |status| AppMsg::Push(Msg::Permission(status));
    match msg {
        Msg::ReadPermission => commands.notification_permission(permission),
        Msg::RequestPermission => commands.request_notification_permission(permission),
        Msg::Permission(status) => s.permission = Some(status),
        Msg::Register => {
            s.registration = Some("Registering…".into());
            commands.register_push();
        }
        Msg::Event(PushEvent::Registered { service, token }) => {
            s.registration = Some(format!("{service} · {} byte token", token.len()));
        }
        Msg::Event(PushEvent::RegistrationFailed(error)) => {
            s.registration = Some(error.to_string());
        }
        Msg::Event(PushEvent::Received(json)) => {
            s.latest = Some(format!("Received {} bytes", json.len()));
        }
        Msg::Event(PushEvent::Opened(json)) => {
            s.latest = Some(format!("Opened {} bytes", json.len()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, EffectKind, PushError, Reply, Tester};

    #[test]
    fn push_permission_and_registration_are_independent() {
        let mut app = Tester::new(
            App::new(state::State::default(), pages::app, state::update).on_push(event),
        );
        app.tap("Push notifications");
        app.reply(Reply::NotificationPermission(
            NotificationPermission::NotDetermined,
        ));
        app.tap("Request permission");
        app.reply(Reply::NotificationPermission(
            NotificationPermission::Authorized,
        ));
        assert_eq!(
            app.take_effects(),
            [EffectKind::RegisterPush { at_launch: true }]
        );
        app.tap("Register for push");
        assert_eq!(
            app.take_effects(),
            [EffectKind::RegisterPush { at_launch: false }]
        );
        app.push_event(PushEvent::RegistrationFailed(PushError::NotConfigured));
        assert!(app.shows("Push is not configured for this build"));
    }
}
