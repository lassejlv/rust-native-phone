use std::{cell::RefCell, collections::HashMap, ptr};

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSObject, NSString, NSURL, NSURLRequest, NSURLSession,
    NSURLSessionDelegate, NSURLSessionTask, NSURLSessionTaskDelegate,
    NSURLSessionWebSocketCloseCode as Code, NSURLSessionWebSocketDelegate,
    NSURLSessionWebSocketMessage as Message, NSURLSessionWebSocketTask as Socket,
};
use rust_native_phone_core::{
    Reply, SocketError, SocketEvent, SocketMessage, SocketOperation, Token,
};

use crate::effects::{reply, session};

thread_local! {
    static SOCKETS: RefCell<HashMap<Token, Retained<Socket>>> = RefCell::default();
}

fn get(token: Token) -> Option<Retained<Socket>> {
    SOCKETS.with_borrow(|sockets| sockets.get(&token).cloned())
}

pub(crate) fn perform(token: Token, operation: SocketOperation) {
    match operation {
        SocketOperation::Open(address) => {
            let Some(url) = SocketOperation::secure_url(&address)
                .ok()
                .and_then(|url| NSURL::URLWithString(&NSString::from_str(&url)))
            else {
                reply(
                    token,
                    Reply::WebSocket(SocketEvent::Failed(SocketError::InvalidUrl)),
                );
                return;
            };
            let task = session().webSocketTaskWithURL(&url);
            task.setMaximumMessageSize(SocketMessage::LIMIT as isize);
            let this = Listener::alloc().set_ivars(token);
            // SAFETY: NSObject's designated initializer; the token is immutable.
            let listener: Retained<Listener> = unsafe { msg_send![super(this), init] };
            task.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
            SOCKETS.with_borrow_mut(|sockets| sockets.insert(token, task.clone()));
            task.resume();
        }
        SocketOperation::Send(id, message) => {
            let token = id.token();
            let Some(task) = get(token) else { return };
            if message.size() > SocketMessage::LIMIT {
                finish(token, SocketEvent::Failed(SocketError::TooLarge));
                return;
            }
            let value = match message {
                SocketMessage::Text(text) => {
                    Message::initWithString(Message::alloc(), &NSString::from_str(&text))
                }
                SocketMessage::Binary(bytes) => {
                    Message::initWithData(Message::alloc(), &NSData::with_bytes(&bytes))
                }
            };
            let done = RcBlock::new(move |error: *mut NSError| {
                if !error.is_null() {
                    DispatchQueue::main()
                        .exec_async(move || finish(token, SocketEvent::Failed(SocketError::Send)));
                }
            });
            // SAFETY: Foundation retains the message and block, which captures only the token.
            unsafe { task.sendMessage_completionHandler(&value, &done) };
        }
        SocketOperation::Close(id) => {
            if let Some(task) = get(id.token()) {
                task.cancelWithCloseCode_reason(Code::NormalClosure, None);
            }
        }
        SocketOperation::Cancel(id) => {
            if let Some(task) = SOCKETS.with_borrow_mut(|sockets| sockets.remove(&id.token())) {
                task.cancel();
            }
        }
    }
}

fn finish(token: Token, event: SocketEvent) {
    if let Some(task) = SOCKETS.with_borrow_mut(|sockets| sockets.remove(&token)) {
        if matches!(event, SocketEvent::Failed(_)) {
            task.cancel();
        }
        reply(token, Reply::WebSocket(event));
    }
}

fn closed(code: Code, reason: Option<&NSData>) -> SocketEvent {
    match u16::try_from(code.0) {
        Ok(code @ 1000..=4999) => SocketEvent::Closed {
            code,
            reason: reason
                .and_then(|data| String::from_utf8(data.to_vec()).ok())
                .unwrap_or_default(),
        },
        _ => SocketEvent::Failed(SocketError::Connection),
    }
}

fn completed(token: Token) {
    if let Some(task) = get(token) {
        finish(
            token,
            closed(task.closeCode(), task.closeReason().as_deref()),
        );
    }
}

fn receive(token: Token) {
    let Some(task) = get(token) else { return };
    let done = RcBlock::new(move |value: *mut Message, _: *mut NSError| {
        // SAFETY: Foundation provides a valid message for this call or null on error.
        let message = unsafe { value.as_ref() }.and_then(|value| {
            value
                .string()
                .map(|text| SocketMessage::Text(text.to_string()))
                .or_else(|| {
                    value
                        .data()
                        .map(|data| SocketMessage::Binary(data.to_vec()))
                })
        });
        DispatchQueue::main().exec_async(move || {
            if let Some(message) = message {
                if get(token).is_some() {
                    reply(token, Reply::WebSocket(SocketEvent::Message(message)));
                    receive(token);
                }
            } else {
                completed(token);
            }
        });
    });
    // SAFETY: Only the token crosses queues; the next read starts after main-thread delivery.
    unsafe { task.receiveMessageWithCompletionHandler(&done) };
}

define_class!(
    // SAFETY: NSObject supports subclassing and the listener holds only a token.
    #[unsafe(super(NSObject))]
    #[name = "RNPSocketListener"]
    #[ivars = Token]
    struct Listener;

    // SAFETY: NSObjectProtocol has no extra requirements.
    unsafe impl NSObjectProtocol for Listener {}
    // SAFETY: All callbacks may run on a session queue.
    unsafe impl NSURLSessionDelegate for Listener {}
    // SAFETY: Signatures match the task delegate and each redirect is declined once.
    unsafe impl NSURLSessionTaskDelegate for Listener {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirect(
            &self,
            _: &NSURLSession,
            _: &NSURLSessionTask,
            _: &NSHTTPURLResponse,
            _: &NSURLRequest,
            done: &DynBlock<dyn Fn(*mut NSURLRequest)>,
        ) {
            done.call((ptr::null_mut(),));
        }

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn complete(&self, _: &NSURLSession, _: &NSURLSessionTask, _: Option<&NSError>) {
            let token = *self.ivars();
            DispatchQueue::main().exec_async(move || completed(token));
        }
    }
    // SAFETY: Selectors and signatures match Foundation's WebSocket delegate.
    unsafe impl NSURLSessionWebSocketDelegate for Listener {
        #[unsafe(method(URLSession:webSocketTask:didOpenWithProtocol:))]
        fn opened(&self, _: &NSURLSession, _: &Socket, _: Option<&NSString>) {
            let token = *self.ivars();
            DispatchQueue::main().exec_async(move || {
                if get(token).is_some() {
                    reply(token, Reply::WebSocket(SocketEvent::Opened));
                    receive(token);
                }
            });
        }

        #[unsafe(method(URLSession:webSocketTask:didCloseWithCode:reason:))]
        fn ended(&self, _: &NSURLSession, _: &Socket, code: Code, reason: Option<&NSData>) {
            let token = *self.ivars();
            let event = closed(code, reason);
            DispatchQueue::main().exec_async(move || finish(token, event));
        }
    }
);
