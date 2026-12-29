use std::{cell::RefCell, ptr, time::Duration};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObjectProtocol, ProtocolObject},
};
use objc2_core_bluetooth::{
    CBAdvertisementDataLocalNameKey, CBCentralManager, CBCentralManagerDelegate, CBCharacteristic,
    CBCharacteristicProperties as Properties, CBCharacteristicWriteType, CBManagerState,
    CBPeripheral, CBPeripheralDelegate, CBService, CBUUID,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSNumber, NSObject, NSString};
use rust_native_phone_core::{
    BleAttribute, BleCharacteristic, BleDevice, BleEvent, BleService, BleValue, RadioError,
    RadioReply, RadioRequest, Token, ble_uuid,
};

use super::answer;

thread_local! {
    static ACTIVE: RefCell<Option<Session>> = const { RefCell::new(None) };
}

#[derive(PartialEq, Eq)]
enum Phase {
    Waiting,
    Scanning,
    Results,
    Connecting,
    Discovering(usize),
    Ready,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Operation {
    Read,
    Write,
    Notify(bool),
}

struct Pending {
    token: Token,
    index: usize,
    operation: Operation,
}

struct Session {
    delegate: Retained<Delegate>,
    central: Retained<CBCentralManager>,
    service: Retained<CBUUID>,
    token: Token,
    phase: Phase,
    devices: Vec<Retained<CBPeripheral>>,
    results: Vec<BleDevice>,
    connected: Option<Retained<CBPeripheral>>,
    characteristics: Vec<Retained<CBCharacteristic>>,
    pending: Option<Pending>,
}

define_class!(
    // SAFETY: A main-queue NSObject delegate without extra ivars.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPBluetoothCentral"]
    struct Delegate;

    // SAFETY: Inherited from NSObject.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: Each delegate belongs to one main-queue manager.
    unsafe impl CBCentralManagerDelegate for Delegate {
        #[unsafe(method(centralManagerDidUpdateState:))]
        fn changed(&self, central: &CBCentralManager) {
            // SAFETY: CoreBluetooth supplied the active manager on its queue.
            self.handle(|session| unsafe {
                match central.state() {
                    CBManagerState::PoweredOn => {
                        if session.phase == Phase::Waiting {
                            let filters = NSArray::from_slice(&[&*session.service]);
                            central.scanForPeripheralsWithServices_options(Some(&filters), None);
                            session.phase = Phase::Scanning;
                            let token = session.token;
                            after(5, move || {
                                ACTIVE.with_borrow_mut(|state| {
                                    if let Some(s) = state
                                        .as_mut()
                                        .filter(|s| s.token == token && s.phase == Phase::Scanning)
                                    {
                                        s.central.stopScan();
                                        s.phase = Phase::Results;
                                        answer(
                                            token,
                                            Ok(RadioReply::Devices(std::mem::take(&mut s.results))),
                                        );
                                    }
                                });
                            });
                        }
                        Ok(())
                    }
                    CBManagerState::Unknown if session.phase == Phase::Waiting => Ok(()),
                    CBManagerState::Unauthorized => Err(RadioError::Denied),
                    CBManagerState::PoweredOff => Err(RadioError::Disabled),
                    _ => Err(RadioError::Unavailable),
                }
            });
        }

        #[unsafe(method(centralManager:didDiscoverPeripheral:advertisementData:RSSI:))]
        fn found(
            &self,
            _: &CBCentralManager,
            device: &CBPeripheral,
            advertisement: &NSDictionary<NSString, AnyObject>,
            rssi: &NSNumber,
        ) {
            self.handle(|s| {
                if s.phase != Phase::Scanning
                    || s.devices.len() >= 64
                    || s.devices.iter().any(|d| ptr::eq(&**d, device))
                {
                    return Ok(());
                }
                // SAFETY: This CoreBluetooth key is a constant NSString.
                let name = advertisement
                    .objectForKey(unsafe { CBAdvertisementDataLocalNameKey })
                    .and_then(|v| v.downcast::<NSString>().ok())
                    .map(|v| v.to_string());
                s.results.push(BleDevice {
                    scan: s.token,
                    index: s.devices.len(),
                    name,
                    rssi: rssi.intValue(),
                });
                s.devices.push(device.retain());
                Ok(())
            });
        }

        #[unsafe(method(centralManager:didConnectPeripheral:))]
        fn connected(&self, _: &CBCentralManager, device: &CBPeripheral) {
            self.handle(|s| {
                if s.phase == Phase::Connecting {
                    // SAFETY: The manager connected this peripheral and retains its main-queue delegate through Session.
                    unsafe {
                        device.setDelegate(Some(ProtocolObject::from_ref(self)));
                        device.discoverServices(None);
                    }
                }
                Ok(())
            });
        }

        #[unsafe(method(centralManager:didFailToConnectPeripheral:error:))]
        fn failed(&self, _: &CBCentralManager, _: &CBPeripheral, _: Option<&NSError>) {
            self.handle(|_| Err(RadioError::Failed));
        }

        #[unsafe(method(centralManager:didDisconnectPeripheral:error:))]
        fn disconnected(&self, _: &CBCentralManager, _: &CBPeripheral, _: Option<&NSError>) {
            self.handle(|_| Err(RadioError::Disconnected));
        }
    }

    // SAFETY: All peripheral callbacks arrive on the manager's main queue.
    unsafe impl CBPeripheralDelegate for Delegate {
        #[unsafe(method(peripheral:didDiscoverServices:))]
        fn services(&self, device: &CBPeripheral, error: Option<&NSError>) {
            self.handle(|s| {
                if error.is_some() {
                    return Err(RadioError::Failed);
                }
                // SAFETY: Called after the peripheral finished discovery.
                unsafe {
                    let services = device.services().ok_or(RadioError::Failed)?;
                    s.phase = Phase::Discovering(services.count());
                    for service in services.iter() {
                        device.discoverCharacteristics_forService(None, &service);
                    }
                }
                s.ready(device)
            });
        }

        #[unsafe(method(peripheral:didDiscoverCharacteristicsForService:error:))]
        fn characteristics(&self, device: &CBPeripheral, _: &CBService, error: Option<&NSError>) {
            self.handle(|s| {
                if error.is_some() {
                    return Err(RadioError::Failed);
                }
                if let Phase::Discovering(remaining) = &mut s.phase {
                    *remaining -= 1;
                    s.ready(device)?;
                }
                Ok(())
            });
        }

        #[unsafe(method(peripheral:didModifyServices:))]
        fn invalidated(&self, _: &CBPeripheral, _: &NSArray<CBService>) {
            self.handle(|_| Err(RadioError::Disconnected));
        }

        #[unsafe(method(peripheral:didUpdateValueForCharacteristic:error:))]
        fn received(&self, _: &CBPeripheral, c: &CBCharacteristic, error: Option<&NSError>) {
            self.handle(|s| {
                let Some(index) = s.index(c) else {
                    return Ok(());
                };
                // SAFETY: The callback supplies a discovered characteristic on the main queue.
                let value = unsafe { c.value() }
                    .filter(|_| error.is_none())
                    .map(|data| BleValue(data.to_vec()))
                    .ok_or(RadioError::Failed);
                if let Some(p) = s.take(index, Operation::Read) {
                    answer(p.token, value.map(RadioReply::Value));
                // SAFETY: Notifications are tracked by this connected peripheral.
                } else if unsafe { c.isNotifying() } {
                    let attribute = BleAttribute {
                        connection: s.token,
                        index,
                    };
                    answer(
                        s.token,
                        Ok(RadioReply::Bluetooth(BleEvent::Notification(
                            attribute, value?,
                        ))),
                    );
                }
                Ok(())
            });
        }

        #[unsafe(method(peripheral:didWriteValueForCharacteristic:error:))]
        fn written(&self, _: &CBPeripheral, c: &CBCharacteristic, error: Option<&NSError>) {
            self.handle(|s| {
                if let Some(index) = s.index(c)
                    && let Some(p) = s.take(index, Operation::Write)
                {
                    complete(p.token, error.is_none());
                }
                Ok(())
            });
        }

        #[unsafe(method(peripheral:didUpdateNotificationStateForCharacteristic:error:))]
        fn subscribed(&self, _: &CBPeripheral, c: &CBCharacteristic, error: Option<&NSError>) {
            self.handle(|s| {
                if let Some(index) = s.index(c)
                    && let Some(Operation::Notify(enabled)) =
                        s.pending.as_ref().map(|p| p.operation)
                    && let Some(p) = s.take(index, Operation::Notify(enabled))
                {
                    // SAFETY: This callback reports the resulting subscription state.
                    complete(
                        p.token,
                        error.is_none() && unsafe { c.isNotifying() } == enabled,
                    );
                }
                Ok(())
            });
        }
    }
);

fn complete(token: Token, success: bool) {
    answer(
        token,
        success
            .then_some(RadioReply::Done)
            .ok_or(RadioError::Failed),
    );
}

impl Delegate {
    fn handle(&self, action: impl FnOnce(&mut Session) -> Result<(), RadioError>) {
        ACTIVE.with_borrow_mut(|state| {
            if let Some(s) = state.as_mut().filter(|s| ptr::eq(&*s.delegate, self))
                && let Err(error) = action(s)
            {
                terminate(state, error);
            }
        });
    }
}

impl Session {
    fn index(&self, c: &CBCharacteristic) -> Option<usize> {
        self.characteristics
            .iter()
            .position(|item| ptr::eq(&**item, c))
    }

    fn take(&mut self, index: usize, op: Operation) -> Option<Pending> {
        self.pending
            .take_if(|p| p.index == index && p.operation == op)
    }

    fn ready(&mut self, device: &CBPeripheral) -> Result<(), RadioError> {
        if self.phase != Phase::Discovering(0) {
            return Ok(());
        }
        let mut services = Vec::new();
        // SAFETY: All service and characteristic callbacks succeeded for this device.
        unsafe {
            for service in device.services().ok_or(RadioError::Failed)?.iter() {
                let mut characteristics = Vec::new();
                for c in service.characteristics().ok_or(RadioError::Failed)?.iter() {
                    let properties = c.properties();
                    characteristics.push(BleCharacteristic {
                        attribute: BleAttribute {
                            connection: self.token,
                            index: self.characteristics.len(),
                        },
                        uuid: uuid(&c.UUID())?,
                        readable: properties.contains(Properties::Read),
                        writable: properties.contains(Properties::Write),
                        notifiable: properties
                            .intersects(Properties::Notify | Properties::Indicate),
                    });
                    self.characteristics.push(c);
                }
                services.push(BleService {
                    uuid: uuid(&service.UUID())?,
                    characteristics,
                });
            }
        }
        self.phase = Phase::Ready;
        answer(
            self.token,
            Ok(RadioReply::Bluetooth(BleEvent::Connected(services))),
        );
        Ok(())
    }

    fn transact(
        &mut self,
        token: Token,
        attribute: BleAttribute,
        operation: Operation,
        value: &[u8],
    ) -> Result<(), RadioError> {
        if self.phase != Phase::Ready || self.token != attribute.connection {
            return Err(RadioError::Disconnected);
        }
        if self.pending.is_some() {
            return Err(RadioError::Busy);
        }
        let device = self.connected.as_ref().ok_or(RadioError::Disconnected)?;
        let c = self
            .characteristics
            .get(attribute.index)
            .ok_or(RadioError::Invalid)?;
        // SAFETY: The characteristic belongs to this live connection; requests are serialized.
        unsafe {
            let flags = c.properties();
            match operation {
                Operation::Read if flags.contains(Properties::Read) && !c.isNotifying() => {
                    device.readValueForCharacteristic(c);
                }
                Operation::Write if flags.contains(Properties::Write) => {
                    let mode = CBCharacteristicWriteType::WithResponse;
                    if value.len() > device.maximumWriteValueLengthForType(mode) {
                        return Err(RadioError::TooLarge);
                    }
                    device.writeValue_forCharacteristic_type(&NSData::with_bytes(value), c, mode);
                }
                Operation::Notify(enabled)
                    if flags.intersects(Properties::Notify | Properties::Indicate) =>
                {
                    device.setNotifyValue_forCharacteristic(enabled, c);
                }
                _ => return Err(RadioError::Unsupported),
            }
        }
        self.pending = Some(Pending {
            token,
            index: attribute.index,
            operation,
        });
        timeout(token, 15);
        Ok(())
    }
}

fn uuid(id: &CBUUID) -> Result<String, RadioError> {
    // SAFETY: A UUID returned by a discovered CoreBluetooth attribute.
    ble_uuid(&unsafe { id.UUIDString() }.to_string()).ok_or(RadioError::Invalid)
}

fn after(seconds: u64, action: impl FnOnce() + Send + Copy + 'static) {
    let delay = DispatchTime::try_from(Duration::from_secs(seconds)).unwrap_or(DispatchTime::NOW);
    if DispatchQueue::main().after(delay, action).is_err() {
        DispatchQueue::main().exec_async(action);
    }
}

fn timeout(token: Token, seconds: u64) {
    after(seconds, move || {
        ACTIVE.with_borrow_mut(|state| {
            if state.as_ref().is_some_and(|s| {
                (s.token == token && !matches!(s.phase, Phase::Results | Phase::Ready))
                    || s.pending.as_ref().is_some_and(|p| p.token == token)
            }) {
                terminate(state, RadioError::Timeout);
            }
        });
    });
}

fn terminate(state: &mut Option<Session>, error: RadioError) {
    let Some(s) = state.take() else { return };
    // SAFETY: Teardown on the manager's queue, detaching delegates before dropping them.
    unsafe {
        s.central.setDelegate(None);
        let powered = s.central.state() == CBManagerState::PoweredOn;
        if powered && s.phase == Phase::Scanning {
            s.central.stopScan();
        }
        if let Some(device) = s.connected {
            device.setDelegate(None);
            if powered {
                s.central.cancelPeripheralConnection(&device);
            }
        }
    }
    if let Some(p) = s.pending {
        answer(p.token, Err(error));
    }
    if s.phase != Phase::Results {
        answer(s.token, Err(error));
    }
}

pub(super) fn close() {
    ACTIVE.with_borrow_mut(|state| terminate(state, RadioError::Cancelled));
}

pub(super) fn perform(
    token: Token,
    request: RadioRequest,
    mtm: MainThreadMarker,
) -> Result<(), RadioError> {
    ACTIVE.with_borrow_mut(|state| {
        if let RadioRequest::Scan { service } = request {
            if state.as_ref().is_some_and(|s| s.phase != Phase::Results) {
                return Err(RadioError::Busy);
            }
            terminate(state, RadioError::Cancelled);
            // SAFETY: NSObject initialization; nil queue selects the main queue. Filter validated before entry.
            let (delegate, central, service) = unsafe {
                let delegate: Retained<Delegate> = msg_send![Delegate::alloc(mtm), init];
                let central = CBCentralManager::initWithDelegate_queue(
                    CBCentralManager::alloc(),
                    Some(ProtocolObject::from_ref(&*delegate)),
                    None,
                );
                let service = CBUUID::UUIDWithString(&NSString::from_str(&service));
                (delegate, central, service)
            };
            *state = Some(Session {
                delegate,
                central,
                service,
                token,
                phase: Phase::Waiting,
                devices: Vec::new(),
                results: Vec::new(),
                connected: None,
                characteristics: Vec::new(),
                pending: None,
            });
            timeout(token, 60);
            return Ok(());
        }
        let s = state.as_mut().ok_or(RadioError::Disconnected)?;
        match request {
            RadioRequest::Connect { scan, index } => {
                if s.phase != Phase::Results {
                    return Err(RadioError::Busy);
                }
                if s.token != scan || index >= s.devices.len() {
                    return Err(RadioError::Disconnected);
                }
                let device = s.devices.swap_remove(index);
                s.devices.clear();
                s.token = token;
                s.phase = Phase::Connecting;
                // SAFETY: This manager discovered the selected peripheral in its most recent scan.
                unsafe { s.central.connectPeripheral_options(&device, None) };
                s.connected = Some(device);
                timeout(token, 20);
                Ok(())
            }
            RadioRequest::Read { attribute } => s.transact(token, attribute, Operation::Read, &[]),
            RadioRequest::Write { attribute, value } => {
                s.transact(token, attribute, Operation::Write, &value.0)
            }
            RadioRequest::Subscribe { attribute, enabled } => {
                s.transact(token, attribute, Operation::Notify(enabled), &[])
            }
            _ => Err(RadioError::Invalid),
        }
    })
}
