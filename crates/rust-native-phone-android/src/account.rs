use base64::{Engine, engine::general_purpose::STANDARD};
use rust_native_phone_core::{BrowserLink, GoogleCredential, Preference, Reply, SignInError};
use serde_json::Value;

pub(crate) fn sign_in_reply(kind: i32, status: i32, text: Option<String>) -> Reply {
    let result = match status {
        0 => text
            .filter(|s| !s.is_empty())
            .ok_or(SignInError::Unavailable),
        1 => Err(SignInError::Cancelled),
        2 => Err(SignInError::Busy),
        3 => Err(SignInError::InvalidRequest),
        _ => Err(SignInError::Unavailable),
    };
    if kind == 64 {
        Reply::BrowserSignIn(result.map(BrowserLink))
    } else {
        Reply::GoogleSignIn(result.map(|id_token| GoogleCredential { id_token }))
    }
}

pub(crate) fn preference(encoded: &str) -> Option<Preference> {
    let mut wrapper: Value = serde_json::from_str(encoded).ok()?;
    let value = wrapper.get_mut("value")?.take();
    if let Value::String(text) = &value {
        if let Some(bytes) = text.strip_prefix("base64:") {
            return STANDARD.decode(bytes).ok().map(Preference::Data);
        }
        if let Some(json) = text.strip_prefix("json:") {
            return decode(serde_json::from_str(json).ok()?);
        }
    }
    decode(value)
}

fn decode(value: Value) -> Option<Preference> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(value) => Preference::Bool(value),
        Value::String(value) => Preference::Text(value),
        Value::Number(number) if number.is_f64() => Preference::Real(number.as_f64()?),
        Value::Number(number) => Preference::Integer(number.as_i64()?),
        Value::Array(list) => {
            Preference::List(list.into_iter().map(decode).collect::<Option<_>>()?)
        }
        Value::Object(map) => Preference::Dictionary(
            map.into_iter()
                .map(|(key, value)| Some((key, decode(value)?)))
                .collect::<Option<_>>()?,
        ),
    })
}
