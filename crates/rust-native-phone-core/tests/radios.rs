//! Foreground radio contracts with synthetic data.
use rust_native_phone_core::{
    App, BleAttribute, BleDevice, BleEvent, BleValue, EffectKind, NdefRecord, RadioError,
    RadioReply, RadioRequest, Reply, Tester, ble_uuid,
};

#[test]
fn service_filter_rejects_malformed_and_unfiltered_scans() {
    assert_eq!(
        ble_uuid("180F").as_deref(),
        Some("0000180f-0000-1000-8000-00805f9b34fb")
    );
    for service in ["", "xxxx", "0000180F-0000-1000-8000-00805f9b34xB"] {
        assert_eq!(
            RadioRequest::Scan {
                service: service.into()
            }
            .validate(),
            Err(RadioError::Invalid)
        );
    }
}

#[test]
fn radio_write_limits_are_checked_before_native_dispatch() {
    let write = |length| RadioRequest::Write {
        attribute: BleAttribute {
            connection: 1,
            index: 2,
        },
        value: BleValue(vec![42; length]),
    };
    assert!(write(512).validate().is_ok());
    assert_eq!(write(513).validate(), Err(RadioError::TooLarge));
    assert_eq!(
        RadioRequest::WriteNdef { records: vec![] }.validate(),
        Err(RadioError::Invalid)
    );
    let mut record = NdefRecord::text("Hello");
    record.id = vec![1; 256];
    assert_eq!(
        RadioRequest::WriteNdef {
            records: vec![record]
        }
        .validate(),
        Err(RadioError::Invalid)
    );
}

#[test]
fn tester_routes_overlapping_radio_answers_by_operation() {
    enum Msg {
        Start,
        Tag,
        Found,
    }
    let mut app = Tester::new(App::new(
        String::new(),
        |_, v| {
            v.button("Start", Msg::Start);
        },
        |status, msg, commands| match msg {
            Msg::Start => {
                commands.read_ndef(|_| Msg::Tag);
                commands.ble_scan("180f", |_| Msg::Found);
            }
            Msg::Tag => status.push_str("tag"),
            Msg::Found => status.push_str("devices"),
        },
    ));
    app.tap("Start");
    app.reply(Reply::Radio(Ok(RadioReply::Devices(Vec::new()))));
    app.reply(Reply::Radio(Ok(RadioReply::Ndef(vec![NdefRecord::text(
        "hi",
    )]))));
    assert_eq!(*app.state(), "devicestag");
}

#[test]
fn notifications_survive_parallel_reads_but_not_connection_teardown() {
    enum Msg {
        Open,
        Event(Result<BleEvent, RadioError>),
        Read(Result<Vec<u8>, RadioError>),
    }
    let attribute = BleAttribute {
        connection: 2,
        index: 0,
    };
    let mut app = Tester::new(App::new(
        Vec::new(),
        |_, v| {
            v.button("Open", Msg::Open);
        },
        move |values, msg, commands| match msg {
            Msg::Open => commands.ble_connect(
                &BleDevice {
                    scan: 1,
                    index: 0,
                    name: None,
                    rssi: -42,
                },
                Msg::Event,
            ),
            Msg::Event(Ok(BleEvent::Connected(_))) => commands.ble_read(attribute, Msg::Read),
            Msg::Event(Ok(BleEvent::Notification(_, value))) => values.extend(value.0),
            Msg::Event(Err(RadioError::Disconnected)) => values.push(0),
            Msg::Read(Ok(value)) => values.extend(value),
            _ => panic!("unexpected reply"),
        },
    ));
    app.tap("Open");
    let request = app.take_radio_requests().remove(0);
    assert!(matches!(
        request.kind,
        EffectKind::Radio(RadioRequest::Connect { scan: 1, index: 0 })
    ));
    app.answer(
        &request,
        Reply::Radio(Ok(RadioReply::Bluetooth(BleEvent::Connected(vec![])))),
    );
    let change = Reply::Radio(Ok(RadioReply::Bluetooth(BleEvent::Notification(
        attribute,
        BleValue(vec![42]),
    ))));
    app.answer(&request, change.clone());
    app.reply(Reply::Radio(Ok(RadioReply::Value(BleValue(vec![43])))));
    app.answer(&request, Reply::Radio(Err(RadioError::Disconnected)));
    app.answer(&request, change);
    assert_eq!(*app.state(), [42, 43, 0]);
}

#[test]
fn ndef_text_is_a_well_known_record_and_malformed_input_is_not_text() {
    let mut record = NdefRecord::text("café");
    assert_eq!(record.tnf, 1);
    assert_eq!(record.kind, b"T");
    assert_eq!(record.payload, b"\x02encaf\xc3\xa9");
    assert_eq!(record.as_text(), Some("café"));
    assert!(!format!("{record:?}").contains("99, 97, 102"));
    for status in [63, 0x82, 0x42] {
        record.payload[0] = status;
        assert_eq!(record.as_text(), None);
    }
    record.tnf = 6;
    assert_eq!(
        RadioRequest::WriteNdef {
            records: vec![record]
        }
        .validate(),
        Err(RadioError::Invalid)
    );
}
