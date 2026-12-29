//! Native reply decoding without an Android runtime.
#![cfg(not(target_os = "ios"))]

#[path = "../src/account.rs"]
mod account;

use account::{preference, sign_in_reply};
use rust_native_phone_core::{BrowserLink, Preference, Reply, SignInError};

#[test]
fn native_preferences_preserve_types_and_integer_precision() {
    assert_eq!(preference(r#"{"value":1.0}"#), Some(Preference::Real(1.0)));
    assert_eq!(
        preference(r#"{"value":false}"#),
        Some(Preference::Bool(false))
    );
    assert_eq!(
        preference(r#"{"value":9223372036854775807}"#),
        Some(Preference::Integer(i64::MAX))
    );
    assert_eq!(
        preference(r#"{"value":"42"}"#),
        Some(Preference::Text("42".into()))
    );
    assert_eq!(
        preference(r#"{"value":["blue","green"]}"#),
        Some(Preference::List(vec![
            Preference::Text("blue".into()),
            Preference::Text("green".into()),
        ])),
    );
    assert_eq!(
        preference(r#"{"value":"json:{\"items\":[1,true,2.5]}"}"#),
        Some(Preference::Dictionary(
            [(
                "items".into(),
                Preference::List(vec![
                    Preference::Integer(1),
                    Preference::Bool(true),
                    Preference::Real(2.5),
                ])
            )]
            .into()
        )),
    );
    assert_eq!(
        preference(r#"{"value":"base64:AP8="}"#),
        Some(Preference::Data(vec![0, 255]))
    );
    assert_eq!(preference(r#"{"value":"base64:!"}"#), None);
    assert_eq!(preference(r#"{"value":"json:["}"#), None);
}

#[test]
fn native_results_distinguish_cancellation_and_missing_credentials() {
    assert_eq!(
        sign_in_reply(65, 1, None),
        Reply::GoogleSignIn(Err(SignInError::Cancelled))
    );
    assert_eq!(
        sign_in_reply(65, 0, None),
        Reply::GoogleSignIn(Err(SignInError::Unavailable))
    );
    assert_eq!(
        sign_in_reply(64, 0, Some("demo://login".into())),
        Reply::BrowserSignIn(Ok(BrowserLink("demo://login".into())))
    );
}
