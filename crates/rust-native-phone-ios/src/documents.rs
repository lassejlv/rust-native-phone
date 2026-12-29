use std::{
    cell::{Cell, OnceCell, RefCell},
    path::PathBuf,
    ptr::NonNull,
};

use block2::StackBlock;
use dispatch2::{DispatchQueue, DispatchQueueGlobalPriority, GlobalQueueIdentifier};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    NSArray, NSFileCoordinator, NSFileCoordinatorReadingOptions, NSObject, NSString,
    NSTemporaryDirectory, NSURL,
};
use objc2_ui_kit::{
    UIAdaptivePresentationControllerDelegate, UIDocumentPickerDelegate,
    UIDocumentPickerViewController as Picker, UIPresentationController,
};
use objc2_uniform_type_identifiers::UTType;
use rust_native_phone_core::{
    Document, DocumentError, DocumentExport, DocumentPicker, Reply, Token,
};
use tempfile::TempDir;

use crate::{application::runtime, effects::reply};

mod files;

thread_local! {
    static ACTIVE: RefCell<Option<Retained<Listener>>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
enum Operation {
    Open { multiple: bool },
    Save,
}

impl Operation {
    fn failure(self, error: DocumentError) -> Reply {
        match self {
            Self::Open { .. } => Reply::Documents(Err(error)),
            Self::Save => Reply::DocumentExported(Err(error)),
        }
    }
}

struct Context {
    token: Token,
    operation: Operation,
    answered: Cell<bool>,
    staging: OnceCell<TempDir>,
}

define_class!(
    // SAFETY: NSObject allows subclassing and all delegate state stays on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPDocumentPickerListener"]
    #[ivars = Context]
    struct Listener;

    // SAFETY: NSObject implements the protocol.
    unsafe impl NSObjectProtocol for Listener {}

    // SAFETY: Both selectors match UIKit's document picker delegate signatures.
    unsafe impl UIDocumentPickerDelegate for Listener {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _: &Picker, urls: &NSArray<NSURL>) {
            let context = self.ivars();
            if context.answered.replace(true) {
                return;
            }
            let token = context.token;
            if urls.is_empty() {
                finish(token, context.operation.failure(DocumentError::Failed));
                return;
            }
            match context.operation {
                Operation::Save => finish(token, Reply::DocumentExported(Ok(()))),
                Operation::Open { multiple } => {
                    if urls.len() > 32 || (!multiple && urls.len() > 1) {
                        finish(token, Reply::Documents(Err(DocumentError::TooLarge)));
                        return;
                    }
                    let urls = urls.to_vec();
                    worker(move || {
                        let mut remaining = 64 * 1024 * 1024;
                        let documents = urls
                            .iter()
                            .map(|url| {
                                let (document, size) = read_scoped(url, remaining)?;
                                remaining -= size;
                                Ok(document)
                            })
                            .collect();
                        finish(token, Reply::Documents(documents));
                    });
                }
            }
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _: &Picker) {
            self.cancel();
        }
    }

    // SAFETY: The selector matches the presentation controller delegate signature.
    unsafe impl UIAdaptivePresentationControllerDelegate for Listener {
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn dismissed(&self, _: &UIPresentationController) {
            self.cancel();
        }
    }
);

impl Listener {
    fn begin(token: Token, operation: Operation, mtm: MainThreadMarker) -> Option<Retained<Self>> {
        if ACTIVE.with_borrow(Option::is_some) {
            reply(token, operation.failure(DocumentError::Busy));
            return None;
        }
        let this = Self::alloc(mtm).set_ivars(Context {
            token,
            operation,
            answered: Cell::new(false),
            staging: OnceCell::new(),
        });
        // SAFETY: init is NSObject's designated initializer.
        let listener: Retained<Self> = unsafe { msg_send![super(this), init] };
        ACTIVE.replace(Some(listener.clone()));
        Some(listener)
    }

    fn cancel(&self) {
        let context = self.ivars();
        if !context.answered.replace(true) {
            finish(
                context.token,
                context.operation.failure(DocumentError::Cancelled),
            );
        }
    }

    fn present(&self, picker: &Picker) {
        let front = runtime().backend().front();
        if front.view().and_then(|v| v.window()).is_none()
            || front.isBeingPresented()
            || front.isBeingDismissed()
            || front.presentedViewController().is_some()
        {
            let context = self.ivars();
            finish(
                context.token,
                context.operation.failure(DocumentError::Unavailable),
            );
            return;
        }
        picker.setDelegate(Some(ProtocolObject::from_ref(self)));
        if let Some(presentation) = picker.presentationController() {
            // SAFETY: ACTIVE retains the delegate through dismissal.
            unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(self))) };
        }
        front.presentViewController_animated_completion(picker, true, None);
    }
}

fn worker(work: impl FnOnce() + Send + 'static) {
    let queue = GlobalQueueIdentifier::Priority(DispatchQueueGlobalPriority::Default);
    DispatchQueue::global_queue(queue).exec_async(work);
}

fn finish(token: Token, result: Reply) {
    DispatchQueue::main().exec_async(move || {
        if ACTIVE.with_borrow(|active| active.as_ref().is_some_and(|a| a.ivars().token == token)) {
            ACTIVE.take();
            reply(token, result);
        }
    });
}

pub(crate) fn pick(token: Token, request: &DocumentPicker, mtm: MainThreadMarker) {
    let multiple = request.allows_multiple();
    let Some(listener) = Listener::begin(token, Operation::Open { multiple }, mtm) else {
        return;
    };
    let types: Option<Vec<_>> = if request.types().is_empty() {
        UTType::typeWithIdentifier(&NSString::from_str("public.data")).map(|data| vec![data])
    } else {
        request
            .types()
            .iter()
            .map(|mime| {
                UTType::typeWithMIMEType(&NSString::from_str(mime)).filter(|t| !t.isDynamic())
            })
            .collect()
    };
    let Some(types) = types else {
        finish(token, Reply::Documents(Err(DocumentError::Unavailable)));
        return;
    };
    let picker = Picker::initForOpeningContentTypes(
        Picker::alloc(mtm),
        &NSArray::from_retained_slice(&types),
    );
    picker.setAllowsMultipleSelection(multiple);
    listener.present(&picker);
}

pub(crate) fn export(token: Token, export: DocumentExport, mtm: MainThreadMarker) {
    if Listener::begin(token, Operation::Save, mtm).is_none() {
        return;
    }
    worker(move || {
        let Ok((directory, path)) = files::stage(&cache(), &export) else {
            finish(token, Reply::DocumentExported(Err(DocumentError::Failed)));
            return;
        };
        let Some(url) = NSURL::from_file_path(path) else {
            finish(token, Reply::DocumentExported(Err(DocumentError::Failed)));
            return;
        };
        DispatchQueue::main().exec_async(move || {
            let Some(listener) = ACTIVE.with_borrow(Clone::clone) else {
                return;
            };
            if listener.ivars().token != token {
                return;
            }
            let _ = listener.ivars().staging.set(directory);
            let picker = Picker::initForExportingURLs_asCopy(
                Picker::alloc(listener.mtm()),
                &NSArray::from_retained_slice(&[url]),
                true,
            );
            listener.present(&picker);
        });
    });
}

fn cache() -> PathBuf {
    PathBuf::from(NSTemporaryDirectory().to_string())
}

fn read_scoped(url: &NSURL, limit: u64) -> Result<(Document, u64), DocumentError> {
    // SAFETY: This is the security-scoped URL retained from the open picker.
    if !unsafe { url.startAccessingSecurityScopedResource() } {
        return Err(DocumentError::AccessDenied);
    }
    let result = RefCell::new(Err(DocumentError::Failed));
    let reader = StackBlock::new(|coordinated: NonNull<NSURL>| {
        // SAFETY: The coordinator supplies a valid URL for the synchronous accessor.
        let source = unsafe { coordinated.as_ref() };
        *result.borrow_mut() = source
            .to_file_path()
            .ok_or(DocumentError::Failed)
            .and_then(|path| files::import(&cache(), &path, limit));
    });
    let mut error = None;
    NSFileCoordinator::new().coordinateReadingItemAtURL_options_error_byAccessor(
        url,
        NSFileCoordinatorReadingOptions::WithoutChanges,
        Some(&mut error),
        &reader,
    );
    // SAFETY: Balance the successful start after all coordinated I/O, including failures.
    unsafe { url.stopAccessingSecurityScopedResource() };
    if error.is_some() {
        return Err(DocumentError::Failed);
    }
    result.into_inner()
}
