use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::BTreeSet,
    time::Duration,
};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_core_location::{
    CLAuthorizationStatus, CLError, CLLocation, CLLocationManager, CLLocationManagerDelegate,
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, ns_string};
use rust_native_phone_core::{
    Coordinate, LocationError, LocationFix, LocationPermission, Reply, Token,
};

use crate::{application::runtime, effects::reply};

thread_local! {
    static SERVICE: OnceCell<Retained<Locations>> = const { OnceCell::new() };
}

struct State {
    manager: Retained<CLLocationManager>,
    watching: Cell<bool>,
    running: Cell<bool>,
    pending: RefCell<BTreeSet<Token>>,
}

define_class!(
    // SAFETY: NSObject can be subclassed, and the delegate lives on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPLocations"]
    #[ivars = State]
    struct Locations;

    // SAFETY: NSObject implements the protocol.
    unsafe impl NSObjectProtocol for Locations {}

    // SAFETY: The manager was created on the main thread and delivers here on its run loop.
    unsafe impl CLLocationManagerDelegate for Locations {
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn authorization_changed(&self, _manager: &CLLocationManager) {
            if self.permission() != LocationPermission::NotDetermined {
                self.refresh();
            }
        }

        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn updated(&self, _manager: &CLLocationManager, locations: &NSArray<CLLocation>) {
            let Some(last) = locations.lastObject() else {
                return;
            };
            // SAFETY: Core Location supplied this CLLocation on the manager's run loop.
            let (point, accuracy) = unsafe {
                let accuracy = last.horizontalAccuracy();
                if accuracy < 0.0 || last.timestamp().timeIntervalSinceNow() < -15.0 {
                    return;
                }
                (last.coordinate(), accuracy)
            };
            self.deliver(Ok(LocationFix::new(
                Coordinate::new(point.latitude, point.longitude),
                Some(accuracy),
            )));
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn failed(&self, _manager: &CLLocationManager, error: &NSError) {
            match CLError(error.code()) {
                CLError::LocationUnknown => {}
                CLError::Denied => self.deliver(Err(LocationError::Denied)),
                _ => self.deliver(Err(LocationError::Unavailable)),
            }
        }
    }
);

impl Locations {
    fn shared(mtm: MainThreadMarker) -> Retained<Self> {
        SERVICE.with(|cell| {
            cell.get_or_init(|| {
                // SAFETY: The manager and its delegate are both created on the main thread.
                let manager = unsafe { CLLocationManager::new() };
                let this = Self::alloc(mtm).set_ivars(State {
                    manager,
                    watching: Cell::new(false),
                    running: Cell::new(false),
                    pending: RefCell::default(),
                });
                // SAFETY: NSObject's designated initializer, then a weak reference to a retained delegate.
                unsafe {
                    let this: Retained<Self> = msg_send![super(this), init];
                    this.ivars()
                        .manager
                        .setDelegate(Some(ProtocolObject::from_ref(&*this)));
                    this
                }
            })
            .clone()
        })
    }

    fn permission(&self) -> LocationPermission {
        // SAFETY: This property is available since iOS 14.
        match unsafe { self.ivars().manager.authorizationStatus() } {
            CLAuthorizationStatus::AuthorizedAlways
            | CLAuthorizationStatus::AuthorizedWhenInUse => LocationPermission::Granted,
            CLAuthorizationStatus::NotDetermined => LocationPermission::NotDetermined,
            _ => LocationPermission::Denied,
        }
    }

    fn refresh(&self) {
        let state = self.ivars();
        if !state.watching.get() && state.pending.borrow().is_empty() {
            if state.running.replace(false) {
                // SAFETY: This is the manager started below, on the same thread.
                unsafe { state.manager.stopUpdatingLocation() };
            }
            return;
        }
        if NSBundle::mainBundle()
            .objectForInfoDictionaryKey(ns_string!("NSLocationWhenInUseUsageDescription"))
            .is_none()
        {
            self.deliver(Err(LocationError::Unavailable));
            return;
        }
        match self.permission() {
            LocationPermission::Denied => self.deliver(Err(LocationError::Denied)),
            LocationPermission::NotDetermined => {
                // SAFETY: The usage description is present and only foreground access is requested.
                unsafe { state.manager.requestWhenInUseAuthorization() };
            }
            LocationPermission::Granted => {
                if !state.running.replace(true) {
                    // SAFETY: Authorization is current and the delegate handles fixes and errors.
                    unsafe { state.manager.startUpdatingLocation() };
                }
            }
        }
    }

    fn deliver(&self, result: Result<LocationFix, LocationError>) {
        let state = self.ivars();
        let tokens = state.pending.take();
        let watching = state.watching.get();
        if result.is_err() {
            state.watching.set(false);
        }
        if !state.watching.get() {
            self.refresh();
        }
        if watching {
            runtime().location_fix(result);
        }
        for token in tokens {
            reply(token, Reply::LocationFix(result));
        }
    }
}

pub(crate) fn can_show_user(mtm: MainThreadMarker) -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("NSLocationWhenInUseUsageDescription"))
        .is_some()
        && Locations::shared(mtm).permission() == LocationPermission::Granted
}

pub(crate) fn permission(token: Token, mtm: MainThreadMarker) {
    reply(
        token,
        Reply::LocationPermission(Locations::shared(mtm).permission()),
    );
}

pub(crate) fn watch(enabled: bool, mtm: MainThreadMarker) {
    let service = Locations::shared(mtm);
    service.ivars().watching.set(enabled);
    service.refresh();
}

pub(crate) fn once(token: Token, timeout: Duration, mtm: MainThreadMarker) {
    let service = Locations::shared(mtm);
    service.ivars().pending.borrow_mut().insert(token);
    let expire = move || {
        SERVICE.with(|cell| {
            let Some(service) = cell.get() else { return };
            let pending = service.ivars().pending.borrow_mut().remove(&token);
            if pending {
                service.refresh();
                reply(token, Reply::LocationFix(Err(LocationError::Timeout)));
            }
        });
    };
    let time = DispatchTime::try_from(timeout).unwrap_or(DispatchTime::NOW);
    if timeout.is_zero() || DispatchQueue::main().after(time, expire).is_err() {
        expire();
    } else {
        service.refresh();
    }
}
