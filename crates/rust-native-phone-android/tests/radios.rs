//! Kotlin JSON contracts, with no Android runtime or devices.
use rust_native_phone_core::{
    BleAttribute, BleEvent, BleValue, NdefRecord, RadioError, RadioReply, RadioRequest,
};
use serde_json::json;

#[test]
fn gatt_bytes_are_unsigned_and_connection_scoped() {
    let attribute = BleAttribute {
        connection: 42,
        index: 3,
    };
    let write = RadioRequest::Write {
        attribute,
        value: BleValue(vec![0, 128, 255]),
    };
    assert_eq!(
        serde_json::to_value(&write).unwrap(),
        json!({"op":"Write", "attribute":{"connection":42,"index":3}, "value":[0,128,255]})
    );
    let answer: Result<RadioReply, RadioError> = serde_json::from_value(
        json!({"Ok":{"Bluetooth":{"Notification":[{"connection":42,"index":3},[128,255]]}}}),
    )
    .unwrap();
    assert_eq!(
        answer,
        Ok(RadioReply::Bluetooth(BleEvent::Notification(
            attribute,
            BleValue(vec![128, 255])
        )))
    );
    assert!(!format!("{write:?}").contains("128"));
}

#[test]
fn ndef_records_have_binary_fields_and_failures_are_not_acknowledgements() {
    let reply: Result<RadioReply, RadioError> = serde_json::from_value(
        json!({"Ok":{"Ndef":[{"tnf":1,"kind":[84],"id":[],"payload":[2,101,110,65]}]}}),
    )
    .unwrap();
    assert_eq!(reply, Ok(RadioReply::Ndef(vec![NdefRecord::text("A")])));
    let denied: Result<RadioReply, RadioError> =
        serde_json::from_value(json!({"Err":"Denied"})).unwrap();
    assert_eq!(denied, Err(RadioError::Denied));
    assert!(
        serde_json::from_value::<Result<RadioReply, RadioError>>(json!({"Ok":{"Value":[-1]}}))
            .is_err()
    );
}
