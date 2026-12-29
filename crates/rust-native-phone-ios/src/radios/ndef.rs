use std::cell::RefCell;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{
    AnyThread, ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_core_nfc::{
    NFCNDEFMessage, NFCNDEFPayload, NFCNDEFReaderSession, NFCNDEFReaderSessionDelegate,
    NFCNDEFStatus, NFCNDEFTag, NFCReaderError, NFCReaderSessionProtocol, NFCTypeNameFormat,
};
use objc2_foundation::{NSArray, NSData, NSError, NSObject, NSString, ns_string};
use rust_native_phone_core::{NdefRecord, RadioError, RadioReply, RadioRequest, Token};

use super::answer;

type Tag = ProtocolObject<dyn NFCNDEFTag>;

struct Session {
    token: Token,
    reader: Retained<NFCNDEFReaderSession>,
    _delegate: Retained<Delegate>,
    message: Option<Retained<NFCNDEFMessage>>,
    claimed: bool,
}

thread_local! {
    static ACTIVE: RefCell<Option<Session>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: A main-queue NSObject delegate with no extra ivars.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPNdefDelegate"]
    struct Delegate;

    // SAFETY: Inherited from NSObject.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: The reader's delegate queue and completion queue are both main.
    unsafe impl NFCNDEFReaderSessionDelegate for Delegate {
        #[unsafe(method(readerSession:didInvalidateWithError:))]
        fn invalidated(&self, reader: &NFCNDEFReaderSession, error: &NSError) {
            if let Some(token) = token_for(reader) {
                finish(token, Err(reason(error)), false);
            }
        }

        #[unsafe(method(readerSession:didDetectNDEFs:))]
        fn messages(&self, reader: &NFCNDEFReaderSession, _: &NSArray<NFCNDEFMessage>) {
            if let Some(token) = token_for(reader) {
                finish(token, Err(RadioError::Unsupported), true);
            }
        }

        #[unsafe(method(readerSession:didDetectTags:))]
        fn tags(&self, reader: &NFCNDEFReaderSession, tags: &NSArray<Tag>) {
            let Some(token) = token_for(reader) else {
                return;
            };
            let Some(tag) = tags.firstObject().filter(|_| tags.count() == 1) else {
                return finish(token, Err(RadioError::Invalid), true);
            };
            if !ACTIVE.with_borrow_mut(|state| {
                state
                    .as_mut()
                    .is_some_and(|s| !std::mem::replace(&mut s.claimed, true))
            }) {
                return;
            }
            let selected = tag.clone();
            let connected = RcBlock::new(move |error: *mut NSError| {
                if active(token, error) {
                    exchange(token, &selected);
                }
            });
            // SAFETY: This single tag came from this reader; the block retains it until completion.
            unsafe { reader.connectToTag_completionHandler(&tag, &connected) };
        }
    }
);

fn token_for(reader: &NFCNDEFReaderSession) -> Option<Token> {
    ACTIVE.with_borrow(|state| {
        state
            .as_ref()
            .filter(|s| std::ptr::eq(&*s.reader, reader))
            .map(|s| s.token)
    })
}

fn reason(error: &NSError) -> RadioError {
    match NFCReaderError(error.code()) {
        NFCReaderError::ReaderErrorUnsupportedFeature => RadioError::Unavailable,
        NFCReaderError::ReaderErrorSecurityViolation | NFCReaderError::ReaderErrorIneligible => {
            RadioError::Denied
        }
        NFCReaderError::ReaderErrorRadioDisabled => RadioError::Disabled,
        NFCReaderError::ReaderSessionInvalidationErrorUserCanceled => RadioError::Cancelled,
        NFCReaderError::ReaderSessionInvalidationErrorSessionTimeout => RadioError::Timeout,
        NFCReaderError::ReaderSessionInvalidationErrorSystemIsBusy => RadioError::Busy,
        NFCReaderError::NdefReaderSessionErrorTagNotWritable => RadioError::Unsupported,
        NFCReaderError::NdefReaderSessionErrorTagSizeTooSmall => RadioError::TooLarge,
        _ => RadioError::Failed,
    }
}

fn active(token: Token, error: *mut NSError) -> bool {
    // SAFETY: The reader supplies a nullable NSError valid for the callback.
    if let Some(error) = unsafe { error.as_ref() } {
        finish(token, Err(reason(error)), true);
        return false;
    }
    ACTIVE.with_borrow(|state| state.as_ref().is_some_and(|s| s.token == token))
}

fn exchange(token: Token, tag: &Retained<Tag>) {
    let message = ACTIVE.with_borrow(|state| state.as_ref().and_then(|s| s.message.clone()));
    if let Some(message) = message {
        let target = tag.clone();
        let checked = RcBlock::new(
            move |status: NFCNDEFStatus, capacity: usize, error: *mut NSError| {
                if !active(token, error) {
                    return;
                }
                if status != NFCNDEFStatus::ReadWrite {
                    return finish(token, Err(RadioError::Unsupported), true);
                }
                // SAFETY: The immutable message was created from validated records.
                if unsafe { message.length() } > capacity {
                    return finish(token, Err(RadioError::TooLarge), true);
                }
                let written = RcBlock::new(move |error: *mut NSError| {
                    if active(token, error) {
                        finish(token, Ok(RadioReply::Done), true);
                    }
                });
                // SAFETY: The selected tag is connected and writable, and the message fits.
                unsafe { target.writeNDEF_completionHandler(&message, &written) };
            },
        );
        // SAFETY: The session is active and connect succeeded on this tag.
        unsafe { tag.queryNDEFStatusWithCompletionHandler(&checked) };
    } else {
        let read = RcBlock::new(move |message: *mut NFCNDEFMessage, error: *mut NSError| {
            if !active(token, error) {
                return;
            }
            // SAFETY: The message and records are valid during this callback. Copy before returning.
            let records = unsafe {
                message
                    .as_ref()
                    .map(|m| {
                        m.records()
                            .iter()
                            .map(|r| NdefRecord {
                                tnf: r.typeNameFormat().0,
                                kind: r.r#type().to_vec(),
                                id: r.identifier().to_vec(),
                                payload: r.payload().to_vec(),
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            finish(token, Ok(RadioReply::Ndef(records)), true);
        });
        // SAFETY: The session is active and connect succeeded on this tag.
        unsafe { tag.readNDEFWithCompletionHandler(&read) };
    }
}

fn finish(token: Token, result: Result<RadioReply, RadioError>, invalidate: bool) {
    let Some(session) = ACTIVE.with_borrow_mut(|state| state.take_if(|s| s.token == token)) else {
        return;
    };
    if invalidate {
        // SAFETY: The main-queue session is removed before any invalidation callbacks.
        unsafe {
            if let Err(error) = &result {
                session
                    .reader
                    .invalidateSessionWithErrorMessage(&NSString::from_str(&error.to_string()));
            } else {
                session.reader.invalidateSession();
            }
        }
    }
    answer(token, result);
}

pub(super) fn cancel() {
    if let Some(token) = ACTIVE.with_borrow(|state| state.as_ref().map(|s| s.token)) {
        finish(token, Err(RadioError::Cancelled), true);
    }
}

pub(super) fn begin(
    token: Token,
    request: RadioRequest,
    mtm: MainThreadMarker,
) -> Result<(), RadioError> {
    if ACTIVE.with_borrow(Option::is_some) {
        return Err(RadioError::Busy);
    }
    // SAFETY: Invoke the inherited class property on the concrete reader class.
    let available: bool = unsafe { msg_send![NFCNDEFReaderSession::class(), readingAvailable] };
    if !available {
        return Err(RadioError::Unavailable);
    }
    let message = if let RadioRequest::WriteNdef { records } = request {
        // SAFETY: Non-empty message and record field bounds checked by RadioRequest::validate.
        unsafe {
            let payloads: Vec<_> = records
                .iter()
                .map(|record| {
                    NFCNDEFPayload::initWithFormat_type_identifier_payload(
                        NFCNDEFPayload::alloc(),
                        NFCTypeNameFormat(record.tnf),
                        &NSData::with_bytes(&record.kind),
                        &NSData::with_bytes(&record.id),
                        &NSData::with_bytes(&record.payload),
                    )
                })
                .collect();
            Some(NFCNDEFMessage::initWithNDEFRecords(
                NFCNDEFMessage::alloc(),
                &NSArray::from_retained_slice(&payloads),
            ))
        }
    } else {
        None
    };
    // SAFETY: NSObject initialization and main queue for both delegate and tag callbacks.
    unsafe {
        let delegate: Retained<Delegate> = msg_send![Delegate::alloc(mtm), init];
        let reader = NFCNDEFReaderSession::initWithDelegate_queue_invalidateAfterFirstRead(
            NFCNDEFReaderSession::alloc(),
            ProtocolObject::from_ref(&*delegate),
            Some(DispatchQueue::main()),
            false,
        );
        reader.setAlertMessage(if message.is_some() {
            ns_string!("Hold near one writable tag to replace its message.")
        } else {
            ns_string!("Hold near one NDEF tag to read it.")
        });
        ACTIVE.set(Some(Session {
            token,
            reader: reader.clone(),
            _delegate: delegate,
            message,
            claimed: false,
        }));
        reader.beginSession();
    }
    Ok(())
}
