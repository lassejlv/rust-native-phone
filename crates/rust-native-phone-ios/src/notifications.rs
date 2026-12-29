//! Notifications that iOS shows by itself at the right time.

use std::{cell::RefCell, time::SystemTime};

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::{
    AnyThread, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSObject, NSString, ns_string};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSound, UNNotificationTrigger, UNPushNotificationTrigger,
    UNTimeIntervalNotificationTrigger, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use rust_native_phone_core::{Event, Notification, PushEvent, Reply, Token};

use crate::{application::send_when_ready, effects::reply_from_any_thread, push};

/// Ask for permission if the user hasn't decided yet, and then hand the notification to iOS.
pub(crate) fn show(token: Token, notification: Notification) {
    let decided = RcBlock::new(move |allowed: Bool, _error: *mut NSError| {
        if !allowed.as_bool() {
            reply_from_any_thread(token, Reply::Flag(false));
            return;
        }
        let added = RcBlock::new(move |error: *mut NSError| {
            reply_from_any_thread(token, Reply::Flag(error.is_null()));
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request(&notification), Some(&added));
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &decided,
        );
}

fn request(notification: &Notification) -> Retained<UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    if let Some(link) = &notification.link {
        let link = NSString::from_str(link);
        let info = NSDictionary::from_slices(&[ns_string!("link")], &[&*link]);
        // SAFETY: Strings are valid property list values.
        unsafe { content.setUserInfo(info.cast_unchecked()) };
    }
    let wait = notification.time.duration_since(SystemTime::now());
    let trigger = wait.ok().filter(|wait| !wait.is_zero()).map(|wait| {
        let trigger = UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(
            wait.as_secs_f64(),
            false,
        );
        Retained::into_super(trigger)
    });
    let trigger: Option<&UNNotificationTrigger> = trigger.as_deref();
    UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&notification.id),
        &content,
        trigger,
    )
}

/// Take back a notification, whether it already shows or not.
pub(crate) fn cancel(id: &str) {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let ids = NSArray::from_retained_slice(&[NSString::from_str(id)]);
    center.removePendingNotificationRequestsWithIdentifiers(&ids);
    center.removeDeliveredNotificationsWithIdentifiers(&ids);
}

fn remote(request: &UNNotificationRequest) -> bool {
    request.trigger().is_some_and(|trigger| {
        trigger
            .downcast_ref::<UNPushNotificationTrigger>()
            .is_some()
    })
}

/// Both the scene connection and the notification center can report the same tap.
pub(crate) fn respond(response: &UNNotificationResponse) {
    let notification = response.notification();
    let request = notification.request();
    let info = request.content().userInfo();
    let event = if remote(&request) {
        push::payload(&info).map(|json| Event::Push(PushEvent::Opened(json)))
    } else {
        let key: &AnyObject = ns_string!("link");
        info.objectForKey(key)
            .and_then(|link| link.downcast::<NSString>().ok())
            .map(|link| Event::Link(link.to_string()))
    };
    if let Some(event) = event {
        let key = (
            request.identifier().to_string(),
            notification.date().timeIntervalSince1970().to_bits(),
        );
        DispatchQueue::main().exec_async(move || {
            thread_local! {
                static LAST_TAP: RefCell<Option<(String, u64)>> = const { RefCell::new(None) };
            }
            if !LAST_TAP.with_borrow(|last| last.as_ref() == Some(&key)) {
                LAST_TAP.set(Some(key));
                send_when_ready(event);
            }
        });
    }
}

define_class!(
    // SAFETY: `NSObject` may be subclassed and `NotificationListener` doesn't implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "RNPNotificationListener"]
    pub(crate) struct NotificationListener;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for NotificationListener {}

    // SAFETY: The signatures match UserNotifications'.
    unsafe impl UNUserNotificationCenterDelegate for NotificationListener {
        /// Without this, iOS hides notifications while the app is open. Android shows them.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            notification: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let request = notification.request();
            if remote(&request)
                && let Some(json) = push::payload(&request.content().userInfo())
            {
                DispatchQueue::main()
                    .exec_async(move || send_when_ready(Event::Push(PushEvent::Received(json))));
            }
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn tapped(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            respond(response);
            done.call(());
        }
    }
);

impl NotificationListener {
    /// Listen for taps. iOS wants this before the app has finished launching, and only keeps a
    /// weak reference.
    pub(crate) fn start() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        // SAFETY: `init` is the designated initializer of `NSObject`.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*this)));
        this
    }
}
