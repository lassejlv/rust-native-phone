use objc2::MainThreadMarker;
use objc2_foundation::{NSBundle, NSString, ns_string};
use objc2_ui_kit::{UIApplication, UIApplicationState};
use rust_native_phone_core::{RadioError, RadioReply, RadioRequest, Reply, Token};

#[cfg(feature = "bluetooth")]
mod ble;
#[cfg(feature = "nfc")]
mod ndef;

fn answer(token: Token, result: Result<RadioReply, RadioError>) {
    crate::effects::reply_from_any_thread(token, Reply::Radio(result));
}

pub(super) fn background() {
    #[cfg(feature = "bluetooth")]
    ble::close();
    #[cfg(feature = "nfc")]
    ndef::cancel();
}

pub(super) fn perform(token: Token, request: RadioRequest, mtm: MainThreadMarker) {
    let key = match request {
        RadioRequest::CloseBle => {
            #[cfg(feature = "bluetooth")]
            ble::close();
            return;
        }
        RadioRequest::CancelNdef => {
            #[cfg(feature = "nfc")]
            ndef::cancel();
            return;
        }
        RadioRequest::ReadNdef | RadioRequest::WriteNdef { .. } => {
            ns_string!("NFCReaderUsageDescription")
        }
        _ => ns_string!("NSBluetoothAlwaysUsageDescription"),
    };
    if let Err(error) = request.validate() {
        return answer(token, Err(error));
    }
    if NSBundle::mainBundle()
        .objectForInfoDictionaryKey(key)
        .and_then(|v| v.downcast::<NSString>().ok())
        .is_none_or(|s| s.to_string().trim().is_empty())
    {
        return answer(token, Err(RadioError::Unavailable));
    }
    if UIApplication::sharedApplication(mtm).applicationState() != UIApplicationState::Active {
        return answer(token, Err(RadioError::Cancelled));
    }
    let result: Result<(), RadioError> = match request {
        RadioRequest::ReadNdef | RadioRequest::WriteNdef { .. } => {
            #[cfg(feature = "nfc")]
            {
                ndef::begin(token, request, mtm)
            }
            #[cfg(not(feature = "nfc"))]
            {
                Err(RadioError::Unavailable)
            }
        }
        _ => {
            #[cfg(feature = "bluetooth")]
            {
                ble::perform(token, request, mtm)
            }
            #[cfg(not(feature = "bluetooth"))]
            {
                Err(RadioError::Unavailable)
            }
        }
    };
    if let Err(error) = result {
        answer(token, Err(error));
    }
}
