use std::fmt;

use crate::{
    Commands, Effect, EffectKind, Reply,
    commands::{Callback, Pending},
    effect::next_token,
};

/// A public NFC Data Exchange Format record, not a raw tag command.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NdefRecord {
    /// Type name format (0–5). Chunked and reserved records aren't writable.
    pub tnf: u8,
    /// Type field, for example `b"T"` for a well-known text record.
    pub kind: Vec<u8>,
    /// Optional record identifier, not the tag's serial number.
    pub id: Vec<u8>,
    /// Record contents, including any type-specific headers.
    pub payload: Vec<u8>,
}

impl fmt::Debug for NdefRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NdefRecord")
            .field("tnf", &self.tnf)
            .field("length", &self.payload.len())
            .finish_non_exhaustive()
    }
}

impl NdefRecord {
    /// Make a UTF-8 Text RTD with the language code `en`.
    pub fn text(text: &str) -> Self {
        Self {
            tnf: 1,
            kind: vec![b'T'],
            id: Vec::new(),
            payload: [b"\x02en".as_slice(), text.as_bytes()].concat(),
        }
    }

    /// Read a well-known UTF-8 text record, skipping its language code.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        let (&status, body) = self.payload.split_first()?;
        if self.tnf != 1 || self.kind != b"T" || status > 63 {
            return None;
        }
        std::str::from_utf8(body.get(usize::from(status)..)?).ok()
    }

    fn valid(&self) -> bool {
        self.kind.len() <= 255
            && self.id.len() <= 255
            && match self.tnf {
                0 => self.kind.is_empty() && self.id.is_empty() && self.payload.is_empty(),
                1..=4 => !self.kind.is_empty(),
                5 => self.kind.is_empty(),
                _ => false,
            }
    }
}

/// A radio operation failed. A cancelled write may have reached the device already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[non_exhaustive]
pub enum RadioError {
    /// Access refused or restricted by the system.
    Denied,
    /// Hardware, permission declarations or build support missing.
    Unavailable,
    /// The radio or a required system service is off.
    Disabled,
    /// Another operation is in progress.
    Busy,
    /// Stopped by the user, app or lifecycle.
    Cancelled,
    /// No response before the deadline.
    Timeout,
    /// No longer connected or the selected device has expired.
    Disconnected,
    /// Invalid UUID, attribute or message.
    Invalid,
    /// Unsupported operation on this characteristic or tag.
    Unsupported,
    /// The value doesn't fit.
    TooLarge,
    /// The device, tag or platform reported a failure.
    Failed,
}

impl fmt::Display for RadioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Denied => "Access denied",
            Self::Unavailable => "Not available on this device or build",
            Self::Disabled => "Radio or required system service is off",
            Self::Busy => "Another operation is in progress",
            Self::Cancelled => "Cancelled",
            Self::Timeout => "Timed out",
            Self::Disconnected => "Device disconnected or expired",
            Self::Invalid => "Invalid request",
            Self::Unsupported => "Not supported by this device or tag",
            Self::TooLarge => "Value too large",
            Self::Failed => "Could not complete the operation",
        })
    }
}

impl std::error::Error for RadioError {}

/// Bytes exchanged with a peripheral. Debug output omits the contents.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BleValue(pub Vec<u8>);

impl fmt::Debug for BleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BleValue({} bytes)", self.0.len())
    }
}

/// A peripheral from this foreground scan. No persistent hardware address is exposed.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub struct BleDevice {
    /// Scan generation.
    pub scan: u32,
    /// Position in that scan.
    pub index: usize,
    /// Untrusted advertised name, if available.
    pub name: Option<String>,
    /// Received signal strength in dBm.
    pub rssi: i32,
}

impl fmt::Debug for BleDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BleDevice")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

/// Identifies a characteristic for the lifetime of one connection, even with repeated UUIDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BleAttribute {
    /// Connection generation.
    pub connection: u32,
    /// Index across all services.
    pub index: usize,
}

/// A discovered GATT characteristic.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub struct BleCharacteristic {
    /// Use this handle for reads, writes and subscriptions.
    pub attribute: BleAttribute,
    /// Lowercase 128-bit UUID.
    pub uuid: String,
    /// Can be read.
    pub readable: bool,
    /// Supports writes with a response.
    pub writable: bool,
    /// Supports notifications or indications.
    pub notifiable: bool,
}

/// A discovered GATT service.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub struct BleService {
    /// Lowercase 128-bit UUID.
    pub uuid: String,
    /// Discovered characteristics in this service.
    pub characteristics: Vec<BleCharacteristic>,
}

/// Messages from one connection. An error ends the connection.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub enum BleEvent {
    /// Connection and discovery finished.
    Connected(Vec<BleService>),
    /// A subscribed value changed.
    Notification(BleAttribute, BleValue),
}

/// Expand a 16-, 32- or 128-bit Bluetooth UUID to the canonical form used in discovery.
#[must_use]
pub fn ble_uuid(uuid: &str) -> Option<String> {
    match uuid.len() {
        4 | 8 if uuid.bytes().all(|c| c.is_ascii_hexdigit()) => Some(format!(
            "{:0>8}-0000-1000-8000-00805f9b34fb",
            uuid.to_ascii_lowercase()
        )),
        36 if uuid.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        }) =>
        {
            Some(uuid.to_ascii_lowercase())
        }
        _ => None,
    }
}

/// Native radio effects, exposed for tests and platform implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(tag = "op"))]
pub enum RadioRequest {
    /// Scan for one advertised service.
    Scan {
        /// Bluetooth service UUID.
        service: String,
    },
    /// Connect to a scan result.
    Connect {
        /// Scan generation.
        scan: u32,
        /// Device index.
        index: usize,
    },
    /// Read a characteristic.
    Read {
        /// Connection-scoped handle.
        attribute: BleAttribute,
    },
    /// Write with response.
    Write {
        /// Connection-scoped handle.
        attribute: BleAttribute,
        /// Bytes to send.
        value: BleValue,
    },
    /// Change the notification state.
    Subscribe {
        /// Connection-scoped handle.
        attribute: BleAttribute,
        /// Enable rather than disable.
        enabled: bool,
    },
    /// Stop scanning, forget results and disconnect.
    CloseBle,
    /// Read a single NDEF tag.
    ReadNdef,
    /// Replace one tag's message.
    WriteNdef {
        /// Complete message.
        records: Vec<NdefRecord>,
    },
    /// Cancel the active NDEF session.
    CancelNdef,
}

impl RadioRequest {
    pub(crate) fn accepts(&self, reply: &Reply) -> bool {
        match reply {
            Reply::Radio(Ok(RadioReply::Bluetooth(_))) => matches!(self, Self::Connect { .. }),
            Reply::Radio(Ok(RadioReply::Devices(_))) => matches!(self, Self::Scan { .. }),
            Reply::Radio(Ok(RadioReply::Value(_))) => matches!(self, Self::Read { .. }),
            Reply::Radio(Ok(RadioReply::Ndef(_))) => matches!(self, Self::ReadNdef),
            Reply::Radio(Ok(RadioReply::Done)) => matches!(
                self,
                Self::Write { .. } | Self::Subscribe { .. } | Self::WriteNdef { .. }
            ),
            Reply::Radio(Err(_)) => true,
            _ => false,
        }
    }

    /// Check before starting a native operation.
    ///
    /// # Errors
    /// Returns `Invalid` for malformed inputs or `TooLarge` for overlong writes.
    pub fn validate(&self) -> Result<(), RadioError> {
        match self {
            Self::Scan { service } if ble_uuid(service).is_none() => Err(RadioError::Invalid),
            Self::Write { value, .. } if value.0.len() > 512 => Err(RadioError::TooLarge),
            Self::WriteNdef { records } => {
                if records.is_empty() || !records.iter().all(NdefRecord::valid) {
                    return Err(RadioError::Invalid);
                }
                if records
                    .iter()
                    .map(|r| r.kind.len() + r.id.len() + r.payload.len() + 3)
                    .sum::<usize>()
                    > 65535
                {
                    return Err(RadioError::TooLarge);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Successful answers from the native radio services.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub enum RadioReply {
    /// Scan finished.
    Devices(Vec<BleDevice>),
    /// Connection event.
    Bluetooth(BleEvent),
    /// Read result.
    Value(BleValue),
    /// Complete message from the selected tag.
    Ndef(Vec<NdefRecord>),
    /// Write or subscription change acknowledged.
    Done,
}

impl<M: 'static> Commands<M> {
    fn radio<T: 'static>(
        &mut self,
        request: RadioRequest,
        extract: fn(RadioReply) -> Option<T>,
        message: impl FnOnce(Result<T, RadioError>) -> M + 'static,
    ) {
        self.ask(EffectKind::Radio(request), move |reply| {
            let Reply::Radio(answer) = reply else {
                return None;
            };
            Some(message(
                answer.and_then(|reply| extract(reply).ok_or(RadioError::Failed)),
            ))
        });
    }

    /// Ask for access if needed and scan for one advertised service for five seconds.
    pub fn ble_scan(
        &mut self,
        service: impl Into<String>,
        message: impl FnOnce(Result<Vec<BleDevice>, RadioError>) -> M + 'static,
    ) {
        self.radio(
            RadioRequest::Scan {
                service: service.into(),
            },
            |reply| match reply {
                RadioReply::Devices(devices) => Some(devices),
                _ => None,
            },
            message,
        );
    }

    /// Connect to a scan result, discover services and receive notifications until an error or close.
    pub fn ble_connect(
        &mut self,
        device: &BleDevice,
        message: impl Fn(Result<BleEvent, RadioError>) -> M + 'static,
    ) {
        self.pending.push(Pending {
            effect: Effect {
                token: next_token(),
                kind: EffectKind::Radio(RadioRequest::Connect {
                    scan: device.scan,
                    index: device.index,
                }),
            },
            reply: Some(Callback::Bluetooth(Box::new(message))),
        });
    }

    /// Read an unsubscribed characteristic.
    pub fn ble_read(
        &mut self,
        attribute: BleAttribute,
        message: impl FnOnce(Result<Vec<u8>, RadioError>) -> M + 'static,
    ) {
        self.radio(
            RadioRequest::Read { attribute },
            |reply| match reply {
                RadioReply::Value(value) => Some(value.0),
                _ => None,
            },
            message,
        );
    }

    /// Write a value with response.
    pub fn ble_write(
        &mut self,
        attribute: BleAttribute,
        value: impl Into<Vec<u8>>,
        message: impl FnOnce(Result<(), RadioError>) -> M + 'static,
    ) {
        self.radio(
            RadioRequest::Write {
                attribute,
                value: BleValue(value.into()),
            },
            done,
            message,
        );
    }

    /// Subscribe to notifications or indications through the connection's message.
    pub fn ble_subscribe(
        &mut self,
        attribute: BleAttribute,
        message: impl FnOnce(Result<(), RadioError>) -> M + 'static,
    ) {
        self.radio(
            RadioRequest::Subscribe {
                attribute,
                enabled: true,
            },
            done,
            message,
        );
    }

    /// Stop notifications for a characteristic.
    pub fn ble_unsubscribe(
        &mut self,
        attribute: BleAttribute,
        message: impl FnOnce(Result<(), RadioError>) -> M + 'static,
    ) {
        self.radio(
            RadioRequest::Subscribe {
                attribute,
                enabled: false,
            },
            done,
            message,
        );
    }

    /// Stop scanning, forget nearby devices and end the connection with `Cancelled`.
    pub fn ble_close(&mut self) {
        self.push(EffectKind::Radio(RadioRequest::CloseBle));
    }

    /// After a user action, wait for one formatted tag and read its NDEF records.
    pub fn read_ndef(
        &mut self,
        message: impl FnOnce(Result<Vec<NdefRecord>, RadioError>) -> M + 'static,
    ) {
        self.radio(
            RadioRequest::ReadNdef,
            |reply| match reply {
                RadioReply::Ndef(records) => Some(records),
                _ => None,
            },
            message,
        );
    }

    /// After user confirmation, replace a writable NDEF tag's whole message.
    pub fn write_ndef(
        &mut self,
        records: Vec<NdefRecord>,
        message: impl FnOnce(Result<(), RadioError>) -> M + 'static,
    ) {
        self.radio(RadioRequest::WriteNdef { records }, done, message);
    }

    /// Stop waiting for a tag. An in-flight write cannot be undone.
    pub fn cancel_ndef(&mut self) {
        self.push(EffectKind::Radio(RadioRequest::CancelNdef));
    }
}

fn done(reply: RadioReply) -> Option<()> {
    matches!(reply, RadioReply::Done).then_some(())
}
