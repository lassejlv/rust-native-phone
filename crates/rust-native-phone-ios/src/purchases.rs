use std::ptr::NonNull;

use block2::RcBlock;
use objc2::{msg_send, runtime::AnyClass};
use objc2_foundation::NSString;
use rust_native_phone_core::{Event, Reply, StoreError, StoreReply, StoreRequest, Token};

use crate::{application::runtime, effects::reply};

pub(crate) fn perform(token: Token, request: &StoreRequest) {
    let observe = matches!(request, StoreRequest::Observe);
    let deliver = move |answer: StoreReply| {
        if observe {
            runtime().send(Event::PurchaseUpdate(answer.into_purchases()));
        } else {
            reply(token, Reply::Store(answer));
        }
    };
    let Some(bridge) = AnyClass::get(c"RNPPurchases") else {
        return deliver(StoreReply::Error(StoreError::Unsupported));
    };
    let json = NSString::from_str(&serde_json::to_string(request).expect("serializable request"));
    let completion = RcBlock::new(move |value: NonNull<NSString>| {
        // SAFETY: RNPPurchases borrows the string for this callback on the main actor.
        let response = unsafe { value.as_ref() }.to_string();
        deliver(serde_json::from_str(&response).unwrap_or(StoreReply::Error(StoreError::Failed)));
    });
    // SAFETY: The optional bridge takes an NSString and copies the escaping block.
    let () = unsafe { msg_send![bridge, perform: &*json, completion: &*completion] };
}
