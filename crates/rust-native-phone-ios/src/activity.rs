use std::ptr::NonNull;

use block2::RcBlock;
use objc2::{msg_send, runtime::AnyClass};
use objc2_foundation::NSString;
use rust_native_phone_core::{ActivityOperation, ActivityToken, Event, Reply, Token};

use crate::{application::runtime, effects::reply};

pub(crate) fn observe() {
    let Some(bridge) = AnyClass::get(c"RNPActivities") else {
        return;
    };
    let receive = RcBlock::new(|id: NonNull<NSString>, token: NonNull<NSString>| {
        // SAFETY: The Swift callback borrows both strings for this call on the main actor.
        let (id, token) = unsafe { (id.as_ref().to_string(), token.as_ref().to_string()) };
        runtime().send(Event::ActivityToken(ActivityToken { id, token }));
    });
    // SAFETY: The optional bridge exports this class method and copies the escaping block.
    let () = unsafe { msg_send![bridge, observe: &*receive] };
}

pub(crate) fn perform(token: Token, operation: &ActivityOperation) {
    let list = matches!(operation, ActivityOperation::List);
    let finish = move |result: Result<String, String>| {
        let answer =
            if list {
                Reply::Activities(result.and_then(|json| {
                    serde_json::from_str(&json).map_err(|error| error.to_string())
                }))
            } else {
                Reply::Activity(result)
            };
        reply(token, answer);
    };
    let Some(bridge) = AnyClass::get(c"RNPActivities") else {
        return finish(Err(
            "Set [package.metadata.phone.ios.live-activity] and rebuild with cargo phone".into(),
        ));
    };
    let request =
        NSString::from_str(&serde_json::to_string(operation).expect("serializable activity"));
    let completion = RcBlock::new(move |value: NonNull<NSString>, error: *mut NSString| {
        // SAFETY: The bridge supplies a result and an optional error for the duration of the call.
        let (value, error) = unsafe { (value.as_ref(), error.as_ref()) };
        finish(match error {
            Some(error) => Err(error.to_string()),
            None => Ok(value.to_string()),
        });
    });
    // SAFETY: The bridge accepts an NSString and copies this block, called on the main actor.
    let () = unsafe { msg_send![bridge, perform: &*request, completion: &*completion] };
}
