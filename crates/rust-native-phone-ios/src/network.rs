use std::{cell::RefCell, collections::HashMap};

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSObject, NSString, NSURL,
    NSURLResponse, NSURLSession, NSURLSessionDataDelegate, NSURLSessionDataTask,
    NSURLSessionDelegate, NSURLSessionResponseDisposition, NSURLSessionTask,
    NSURLSessionTaskDelegate,
};
use rust_native_phone_core::{FetchError, Reply, Request, Response, Token};

use crate::effects::{reply, reply_from_any_thread, session};

thread_local! {
    static TASKS: RefCell<HashMap<Token, Retained<NSURLSessionDataTask>>> = RefCell::default();
}

pub(crate) fn fetch(token: Token, request: &Request, stream: bool) {
    let url = NSURL::URLWithString(&NSString::from_str(&request.url));
    let Some(url) = url.filter(|url| {
        url.scheme()
            .is_some_and(|scheme| scheme.to_string().eq_ignore_ascii_case("https"))
            && url.host().is_some()
    }) else {
        reply(
            token,
            Reply::Response(Err(FetchError::new("expected an HTTPS address"))),
        );
        return;
    };
    let native = NSMutableURLRequest::requestWithURL(&url);
    native.setHTTPMethod(&NSString::from_str(&request.method.to_string()));
    for (name, value) in &request.headers {
        native.setValue_forHTTPHeaderField(
            Some(&NSString::from_str(value)),
            &NSString::from_str(name),
        );
    }
    native.setTimeoutInterval(request.timeout.as_secs_f64());
    if !request.body.is_empty() {
        native.setHTTPBody(Some(&NSData::with_bytes(&request.body)));
    }
    let task = if stream {
        let task = session().dataTaskWithRequest(&native);
        let this = LineStream::alloc().set_ivars(token);
        // SAFETY: `init` is the designated initializer of `NSObject`.
        let delegate: Retained<LineStream> = unsafe { msg_send![super(this), init] };
        task.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        task
    } else {
        let finished = RcBlock::new(
            move |data: *mut NSData, response: *mut NSURLResponse, error: *mut NSError| {
                // SAFETY: Foundation passes valid or null pointers for the duration of the call.
                let (data, response, error) =
                    unsafe { (data.as_ref(), response.as_ref(), error.as_ref()) };
                let answer = match (error, response) {
                    (Some(error), _) => Err(failure(error)),
                    (_, Some(response)) => headers(response).map(|mut answer| {
                        answer.body = data.map(NSData::to_vec).unwrap_or_default();
                        answer
                    }),
                    _ => Err(FetchError::new("the server didn't answer")),
                };
                finish(token, Reply::Response(answer));
            },
        );
        // SAFETY: Only the token crosses threads, and finish delivers on the main queue.
        unsafe { session().dataTaskWithRequest_completionHandler(&native, &finished) }
    };
    TASKS.with_borrow_mut(|tasks| tasks.insert(token, task.clone()));
    task.resume();
}

pub(crate) fn cancel(token: Token) {
    if let Some(task) = TASKS.with_borrow_mut(|tasks| tasks.remove(&token)) {
        task.cancel();
    }
}

fn finish(token: Token, result: Reply) {
    DispatchQueue::main().exec_async(move || {
        if TASKS
            .with_borrow_mut(|tasks| tasks.remove(&token))
            .is_some()
        {
            reply(token, result);
        }
    });
}

fn failure(error: &NSError) -> FetchError {
    FetchError::new(error.localizedDescription().to_string())
}

fn headers(response: &NSURLResponse) -> Result<Response, FetchError> {
    let http = response
        .downcast_ref::<NSHTTPURLResponse>()
        .ok_or_else(|| FetchError::new("expected an HTTP response"))?;
    let (names, values) = http.allHeaderFields().to_vecs();
    let headers = names
        .into_iter()
        .zip(values)
        .filter_map(|(name, value)| {
            let name = name.downcast::<NSString>().ok()?;
            let value = value.downcast::<NSString>().ok()?;
            Some((name.to_string(), value.to_string()))
        })
        .collect();
    Ok(Response {
        status: u16::try_from(http.statusCode()).unwrap_or(0),
        headers,
        body: Vec::new(),
    })
}

define_class!(
    // SAFETY: NSObject may be subclassed. Its only extra state is an immutable token.
    #[unsafe(super(NSObject))]
    #[name = "RNPLineStream"]
    #[ivars = Token]
    struct LineStream;

    // SAFETY: NSObjectProtocol has no additional safety requirements.
    unsafe impl NSObjectProtocol for LineStream {}
    // SAFETY: NSURLSession may call the delegate from any thread.
    unsafe impl NSURLSessionDelegate for LineStream {}
    // SAFETY: The selector and signature match Foundation's task delegate.
    unsafe impl NSURLSessionTaskDelegate for LineStream {
        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn completed(&self, _: &NSURLSession, _: &NSURLSessionTask, error: Option<&NSError>) {
            finish(
                *self.ivars(),
                error.map_or(Reply::Done, |error| Reply::Response(Err(failure(error)))),
            );
        }
    }
    // SAFETY: The signatures match Foundation's and the completion block is called once.
    unsafe impl NSURLSessionDataDelegate for LineStream {
        #[unsafe(method(URLSession:dataTask:didReceiveResponse:completionHandler:))]
        fn opened(
            &self,
            _: &NSURLSession,
            _: &NSURLSessionDataTask,
            response: &NSURLResponse,
            done: &DynBlock<dyn Fn(NSURLSessionResponseDisposition)>,
        ) {
            let answer = headers(response);
            let disposition = if answer.is_ok() {
                NSURLSessionResponseDisposition::Allow
            } else {
                NSURLSessionResponseDisposition::Cancel
            };
            reply_from_any_thread(*self.ivars(), Reply::Response(answer));
            done.call((disposition,));
        }

        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn data(&self, _: &NSURLSession, task: &NSURLSessionDataTask, data: &NSData) {
            let token = *self.ivars();
            let bytes = data.to_vec();
            task.suspend();
            DispatchQueue::main().exec_async(move || {
                reply(token, Reply::Chunk(bytes));
                if let Some(task) = TASKS.with_borrow(|tasks| tasks.get(&token).cloned()) {
                    task.resume();
                }
            });
        }
    }
);
