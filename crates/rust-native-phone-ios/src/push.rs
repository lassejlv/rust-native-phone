use std::{fmt::Write, ptr::NonNull};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{MainThreadMarker, runtime::Bool};
use objc2_foundation::{
    NSBundle, NSData, NSDictionary, NSError, NSJSONSerialization, NSJSONWritingOptions, NSString,
    ns_string,
};
use objc2_ui_kit::UIApplication;
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter,
};
use rust_native_phone_core::{
    Event, NotificationPermission, PushError, PushEvent, PushService, Reply, Token,
};

use crate::{application::send_when_ready, effects::reply_from_any_thread};

fn read_permission(then: impl Fn(NotificationPermission) + Send + Sync + 'static) {
    let read = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: The center lends its settings for the duration of this callback.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        then(match status {
            UNAuthorizationStatus::NotDetermined => NotificationPermission::NotDetermined,
            UNAuthorizationStatus::Denied => NotificationPermission::Denied,
            UNAuthorizationStatus::Authorized => NotificationPermission::Authorized,
            UNAuthorizationStatus::Provisional => NotificationPermission::Provisional,
            UNAuthorizationStatus::Ephemeral => NotificationPermission::Ephemeral,
            _ => NotificationPermission::Unavailable,
        });
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&read);
}

pub(crate) fn permission(token: Token) {
    read_permission(move |status| {
        reply_from_any_thread(token, Reply::NotificationPermission(status));
    });
}

pub(crate) fn request_permission(token: Token) {
    let decided = RcBlock::new(move |_: Bool, error: *mut NSError| {
        if error.is_null() {
            permission(token);
        } else {
            reply_from_any_thread(
                token,
                Reply::NotificationPermission(NotificationPermission::Unavailable),
            );
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &decided,
        );
}

fn service() -> Option<PushService> {
    let environment =
        NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("RNPAPNsEnvironment"))?;
    match environment.downcast_ref::<NSString>()?.to_string().as_str() {
        "development" => Some(PushService::ApnsSandbox),
        "production" => Some(PushService::ApnsProduction),
        _ => None,
    }
}

pub(crate) fn register(at_launch: bool) {
    read_permission(move |status| {
        DispatchQueue::main().exec_async(move || {
            if !status.is_authorized() {
                if !at_launch {
                    failed(PushError::NotAuthorized);
                }
            } else if service().is_none() {
                failed(PushError::NotConfigured);
            } else {
                let mtm = MainThreadMarker::new().expect("the main queue runs on the main thread");
                UIApplication::sharedApplication(mtm).registerForRemoteNotifications();
            }
        });
    });
}

pub(crate) fn registered(data: &NSData) {
    let Some(service) = service() else {
        return failed(PushError::NotConfigured);
    };
    let mut token = String::with_capacity(data.length() * 2);
    for byte in data.to_vec() {
        let _ = write!(token, "{byte:02x}");
    }
    send_when_ready(Event::Push(PushEvent::Registered { service, token }));
}

pub(crate) fn failed(error: PushError) {
    send_when_ready(Event::Push(PushEvent::RegistrationFailed(error)));
}

/// Visible notifications go through `willPresent`, even when they also ask for a fetch.
pub(crate) fn receive_silent(info: &NSDictionary) {
    let Some(aps) = info
        .objectForKey(ns_string!("aps"))
        .and_then(|aps| aps.downcast::<NSDictionary>().ok())
    else {
        return;
    };
    if aps.objectForKey(ns_string!("alert")).is_none()
        && aps.objectForKey(ns_string!("sound")).is_none()
        && aps.objectForKey(ns_string!("badge")).is_none()
        && let Some(json) = payload(info)
    {
        send_when_ready(Event::Push(PushEvent::Received(json)));
    }
}

pub(crate) fn payload(info: &NSDictionary) -> Option<String> {
    // SAFETY: APNs userInfo is a JSON dictionary. Check it before encoding as a precaution.
    let data = unsafe {
        if !NSJSONSerialization::isValidJSONObject(info) {
            return None;
        }
        NSJSONSerialization::dataWithJSONObject_options_error(info, NSJSONWritingOptions::empty())
            .ok()?
    };
    String::from_utf8(data.to_vec()).ok()
}
