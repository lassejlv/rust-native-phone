use rust_native_phone::{
    BleAttribute, BleCharacteristic, BleDevice, BleEvent, ButtonStyle, Color, Commands, Confirm,
    NdefRecord, RadioError, Role, TextStyle, View, ble_uuid,
};

use crate::state::{Msg as AppMsg, Msg::Radio, Page};

#[derive(Debug, Default)]
pub struct State {
    ble: Bluetooth,
    busy: bool,
    status: String,
}

#[derive(Debug, Default)]
enum Bluetooth {
    #[default]
    Idle,
    Scanning,
    Results(Vec<BleDevice>),
    Connecting,
    Battery(BleCharacteristic, bool),
}

#[derive(Debug)]
pub enum Msg {
    Scan,
    Found(Result<Vec<BleDevice>, RadioError>),
    Connect(usize),
    Event(Result<BleEvent, RadioError>),
    Read(BleAttribute),
    Level(Result<Vec<u8>, RadioError>),
    Watch(BleAttribute, bool),
    Watching(bool, Result<(), RadioError>),
    ReadTag,
    Tag(Result<Vec<NdefRecord>, RadioError>),
    ConfirmWrite,
    Write,
    Written(Result<(), RadioError>),
    Cancel,
}

impl State {
    pub fn bluetooth(&self, v: &mut View<AppMsg>) {
        match &self.ble {
            Bluetooth::Idle | Bluetooth::Results(_) => {
                v.label("Find accessories that advertise the Bluetooth battery service.")
                    .color(Color::Secondary);
                v.button("Scan for 5 seconds", Radio(Msg::Scan));
                if let Bluetooth::Results(devices) = &self.ble {
                    for (index, device) in devices.iter().enumerate() {
                        let name = device.name.as_deref().unwrap_or("Accessory");
                        v.button(
                            format!("Connect to {name} · {}", index + 1),
                            Radio(Msg::Connect(index)),
                        )
                        .style(ButtonStyle::Plain);
                    }
                }
            }
            Bluetooth::Scanning | Bluetooth::Connecting => {
                v.button("Cancel", Radio(Msg::Cancel))
                    .style(ButtonStyle::Plain);
            }
            Bluetooth::Battery(level, watching) => {
                v.label("Battery level").style(TextStyle::Headline);
                if !self.busy {
                    if level.readable && !watching {
                        v.button("Read battery", Radio(Msg::Read(level.attribute)));
                    }
                    if level.notifiable {
                        v.button(
                            if *watching {
                                "Stop updates"
                            } else {
                                "Watch battery"
                            },
                            Radio(Msg::Watch(level.attribute, !watching)),
                        )
                        .style(ButtonStyle::Tonal);
                    }
                }
                v.button("Disconnect", Radio(Msg::Cancel))
                    .style(ButtonStyle::Plain);
            }
        }
        if !self.status.is_empty() {
            v.label(&self.status);
        }
    }

    pub fn nfc(&self, v: &mut View<AppMsg>) {
        if self.busy {
            v.label("Hold the phone near one NDEF tag.");
            v.button("Cancel", Radio(Msg::Cancel))
                .style(ButtonStyle::Plain);
        } else {
            v.label("Use a sample NDEF tag you own.")
                .color(Color::Secondary);
            v.button("Read tag", Radio(Msg::ReadTag));
            v.button("Write “Hello”", Radio(Msg::ConfirmWrite))
                .style(ButtonStyle::Plain);
        }
        if !self.status.is_empty() {
            v.label(&self.status);
        }
    }

    pub fn close(&mut self, commands: &mut Commands<AppMsg>) {
        if !matches!(self.ble, Bluetooth::Idle) {
            commands.ble_close();
        } else if self.busy {
            commands.cancel_ndef();
        }
        *self = Self::default();
    }

    pub fn update(&mut self, page: Option<Page>, msg: Msg, commands: &mut Commands<AppMsg>) {
        if !matches!(page, Some(Page::Bluetooth | Page::Nfc)) {
            return;
        }
        match msg {
            Msg::Scan => {
                self.ble = Bluetooth::Scanning;
                self.status = "Looking for accessories…".into();
                commands.ble_scan("180f", |result| Radio(Msg::Found(result)));
            }
            Msg::Found(result) if matches!(self.ble, Bluetooth::Scanning) => match result {
                Ok(devices) => {
                    self.status = if devices.is_empty() {
                        "No accessories found".into()
                    } else {
                        String::new()
                    };
                    self.ble = Bluetooth::Results(devices);
                }
                Err(error) => {
                    self.ble = Bluetooth::Idle;
                    self.status = error.to_string();
                }
            },
            Msg::Connect(index) => {
                if let Bluetooth::Results(devices) = &self.ble
                    && let Some(device) = devices.get(index)
                {
                    commands.ble_connect(device, |event| Radio(Msg::Event(event)));
                    self.ble = Bluetooth::Connecting;
                    self.status = "Connecting…".into();
                }
            }
            Msg::Event(Ok(BleEvent::Connected(services)))
                if matches!(self.ble, Bluetooth::Connecting) =>
            {
                let battery = services
                    .into_iter()
                    .filter(|s| Some(&s.uuid) == ble_uuid("180f").as_ref())
                    .flat_map(|s| s.characteristics)
                    .find(|c| {
                        Some(&c.uuid) == ble_uuid("2a19").as_ref() && (c.readable || c.notifiable)
                    });
                if let Some(level) = battery {
                    self.ble = Bluetooth::Battery(level, false);
                    self.status.clear();
                } else {
                    self.close(commands);
                    self.status = "Battery level unavailable".into();
                }
            }
            Msg::Event(Err(error))
                if matches!(self.ble, Bluetooth::Connecting | Bluetooth::Battery(..)) =>
            {
                self.ble = Bluetooth::Idle;
                self.busy = false;
                self.status = error.to_string();
            }
            Msg::Read(attribute) => {
                self.busy = true;
                commands.ble_read(attribute, |result| Radio(Msg::Level(result)));
            }
            Msg::Level(result) if self.busy => {
                self.busy = false;
                self.status = result.map_or_else(|e| e.to_string(), |bytes| level(&bytes));
            }
            Msg::Watch(attribute, enable) => {
                self.busy = true;
                let changed = move |result| Radio(Msg::Watching(enable, result));
                if enable {
                    commands.ble_subscribe(attribute, changed);
                } else {
                    commands.ble_unsubscribe(attribute, changed);
                }
            }
            Msg::Watching(enable, result) => {
                self.busy = false;
                if let Bluetooth::Battery(_, watching) = &mut self.ble {
                    match result {
                        Ok(()) => {
                            *watching = enable;
                            self.status = if enable {
                                "Waiting for a change".into()
                            } else {
                                "Updates stopped".into()
                            };
                        }
                        Err(error) => self.status = error.to_string(),
                    }
                }
            }
            Msg::Event(Ok(BleEvent::Notification(attribute, value))) => {
                if let Bluetooth::Battery(c, true) = &self.ble
                    && attribute == c.attribute
                {
                    self.status = level(&value.0);
                }
            }
            Msg::ReadTag => {
                self.busy = true;
                self.status.clear();
                commands.read_ndef(|result| Radio(Msg::Tag(result)));
            }
            Msg::Tag(result) if self.busy => {
                self.busy = false;
                self.status = match result {
                    Ok(records) => records.iter().find_map(NdefRecord::as_text).map_or_else(
                        || "No UTF-8 text on this tag".into(),
                        |text| format!("Tag text: {}", text.chars().take(160).collect::<String>()),
                    ),
                    Err(error) => error.to_string(),
                };
            }
            Msg::ConfirmWrite => commands.confirm(
                Confirm::new("Replace the tag’s contents?")
                    .message(
                        "This writes “Hello” over the entire message on the next writable tag.",
                    )
                    .choice("Replace", Role::Destructive, Radio(Msg::Write)),
            ),
            Msg::Write if page == Some(Page::Nfc) => {
                self.busy = true;
                self.status.clear();
                commands.write_ndef(vec![NdefRecord::text("Hello")], |result| {
                    Radio(Msg::Written(result))
                });
            }
            Msg::Written(result) if self.busy => {
                self.busy = false;
                self.status =
                    result.map_or_else(|error| error.to_string(), |()| "Message written".into());
            }
            Msg::Cancel => self.close(commands),
            _ => {}
        }
    }
}

fn level(bytes: &[u8]) -> String {
    match bytes {
        [percent @ 0..=100] => format!("{percent}%"),
        _ => "Unexpected battery value".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{
        App, BleService, BleValue, EffectKind, RadioReply, RadioRequest, Reply, Tester,
    };

    fn launch(page: Page) -> Tester<crate::state::State, AppMsg> {
        let mut app = Tester::new(App::new(
            crate::state::State::default(),
            crate::pages::app,
            crate::state::update,
        ));
        app.tap(page.title());
        assert!(app.take_radio_requests().is_empty());
        app
    }

    #[test]
    fn battery_updates_stay_on_the_selected_connection() {
        let mut app = launch(Page::Bluetooth);
        app.tap("Scan for 5 seconds");
        let scan = app.take_radio_requests().remove(0);
        assert_eq!(
            scan.kind,
            EffectKind::Radio(RadioRequest::Scan {
                service: "180f".into()
            })
        );
        app.answer(
            &scan,
            Reply::Radio(Ok(RadioReply::Devices(vec![BleDevice {
                scan: scan.token,
                index: 0,
                rssi: -47,
                name: Some("Sample".into()),
            }]))),
        );
        app.tap("Connect to Sample · 1");
        let connect = app.take_radio_requests().remove(0);
        let attribute = BleAttribute {
            connection: connect.token,
            index: 0,
        };
        let service = BleService {
            uuid: ble_uuid("180F").unwrap(),
            characteristics: vec![BleCharacteristic {
                attribute,
                uuid: ble_uuid("2A19").unwrap(),
                readable: true,
                writable: false,
                notifiable: true,
            }],
        };
        app.answer(
            &connect,
            Reply::Radio(Ok(RadioReply::Bluetooth(BleEvent::Connected(vec![
                service,
            ])))),
        );
        app.tap("Read battery");
        app.reply(Reply::Radio(Ok(RadioReply::Value(BleValue(vec![96])))));
        assert!(app.shows("96%"));
        app.tap("Watch battery");
        app.reply(Reply::Radio(Ok(RadioReply::Done)));
        app.answer(
            &connect,
            Reply::Radio(Ok(RadioReply::Bluetooth(BleEvent::Notification(
                attribute,
                BleValue(vec![95]),
            )))),
        );
        assert!(app.shows("95%"));
        app.go_back();
        assert_eq!(
            app.take_effects(),
            [EffectKind::Radio(RadioRequest::CloseBle)]
        );
        app.answer(&connect, Reply::Radio(Err(RadioError::Cancelled)));
        app.tap(Page::Bluetooth.title());
        assert!(!app.shows("95%"));
    }

    #[test]
    fn access_failure_does_not_start_a_connection() {
        let mut app = launch(Page::Bluetooth);
        app.tap("Scan for 5 seconds");
        app.reply(Reply::Radio(Err(RadioError::Denied)));
        assert!(app.shows("Access denied"));
        assert!(app.take_radio_requests().is_empty());
    }

    #[test]
    fn tag_writes_require_confirmation_and_a_native_acknowledgement() {
        let mut app = launch(Page::Nfc);
        app.tap("Read tag");
        app.reply(Reply::Radio(Ok(RadioReply::Ndef(vec![NdefRecord::text(
            "test",
        )]))));
        assert!(app.shows("Tag text: test"));
        app.tap("Write “Hello”");
        assert!(app.take_radio_requests().is_empty());
        app.reply(Reply::Cancelled);
        assert!(app.take_radio_requests().is_empty());
        app.tap("Write “Hello”");
        app.reply(Reply::Index(0));
        let write = app.take_radio_requests().remove(0);
        assert_eq!(
            write.kind,
            EffectKind::Radio(RadioRequest::WriteNdef {
                records: vec![NdefRecord::text("Hello")]
            })
        );
        assert!(!app.shows("Message written"));
        app.answer(&write, Reply::Radio(Err(RadioError::Unsupported)));
        assert!(!app.shows("Message written"));
        app.tap("Read tag");
        let read = app.take_radio_requests().remove(0);
        app.tap("Cancel");
        assert_eq!(
            app.take_effects(),
            [EffectKind::Radio(RadioRequest::CancelNdef)]
        );
        app.answer(&read, Reply::Radio(Err(RadioError::Cancelled)));
        assert!(!app.shows("Hold the phone near one NDEF tag."));
    }
}
