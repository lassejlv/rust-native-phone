use std::{path::PathBuf, ptr::NonNull, sync::OnceLock};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyObject};
use objc2_core_haptics::{CHHapticDeviceCapability, CHHapticEngine};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSError, NSFileManager, NSHTTPURLResponse, NSLocale,
    NSMutableURLRequest, NSSearchPathDirectory, NSSearchPathDomainMask, NSString, NSURL,
    NSURLResponse, NSURLSession, NSURLSessionConfiguration, NSUserDefaults,
};
use objc2_ui_kit::{
    UIActivityViewController, UIAlertAction, UIAlertActionStyle, UIAlertController,
    UIAlertControllerStyle, UIApplication, UIDevice, UIImpactFeedbackGenerator,
    UIImpactFeedbackStyle, UINotificationFeedbackGenerator, UINotificationFeedbackType,
    UIPasteboard, UISelectionFeedbackGenerator,
};
use rust_native_phone_core::{
    Device, Dialog, Effect, EffectKind, Event, FetchError, Haptic, Reply, Request, Response, Role,
    Token,
};

use crate::{application::runtime, backend::Uikit, notifications, photos, push};

pub(crate) fn reply(token: Token, reply: Reply) {
    runtime().send(Event::Reply { token, reply });
}

pub(crate) fn reply_from_any_thread(token: Token, answer: Reply) {
    DispatchQueue::main().exec_async(move || reply(token, answer));
}

pub(crate) fn perform(backend: &Uikit, effect: Effect, mtm: MainThreadMarker) {
    let token = effect.token;
    match effect.kind {
        EffectKind::Dialog(dialog) => show_dialog(backend, token, &dialog, mtm),
        EffectKind::Haptic(haptic) => play(haptic, mtm),
        EffectKind::Appearance(mode) => {
            use objc2_ui_kit::UIUserInterfaceStyle;
            use rust_native_phone_core::Appearance;
            if let Some(window) = backend.root().view().and_then(|view| view.window()) {
                window.setOverrideUserInterfaceStyle(match mode {
                    Appearance::Light => UIUserInterfaceStyle::Light,
                    Appearance::Dark => UIUserInterfaceStyle::Dark,
                    Appearance::System => UIUserInterfaceStyle::Unspecified,
                });
            }
        }
        EffectKind::Copy(text) => {
            // SAFETY: The string is valid.
            unsafe {
                UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(&text)));
            }
        }
        EffectKind::Paste => {
            // SAFETY: Reading the clipboard on the main thread is always allowed.
            let text = unsafe { UIPasteboard::generalPasteboard().string() };
            reply(token, Reply::Text(text.map(|text| text.to_string())));
        }
        EffectKind::OpenUrl(url) => open_url(token, &url, mtm),
        EffectKind::Share(text) => share(backend, &text, mtm),
        EffectKind::Fetch(request) => fetch(token, &request),
        EffectKind::Notify(notification) => notifications::show(token, notification),
        EffectKind::Activity(operation) => crate::activity::perform(token, &operation),
        EffectKind::CancelNotification(id) => notifications::cancel(&id),
        EffectKind::NotificationPermission => push::permission(token),
        EffectKind::RequestNotificationPermission => push::request_permission(token),
        EffectKind::RegisterPush { at_launch } => push::register(at_launch),
        EffectKind::PickPhoto => photos::pick(token, mtm),
        EffectKind::TakePhoto => photos::take(token, mtm),
        EffectKind::LocationPermission => crate::location::permission(token, mtm),
        EffectKind::Location(timeout) => crate::location::once(token, timeout, mtm),
        EffectKind::After(delay) => {
            let time = DispatchTime::try_from(delay).unwrap_or(DispatchTime::NOW);
            let scheduled = DispatchQueue::main().after(time, move || reply(token, Reply::Done));
            if scheduled.is_err() {
                reply(token, Reply::Done);
            }
        }
        EffectKind::HideKeyboard => {
            if let Some(view) = backend.front().view() {
                view.endEditing(true);
            }
        }
        _ => {}
    }
}

fn show_dialog(backend: &Uikit, token: Token, dialog: &Dialog, mtm: MainThreadMarker) {
    let message = (!dialog.message.is_empty()).then(|| NSString::from_str(&dialog.message));
    let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(
        Some(&NSString::from_str(&dialog.title)),
        message.as_deref(),
        UIAlertControllerStyle::Alert,
        mtm,
    );
    let add = |title: &str, style: UIAlertActionStyle, answer: Reply| {
        let chosen = RcBlock::new(move |_: NonNull<UIAlertAction>| reply(token, answer.clone()));
        let action = UIAlertAction::actionWithTitle_style_handler(
            Some(&NSString::from_str(title)),
            style,
            Some(&chosen),
            mtm,
        );
        alert.addAction(&action);
    };
    add(&dialog.cancel, UIAlertActionStyle::Cancel, Reply::Cancelled);
    for (index, choice) in dialog.choices.iter().enumerate() {
        let style = match choice.role {
            Role::Destructive => UIAlertActionStyle::Destructive,
            Role::Normal => UIAlertActionStyle::Default,
        };
        add(&choice.title, style, Reply::Index(index));
    }
    backend
        .front()
        .presentViewController_animated_completion(&alert, true, None);
}

#[expect(deprecated, reason = "the replacement needs iOS 17.5")]
fn play(haptic: Haptic, mtm: MainThreadMarker) {
    let impact = |style| {
        UIImpactFeedbackGenerator::initWithStyle(UIImpactFeedbackGenerator::alloc(mtm), style)
            .impactOccurred();
    };
    let notify = |kind| UINotificationFeedbackGenerator::new(mtm).notificationOccurred(kind);
    match haptic {
        Haptic::Selection => UISelectionFeedbackGenerator::new(mtm).selectionChanged(),
        Haptic::Light => impact(UIImpactFeedbackStyle::Light),
        Haptic::Heavy => impact(UIImpactFeedbackStyle::Heavy),
        Haptic::Success => notify(UINotificationFeedbackType::Success),
        Haptic::Warning => notify(UINotificationFeedbackType::Warning),
        Haptic::Error => notify(UINotificationFeedbackType::Error),
    }
}

fn open_url(token: Token, url: &str, mtm: MainThreadMarker) {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else {
        reply(token, Reply::Flag(false));
        return;
    };
    let opened = RcBlock::new(move |opened: objc2::runtime::Bool| {
        reply(token, Reply::Flag(opened.as_bool()));
    });
    // SAFETY: The options dictionary is empty.
    unsafe {
        UIApplication::sharedApplication(mtm).openURL_options_completionHandler(
            &url,
            &NSDictionary::new(),
            Some(&opened),
        );
    }
}

fn share(backend: &Uikit, text: &str, mtm: MainThreadMarker) {
    let text = NSString::from_str(text);
    let items: Retained<NSArray<AnyObject>> = NSArray::from_slice(&[&*text as &AnyObject]);
    // SAFETY: Strings are valid activity items.
    let sheet = unsafe {
        UIActivityViewController::initWithActivityItems_applicationActivities(
            UIActivityViewController::alloc(mtm),
            &items,
            None,
        )
    };
    let front = backend.front();
    if let Some(popover) = sheet.popoverPresentationController() {
        popover.setSourceView(front.view().as_deref());
    }
    front.presentViewController_animated_completion(&sheet, true, None);
}

/// The app's own session. Unlike the shared one, it saves no answers or cookies, because those
/// often belong to the user. Android does the same.
pub(crate) fn session() -> &'static NSURLSession {
    static SESSION: OnceLock<Retained<NSURLSession>> = OnceLock::new();
    SESSION.get_or_init(|| {
        let settings = NSURLSessionConfiguration::ephemeralSessionConfiguration();
        settings.setURLCache(None);
        settings.setHTTPCookieStorage(None);
        NSURLSession::sessionWithConfiguration(&settings)
    })
}

fn fetch(token: Token, request: &Request) {
    let fail = |message: &str| {
        reply_from_any_thread(token, Reply::Response(Err(FetchError::new(message))));
    };
    let Some(url) = NSURL::URLWithString(&NSString::from_str(&request.url)) else {
        fail("the address isn't valid");
        return;
    };
    let native = NSMutableURLRequest::requestWithURL(&url);
    native.setHTTPMethod(&NSString::from_str(&request.method.to_string()));
    for (name, value) in &request.headers {
        native.setValue_forHTTPHeaderField(
            Some(&NSString::from_str(value)),
            &NSString::from_str(name),
        );
    }
    native.setTimeoutInterval(request.timeout.as_secs_f64());
    if !request.body.is_empty() {
        native.setHTTPBody(Some(&NSData::with_bytes(&request.body)));
    }
    let finished = RcBlock::new(
        move |data: *mut NSData, response: *mut NSURLResponse, error: *mut NSError| {
            // SAFETY: Foundation passes valid or null pointers for the duration of the call.
            let (data, response, error) =
                unsafe { (data.as_ref(), response.as_ref(), error.as_ref()) };
            let answer =
                match response.and_then(|response| response.downcast_ref::<NSHTTPURLResponse>()) {
                    Some(http) => Ok(Response {
                        status: u16::try_from(http.statusCode()).unwrap_or(0),
                        body: data.map(NSData::to_vec).unwrap_or_default(),
                    }),
                    None => Err(FetchError::new(error.map_or_else(
                        || "the server didn't answer".to_owned(),
                        |error| error.localizedDescription().to_string(),
                    ))),
                };
            reply_from_any_thread(token, Reply::Response(answer));
        },
    );
    // SAFETY: The block only uses values that may move to another thread.
    let task = unsafe { session().dataTaskWithRequest_completionHandler(&native, &finished) };
    task.resume();
}

/// The app's own folder, which stays when the app closes and is part of backups.
///
/// # Panics
///
/// If iOS can't make the folder.
#[must_use]
pub fn folder() -> PathBuf {
    let folder = NSFileManager::defaultManager()
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::ApplicationSupportDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            None,
            true,
        )
        .expect("every app can have a support folder");
    let path = folder.path().expect("the folder is on this phone");
    PathBuf::from(path.to_string())
}

/// Read a value saved with [`storage_set`].
#[must_use]
pub fn storage_get(key: &str) -> Option<String> {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&NSString::from_str(key))
        .map(|value| value.to_string())
}

/// Save a value in the app's user defaults.
pub fn storage_set(key: &str, value: &str) {
    let value = NSString::from_str(value);
    // SAFETY: Strings are valid property list values.
    unsafe {
        NSUserDefaults::standardUserDefaults()
            .setObject_forKey(Some(&value), &NSString::from_str(key));
    }
}

/// Remove a saved value.
pub fn storage_remove(key: &str) {
    NSUserDefaults::standardUserDefaults().removeObjectForKey(&NSString::from_str(key));
}

fn has_haptics() -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    // SAFETY: Asking for the capabilities has no requirements.
    *KNOWN.get_or_init(|| unsafe { CHHapticEngine::capabilitiesForHardware().supportsHaptics() })
}

/// Describe the phone.
///
/// # Panics
///
/// If called away from the main thread.
#[must_use]
pub fn device() -> Device {
    let mtm = MainThreadMarker::new().expect("device details are read on the main thread");
    let device = UIDevice::currentDevice(mtm);
    Device {
        system: device.systemName().to_string(),
        version: device.systemVersion().to_string(),
        model: device.model().to_string(),
        language: NSLocale::preferredLanguages()
            .firstObject()
            .map(|language| language.to_string())
            .unwrap_or_default(),
        has_haptics: has_haptics(),
    }
}
