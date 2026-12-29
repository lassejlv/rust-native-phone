use objc2::MainThreadMarker;
use rust_native_phone_core::{RadioError, RadioRequest, Reply, Token};

pub(super) fn background() {}

pub(super) fn perform(token: Token, request: RadioRequest, _: MainThreadMarker) {
    if !matches!(request, RadioRequest::CloseBle | RadioRequest::CancelNdef) {
        crate::effects::reply(token, Reply::Radio(Err(RadioError::Unavailable)));
    }
}
