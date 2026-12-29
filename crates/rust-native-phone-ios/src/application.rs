use std::{
    cell::{Cell, OnceCell, RefCell},
    panic,
    rc::Rc,
    sync::Arc,
};

use block2::DynBlock;
use dispatch2::DispatchQueue;
use objc2::{
    ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Allocated, Retained},
    runtime::NSObjectProtocol,
};
use objc2_foundation::{NSData, NSDictionary, NSError, NSObject, NSSet, NSString, ns_string};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIApplicationLaunchOptionsKey, UIApplicationState,
    UIBackgroundFetchResult, UIOpenURLContext, UIResponder, UIScene, UISceneConfiguration,
    UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIWindowScene,
    UIWindowSceneDelegate,
};
use rust_native_phone_core::{App, Event, Lifecycle, NodeId, PushError, Runtime, Slot, Value};

use crate::{
    adaptive::Window,
    backend::Uikit,
    notifications::{self, NotificationListener},
    push, style,
};

thread_local! {
    static RUNTIME: OnceCell<Rc<Runtime<Uikit>>> = const { OnceCell::new() };
    static LISTENER: Cell<Option<Retained<NotificationListener>>> = const { Cell::new(None) };
    /// Links and push events that arrived before the app had a window.
    static EARLY_EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

/// The running app. UIKit only calls back after [`run`] has set it.
pub(crate) fn runtime() -> Rc<Runtime<Uikit>> {
    RUNTIME.with(|cell| Rc::clone(cell.get().expect("the app is running on this thread")))
}

pub(crate) fn send(node: NodeId, slot: Slot, value: Value) {
    runtime().send(Event::input(node, slot, value));
}

unsafe extern "C" {
    fn NSLog(format: &NSString, ...);
}

/// Write to the system log, which is visible even when nothing is attached to the app.
fn log(message: &str) {
    let message = NSString::from_str(message);
    // SAFETY: The format takes exactly one object, and `message` is one.
    unsafe { NSLog(ns_string!("%@"), &*message) };
}

/// Launch the app. Call this from `main`; it never returns.
///
/// # Panics
///
/// If called away from the main thread or more than once.
pub fn run<S: 'static, M: 'static>(app: App<S, M>) -> ! {
    let mtm = MainThreadMarker::new().expect("the app must launch on the main thread");
    let print_panic = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log(&info.to_string().replace('\n', " "));
        print_panic(info);
    }));
    let program = app.into_program(Arc::new(|| {
        DispatchQueue::main().exec_async(|| runtime().send(Event::Wake));
    }));
    let started = Rc::new(Runtime::new(Uikit::new(mtm), program));
    RUNTIME.with(|cell| {
        assert!(cell.set(started).is_ok(), "the app is already running");
    });
    UIApplication::main(None, Some(&NSString::from_class(AppDelegate::class())), mtm)
}

define_class!(
    // SAFETY: `UIResponder` may be subclassed and `AppDelegate` doesn't implement `Drop`.
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPAppDelegate"]
    struct AppDelegate;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for AppDelegate {}

    // SAFETY: The signatures match UIKit's.
    unsafe impl UIApplicationDelegate for AppDelegate {
        #[unsafe(method(application:didFinishLaunchingWithOptions:))]
        fn did_finish_launching(
            &self,
            _application: &UIApplication,
            _options: Option<&NSDictionary<UIApplicationLaunchOptionsKey>>,
        ) -> bool {
            LISTENER.set(Some(NotificationListener::start()));
            #[cfg(feature = "background-jobs")]
            crate::background::register();
            crate::background_location::launch(self.mtm());
            true
        }

        #[unsafe(method(application:didRegisterForRemoteNotificationsWithDeviceToken:))]
        fn registered(&self, _application: &UIApplication, token: &NSData) {
            push::registered(token);
        }

        #[unsafe(method(application:didFailToRegisterForRemoteNotificationsWithError:))]
        fn registration_failed(&self, _application: &UIApplication, error: &NSError) {
            push::failed(PushError::Failed(error.localizedDescription().to_string()));
        }

        #[unsafe(method(application:didReceiveRemoteNotification:fetchCompletionHandler:))]
        fn received(
            &self,
            application: &UIApplication,
            info: &NSDictionary,
            done: &DynBlock<dyn Fn(UIBackgroundFetchResult)>,
        ) {
            if application.applicationState() == UIApplicationState::Active {
                push::receive_silent(info);
            }
            done.call((UIBackgroundFetchResult::NoData,));
        }

        #[unsafe(method_id(application:configurationForConnectingSceneSession:options:))]
        fn scene_configuration(
            &self,
            _application: &UIApplication,
            session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) -> Retained<UISceneConfiguration> {
            let configuration = UISceneConfiguration::configurationWithName_sessionRole(
                None,
                &session.role(),
                self.mtm(),
            );
            // SAFETY: `SceneDelegate` implements `UIWindowSceneDelegate`.
            unsafe { configuration.setDelegateClass(Some(SceneDelegate::class())) };
            configuration
        }
    }
);

fn open_links(links: &NSSet<UIOpenURLContext>) {
    for link in links {
        if let Some(link) = link.URL().absoluteString() {
            send_when_ready(Event::Link(link.to_string()));
        }
    }
}

pub(crate) fn send_when_ready(event: Event) {
    if runtime().backend().has_begun() {
        runtime().send(event);
    } else {
        EARLY_EVENTS.with_borrow_mut(|events| events.push(event));
    }
}

#[derive(Default)]
struct SceneState {
    window: OnceCell<Retained<Window>>,
    shown: Cell<bool>,
}

define_class!(
    // SAFETY: `UIResponder` may be subclassed and `SceneDelegate` doesn't implement `Drop`.
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPSceneDelegate"]
    #[ivars = SceneState]
    struct SceneDelegate;

    impl SceneDelegate {
        #[unsafe(method_id(init))]
        fn init(this: Allocated<Self>) -> Retained<Self> {
            let this = this.set_ivars(SceneState::default());
            // SAFETY: `init` is the designated initializer of `UIResponder`.
            unsafe { msg_send![super(this), init] }
        }
    }

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for SceneDelegate {}

    // SAFETY: The signatures match UIKit's.
    unsafe impl UISceneDelegate for SceneDelegate {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn will_connect(
            &self,
            scene: &UIScene,
            _session: &UISceneSession,
            options: &UISceneConnectionOptions,
        ) {
            let Some(scene) = scene.downcast_ref::<UIWindowScene>() else {
                return;
            };
            let window = Window::for_scene(scene);
            if let Some(accent) = style::custom_accent() {
                // SAFETY: The color is a valid `UIColor`.
                unsafe { window.setTintColor(Some(&accent)) };
            }
            let runtime = runtime();
            window.setRootViewController(Some(runtime.backend().root()));
            window.makeKeyAndVisible();
            window.measure();
            if runtime.backend().begin() {
                crate::activity::observe();
                runtime.start();
                crate::background_location::deliver_pending();
            }
            self.ivars().window.get_or_init(|| window);
            EARLY_EVENTS.take().into_iter().for_each(send_when_ready);
            if let Some(response) = options.notificationResponse() {
                notifications::respond(&response);
            }
            // SAFETY: The method takes nothing. UIKit returns null when no link opened the app,
            // although its header promises a set.
            let links: Option<Retained<NSSet<UIOpenURLContext>>> =
                unsafe { msg_send![options, URLContexts] };
            if let Some(links) = links {
                open_links(&links);
            }
            crate::links::connect(options);
        }

        #[unsafe(method(scene:continueUserActivity:))]
        fn continue_activity(&self, _scene: &UIScene, activity: &objc2_foundation::NSUserActivity) {
            crate::links::open(activity);
        }

        #[unsafe(method(scene:openURLContexts:))]
        fn open_urls(&self, _scene: &UIScene, links: &NSSet<UIOpenURLContext>) {
            open_links(links);
        }

        #[unsafe(method(sceneWillEnterForeground:))]
        fn will_enter_foreground(&self, _scene: &UIScene) {
            if self.ivars().shown.replace(true) {
                runtime().send(Event::Lifecycle(Lifecycle::Foreground));
            }
        }

        #[unsafe(method(sceneDidBecomeActive:))]
        fn active(&self, _scene: &UIScene) {
            crate::background_location::active();
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn did_enter_background(&self, _scene: &UIScene) {
            crate::radios::background();
            runtime().send(Event::Lifecycle(Lifecycle::Background));
        }
    }

    // SAFETY: The protocol's only required methods are inherited.
    unsafe impl UIWindowSceneDelegate for SceneDelegate {}
);
