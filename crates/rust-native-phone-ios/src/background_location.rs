#![allow(
    deprecated,
    reason = "Use Core Location's delegate API for synchronous region enumeration and registration callbacks."
)]

use std::{
    cell::{Cell, OnceCell, RefCell},
    time::Duration,
};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_core_location::{
    CLAccuracyAuthorization, CLAuthorizationStatus, CLCircularRegion, CLError, CLLocation,
    CLLocationCoordinate2D, CLLocationManager, CLLocationManagerDelegate, CLRegion,
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSString, ns_string};
use objc2_ui_kit::{UIApplication, UIApplicationState, UIBackgroundRefreshStatus};
use rust_native_phone_core::{
    BackgroundLocationError as Error, BackgroundLocationEvent as Update,
    BackgroundLocationOperation as Operation, BackgroundLocationPermission as Permission,
    BackgroundLocationStatus, Coordinate, Event, Geofence, Reply, Token,
};

use crate::{application::runtime, effects};

const PREFIX: &str = "rnp.geofence.";
const QUEUE: &str = "rnp.geofence.events";

thread_local! {
    static SERVICE: OnceCell<Retained<Locations>> = const { OnceCell::new() };
}

struct State {
    manager: Retained<CLLocationManager>,
    running: Cell<bool>,
    asking: Cell<Option<Token>>,
    registering: RefCell<Option<(Retained<CLCircularRegion>, Token)>>,
}

define_class!(
    // SAFETY: NSObject supports subclassing and all callbacks use the main run loop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPBackgroundLocations"]
    #[ivars = State]
    struct Locations;

    // SAFETY: NSObject implements this protocol.
    unsafe impl NSObjectProtocol for Locations {}

    // SAFETY: Signatures match Core Location and the manager is created on the main thread.
    unsafe impl CLLocationManagerDelegate for Locations {
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn authorization_changed(&self, _manager: &CLLocationManager) {
            let permission = self.permission();
            if permission != Permission::WhenInUse {
                self.finish_permission();
            }
            if matches!(permission, Permission::Denied | Permission::NotDetermined) {
                self.fail(Error::Denied);
            }
            if permission != Permission::Always {
                self.cancel_registration(Error::Denied);
            }
        }

        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn updated(&self, _manager: &CLLocationManager, locations: &NSArray<CLLocation>) {
            if !self.ivars().running.get() {
                return;
            }
            let Some(last) = locations.lastObject() else {
                return;
            };
            // SAFETY: The manager supplied a CLLocation on its delegate queue.
            let point = unsafe {
                if last.horizontalAccuracy() < 0.0
                    || last.timestamp().timeIntervalSinceNow() < -15.0
                {
                    return;
                }
                last.coordinate()
            };
            send(Update::Position(Coordinate::new(
                point.latitude,
                point.longitude,
            )));
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn failed(&self, _manager: &CLLocationManager, error: &NSError) {
            match CLError(error.code()) {
                CLError::LocationUnknown => {}
                CLError::Denied => self.fail(Error::Denied),
                _ => self.fail(Error::Unavailable),
            }
        }

        #[unsafe(method(locationManager:didStartMonitoringForRegion:))]
        fn registered(&self, _manager: &CLLocationManager, region: &CLRegion) {
            if let Some(id) = name(region) {
                self.finish_region(Some(&id), Ok(()));
            }
        }

        #[unsafe(method(locationManager:monitoringDidFailForRegion:withError:))]
        fn region_error(
            &self,
            _manager: &CLLocationManager,
            region: Option<&CLRegion>,
            error: &NSError,
        ) {
            let id = region.and_then(name);
            if region.is_some() && id.is_none() {
                return;
            }
            let reason = match CLError(error.code()) {
                CLError::RegionMonitoringDenied | CLError::Denied => Error::Denied,
                _ => Error::Unavailable,
            };
            if !self.finish_region(id.as_deref(), Err(reason)) && runtime().backend().has_begun() {
                send(Update::Failed(reason));
            }
        }

        #[unsafe(method(locationManager:didEnterRegion:))]
        fn entered(&self, _manager: &CLLocationManager, region: &CLRegion) {
            transition(region, true);
        }

        #[unsafe(method(locationManager:didExitRegion:))]
        fn exited(&self, _manager: &CLLocationManager, region: &CLRegion) {
            transition(region, false);
        }
    }
);

fn send(event: Update) {
    runtime().send(Event::BackgroundLocation(event));
}

fn deadline(token: Token) {
    let time = DispatchTime::try_from(Duration::from_secs(30)).unwrap_or(DispatchTime::NOW);
    let expire = move || {
        SERVICE.with(|cell| {
            let Some(service) = cell.get() else { return };
            let state = service.ivars();
            if state.asking.get() == Some(token) {
                service.finish_permission();
            } else if state
                .registering
                .borrow()
                .as_ref()
                .is_some_and(|(_, pending)| *pending == token)
            {
                service.cancel_registration(Error::Unavailable);
            }
        });
    };
    if DispatchQueue::main().after(time, expire).is_err() {
        expire();
    }
}

fn name(region: &CLRegion) -> Option<String> {
    // SAFETY: The identifier is an immutable string owned by Core Location.
    unsafe { region.identifier() }
        .to_string()
        .strip_prefix(PREFIX)
        .map(str::to_owned)
}

fn transition(region: &CLRegion, entering: bool) {
    let Some(id) = name(region) else { return };
    if runtime().backend().has_begun() {
        send(if entering {
            Update::Entered(id)
        } else {
            Update::Exited(id)
        });
        return;
    }
    let mut queue = pending();
    queue.push((entering, id));
    if queue.len() > 32 {
        queue.remove(0);
    }
    if let Ok(value) = serde_json::to_string(&queue) {
        effects::storage_set(QUEUE, &value);
    }
}

fn pending() -> Vec<(bool, String)> {
    effects::storage_get(QUEUE)
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

pub(crate) fn deliver_pending() {
    if SERVICE.with(|cell| cell.get().is_none()) {
        return;
    }
    let queue = pending();
    effects::storage_remove(QUEUE);
    for (entering, id) in queue {
        send(if entering {
            Update::Entered(id)
        } else {
            Update::Exited(id)
        });
    }
}

fn declared(key: &NSString) -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(key)
        .and_then(|value| value.downcast::<NSString>().ok())
        .is_some_and(|value| !value.to_string().trim().is_empty())
}

fn regions_enabled() -> bool {
    declared(ns_string!("NSLocationAlwaysAndWhenInUseUsageDescription"))
}

fn updates_enabled() -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("UIBackgroundModes"))
        .and_then(|value| value.downcast::<NSArray>().ok())
        .is_some_and(|modes| {
            modes.iter().any(|mode| {
                mode.downcast_ref::<NSString>()
                    .is_some_and(|v| v == ns_string!("location"))
            })
        })
}

pub(crate) fn launch(mtm: MainThreadMarker) {
    if !declared(ns_string!("NSLocationWhenInUseUsageDescription"))
        || !(regions_enabled() || updates_enabled())
    {
        return;
    }
    SERVICE.with(|cell| {
        cell.get_or_init(|| {
            // SAFETY: Core Location attaches the manager to this main run loop.
            let manager = unsafe { CLLocationManager::new() };
            let this = Locations::alloc(mtm).set_ivars(State {
                manager,
                running: Cell::new(false),
                asking: Cell::new(None),
                registering: RefCell::default(),
            });
            // SAFETY: NSObject's designated initializer, followed by a weak, main-thread delegate.
            unsafe {
                let this: Retained<Locations> = msg_send![super(this), init];
                this.ivars()
                    .manager
                    .setDelegate(Some(ProtocolObject::from_ref(&*this)));
                this
            }
        });
    });
}

pub(crate) fn active() {
    SERVICE.with(|cell| {
        if let Some(service) = cell.get() {
            service.finish_permission();
        }
    });
}

pub(crate) fn perform(token: Token, operation: Operation, mtm: MainThreadMarker) {
    SERVICE.with(|cell| {
        let Some(service) = cell.get() else {
            effects::reply(token, Reply::BackgroundLocation(Err(Error::Unavailable)));
            return;
        };
        if let Err(error) = service.perform(token, operation, mtm) {
            effects::reply(token, Reply::BackgroundLocation(Err(error)));
        }
    });
}

impl Locations {
    fn permission(&self) -> Permission {
        // SAFETY: The manager was initialized on this thread.
        match unsafe { self.ivars().manager.authorizationStatus() } {
            CLAuthorizationStatus::NotDetermined => Permission::NotDetermined,
            CLAuthorizationStatus::AuthorizedWhenInUse => Permission::WhenInUse,
            CLAuthorizationStatus::AuthorizedAlways => Permission::Always,
            _ => Permission::Denied,
        }
    }

    fn answer(&self, token: Token, result: Result<(), Error>) {
        effects::reply(
            token,
            Reply::BackgroundLocation(result.map(|()| {
                // SAFETY: Core Location returns a snapshot of the app's regions.
                let regions = unsafe { self.ivars().manager.monitoredRegions() };
                let mut geofences: Vec<_> =
                    regions.iter().filter_map(|region| name(&region)).collect();
                geofences.sort();
                BackgroundLocationStatus {
                    permission: self.permission(),
                    updating: self.ivars().running.get(),
                    geofences,
                }
            })),
        );
    }

    fn finish_permission(&self) {
        if let Some(token) = self.ivars().asking.take() {
            self.answer(token, Ok(()));
        }
    }

    fn finish_region(&self, id: Option<&str>, result: Result<(), Error>) -> bool {
        let pending = &self.ivars().registering;
        if id.is_some()
            && pending
                .borrow()
                .as_ref()
                .and_then(|(region, _)| name(region))
                .as_deref()
                != id
        {
            return false;
        }
        let Some((_, token)) = pending.take() else {
            return false;
        };
        self.answer(token, result);
        true
    }

    fn cancel_registration(&self, error: Error) {
        if let Some((region, token)) = self.ivars().registering.take() {
            // SAFETY: This manager submitted the retained region and owns its registration.
            unsafe { self.ivars().manager.stopMonitoringForRegion(&region) };
            self.answer(token, Err(error));
        }
    }

    fn stop(&self) {
        if self.ivars().running.replace(false) {
            // SAFETY: Only reached after starting this manager with the location background mode.
            unsafe {
                self.ivars().manager.stopUpdatingLocation();
                self.ivars()
                    .manager
                    .setAllowsBackgroundLocationUpdates(false);
            }
        }
    }

    fn fail(&self, reason: Error) {
        if self.ivars().running.get() {
            self.stop();
            send(Update::Failed(reason));
        }
    }

    fn perform(
        &self,
        token: Token,
        operation: Operation,
        mtm: MainThreadMarker,
    ) -> Result<(), Error> {
        let manager = &self.ivars().manager;
        let configured = match operation {
            Operation::Status => true,
            Operation::Start | Operation::Stop => updates_enabled(),
            Operation::RequestPermission | Operation::Monitor(_) | Operation::StopGeofence(_) => {
                regions_enabled()
            }
        };
        if !configured {
            return Err(Error::Unavailable);
        }
        if matches!(
            operation,
            Operation::Start | Operation::RequestPermission | Operation::Monitor(_)
        ) {
            // SAFETY: This is a class property without arguments.
            let enabled = unsafe { CLLocationManager::locationServicesEnabled_class() };
            if UIApplication::sharedApplication(mtm).applicationState()
                != UIApplicationState::Active
                || !enabled
            {
                return Err(Error::Unavailable);
            }
            if matches!(
                self.permission(),
                Permission::NotDetermined | Permission::Denied
            ) {
                return Err(Error::Denied);
            }
        }
        match operation {
            Operation::Status => {}
            Operation::RequestPermission => {
                if self.ivars().asking.get().is_some() {
                    return Err(Error::Busy);
                }
                if self.permission() == Permission::WhenInUse {
                    self.ivars().asking.set(Some(token));
                    // SAFETY: Both descriptions are present and foreground access is granted.
                    unsafe { manager.requestAlwaysAuthorization() };
                    deadline(token);
                    return Ok(());
                }
            }
            Operation::Start => {
                if !self.ivars().running.replace(true) {
                    // SAFETY: The bundle declares UIBackgroundModes/location and has foreground access.
                    unsafe {
                        manager.setDistanceFilter(10.0);
                        manager.setShowsBackgroundLocationIndicator(true);
                        manager.setAllowsBackgroundLocationUpdates(true);
                        manager.setPausesLocationUpdatesAutomatically(false);
                        manager.startUpdatingLocation();
                    }
                }
            }
            Operation::Stop => self.stop(),
            Operation::Monitor(fence) => return self.monitor(token, &fence, mtm),
            Operation::StopGeofence(id) => {
                if self
                    .ivars()
                    .registering
                    .borrow()
                    .as_ref()
                    .is_some_and(|(region, _)| name(region).as_deref() == Some(id.as_str()))
                {
                    self.cancel_registration(Error::Unavailable);
                }
                // SAFETY: Stop only framework-owned regions returned by this manager.
                unsafe {
                    for region in manager.monitoredRegions().iter() {
                        if name(&region).as_deref() == Some(&id) {
                            manager.stopMonitoringForRegion(&region);
                        }
                    }
                }
            }
        }
        self.answer(token, Ok(()));
        Ok(())
    }

    fn monitor(&self, token: Token, fence: &Geofence, mtm: MainThreadMarker) -> Result<(), Error> {
        let state = self.ivars();
        let manager = &state.manager;
        // SAFETY: Availability and authorization are queried on the main run loop.
        unsafe {
            if !CLLocationManager::isMonitoringAvailableForClass(CLCircularRegion::class())
                || UIApplication::sharedApplication(mtm).backgroundRefreshStatus()
                    != UIBackgroundRefreshStatus::Available
            {
                return Err(Error::Unavailable);
            }
            if self.permission() != Permission::Always
                || manager.accuracyAuthorization() != CLAccuracyAuthorization::FullAccuracy
            {
                return Err(Error::Denied);
            }
            if fence.radius_meters() > manager.maximumRegionMonitoringDistance() {
                return Err(Error::InvalidRegion);
            }
            let regions = manager.monitoredRegions();
            if state.registering.borrow().is_some()
                || regions
                    .iter()
                    .any(|region| name(&region).as_deref() == Some(fence.id()))
            {
                return Err(Error::Busy);
            }
            if regions.len() >= 20 {
                return Err(Error::Limit);
            }
        }
        let center = CLLocationCoordinate2D {
            latitude: fence.center().latitude,
            longitude: fence.center().longitude,
        };
        let id = NSString::from_str(&format!("{PREFIX}{}", fence.id()));
        // SAFETY: Geofence validates the center and radius, and the identifier is nonempty.
        unsafe {
            let region = CLCircularRegion::initWithCenter_radius_identifier(
                CLCircularRegion::alloc(),
                center,
                fence.radius_meters(),
                &id,
            );
            region.setNotifyOnEntry(true);
            region.setNotifyOnExit(true);
            state.registering.replace(Some((region.clone(), token)));
            manager.startMonitoringForRegion(&region);
        }
        deadline(token);
        Ok(())
    }
}
