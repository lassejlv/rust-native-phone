use objc2::{msg_send, rc::Retained};
use objc2_foundation::{NSSet, NSUserActivity, NSUserActivityTypeBrowsingWeb};
use objc2_ui_kit::UISceneConnectionOptions;
use rust_native_phone_core::Event;

use crate::application::send_when_ready;

pub(crate) fn connect(options: &UISceneConnectionOptions) {
    // SAFETY: UIKit returns a set of NSUserActivity objects. Allow nil for an ordinary launch.
    let activities: Option<Retained<NSSet<NSUserActivity>>> =
        unsafe { msg_send![options, userActivities] };
    if let Some(activities) = activities {
        for activity in &activities {
            open(&activity);
        }
    }
}

pub(crate) fn open(activity: &NSUserActivity) {
    // SAFETY: Foundation provides this constant for the lifetime of the process.
    let web = unsafe { NSUserActivityTypeBrowsingWeb };
    if &*activity.activityType() == web
        && let Some(url) = activity.webpageURL().and_then(|url| url.absoluteString())
        && let Some(event) = Event::https_link(url.to_string())
    {
        send_when_ready(event);
    }
}
