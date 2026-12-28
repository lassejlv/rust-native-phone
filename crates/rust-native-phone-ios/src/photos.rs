//! Photos from the user's library and camera. They become JPEG files without the place they were
//! taken, so an app doesn't share more than the user expects.

use std::{cell::RefCell, fs, path::PathBuf};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchQueueGlobalPriority, GlobalQueueIdentifier};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, extern_class,
    msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, NSObjectProtocol, ProtocolObject},
};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeVideo};
use objc2_core_foundation::CGSize;
use objc2_foundation::{
    NSArray, NSBundle, NSData, NSDictionary, NSError, NSObject, NSTemporaryDirectory, NSUUID,
    ns_string,
};
use objc2_photos_ui::{PHPickerConfiguration, PHPickerFilter, PHPickerResult};
use objc2_ui_kit::{
    UIAdaptivePresentationControllerDelegate, UIImage, UIImagePickerController,
    UIImagePickerControllerDelegate, UIImagePickerControllerInfoKey,
    UIImagePickerControllerOriginalImage, UIImagePickerControllerSourceType,
    UINavigationControllerDelegate, UIPresentationController, UIResponder, UIViewController,
};
use rust_native_phone_core::{Photo, PhotoError, Reply, Token};

use crate::{
    application::runtime,
    effects::{reply, reply_from_any_thread},
};

/// The longest side of a photo in pixels.
const LONGEST: f64 = 4096.0;
const QUALITY: f64 = 0.9;

thread_local! {
    /// The pickers only keep a weak reference to it.
    static LISTENER: RefCell<Option<Retained<Listener>>> = const { RefCell::new(None) };
}

extern_class!(
    /// The system's photo picker, which `objc2-photos-ui` only has for macOS.
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PHPickerViewController"]
    struct PhotoPicker;
);

fn answer(token: Token, photo: Result<Photo, PhotoError>) {
    reply_from_any_thread(token, Reply::Photo(photo));
}

pub(crate) fn pick(token: Token, mtm: MainThreadMarker) {
    // SAFETY: These are ordinary calls on new objects.
    let settings = unsafe {
        let settings = PHPickerConfiguration::init(PHPickerConfiguration::alloc());
        settings.setFilter(Some(&PHPickerFilter::imagesFilter()));
        settings
    };
    // SAFETY: The initializer takes a configuration.
    let picker: Retained<PhotoPicker> =
        unsafe { msg_send![PhotoPicker::alloc(mtm), initWithConfiguration: &*settings] };
    let listener = Listener::new(token, mtm);
    // SAFETY: The listener has the only method that the picker calls.
    let () = unsafe { msg_send![&picker, setDelegate: &*listener] };
    present(&picker, listener);
}

pub(crate) fn take(token: Token, mtm: MainThreadMarker) {
    let camera = UIImagePickerControllerSourceType::Camera;
    if !UIImagePickerController::isSourceTypeAvailable(camera, mtm) {
        reply(token, Reply::Photo(Err(PhotoError::NoCamera)));
        return;
    }
    // iOS closes an app that uses the camera without saying why.
    let reason =
        NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("NSCameraUsageDescription"));
    if reason.is_none() {
        let hint = "add NSCameraUsageDescription under [package.metadata.phone.ios.info-plist]";
        reply(token, Reply::Photo(Err(PhotoError::Failed(hint.into()))));
        return;
    }
    // SAFETY: The media type is a constant that AVFoundation sets before the app launches.
    let Some(video) = (unsafe { AVMediaTypeVideo }) else {
        reply(token, Reply::Photo(Err(PhotoError::NoCamera)));
        return;
    };
    // SAFETY: Video is a valid media type here.
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(video) } {
        AVAuthorizationStatus::Authorized => open_camera(token, mtm),
        AVAuthorizationStatus::NotDetermined => {
            let decided = RcBlock::new(move |allowed: Bool| {
                DispatchQueue::main().exec_async(move || {
                    let mtm = MainThreadMarker::new().expect("the main queue is on this thread");
                    if allowed.as_bool() {
                        open_camera(token, mtm);
                    } else {
                        reply(token, Reply::Photo(Err(PhotoError::NotAllowed)));
                    }
                });
            });
            // SAFETY: Video is a valid media type here, and the app says why it needs it.
            unsafe {
                AVCaptureDevice::requestAccessForMediaType_completionHandler(video, &decided);
            }
        }
        _ => reply(token, Reply::Photo(Err(PhotoError::NotAllowed))),
    }
}

fn open_camera(token: Token, mtm: MainThreadMarker) {
    let picker = UIImagePickerController::new(mtm);
    picker.setSourceType(UIImagePickerControllerSourceType::Camera);
    let listener = Listener::new(token, mtm);
    // SAFETY: The listener implements both protocols that the picker expects.
    unsafe { picker.setDelegate(Some(&listener)) };
    present(&picker, listener);
}

fn present(picker: &UIViewController, listener: Retained<Listener>) {
    if let Some(presentation) = picker.presentationController() {
        // SAFETY: The listener outlives the picker.
        unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(&*listener))) };
    }
    LISTENER.replace(Some(listener));
    runtime()
        .backend()
        .front()
        .presentViewController_animated_completion(picker, true, None);
}

define_class!(
    // SAFETY: `NSObject` may be subclassed and `Listener` doesn't implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPPhotoListener"]
    #[ivars = Token]
    struct Listener;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        #[unsafe(method(picker:didFinishPicking:))]
        fn picked(&self, picker: &PhotoPicker, results: &NSArray<PHPickerResult>) {
            let token = self.close(picker);
            let Some(result) = results.firstObject() else {
                answer(token, Err(PhotoError::Cancelled));
                return;
            };
            let loaded = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
                // SAFETY: Foundation passes valid or null pointers for the duration of the call.
                let (data, error) = unsafe { (data.as_ref(), error.as_ref()) };
                let photo = match data.and_then(UIImage::imageWithData) {
                    Some(photo) => save(&photo),
                    None => Err(PhotoError::Failed(error.map_or_else(
                        || "it isn't a picture".to_owned(),
                        |error| error.localizedDescription().to_string(),
                    ))),
                };
                answer(token, photo);
            });
            // SAFETY: The block only uses values that may move to another thread.
            unsafe {
                result
                    .itemProvider()
                    .loadDataRepresentationForTypeIdentifier_completionHandler(
                        ns_string!("public.image"),
                        &loaded,
                    );
            }
        }
    }

    // SAFETY: The signatures match UIKit's.
    unsafe impl UIImagePickerControllerDelegate for Listener {
        #[unsafe(method(imagePickerController:didFinishPickingMediaWithInfo:))]
        fn taken(
            &self,
            picker: &UIImagePickerController,
            info: &NSDictionary<UIImagePickerControllerInfoKey, AnyObject>,
        ) {
            let token = self.close(picker);
            // SAFETY: The key is a constant that UIKit sets before the app launches.
            let photo = info.objectForKey(unsafe { UIImagePickerControllerOriginalImage });
            let Some(photo) = photo.and_then(|photo| photo.downcast::<UIImage>().ok()) else {
                answer(token, Err(PhotoError::Failed("it isn't a picture".into())));
                return;
            };
            let workers = GlobalQueueIdentifier::Priority(DispatchQueueGlobalPriority::Default);
            DispatchQueue::global_queue(workers).exec_async(move || answer(token, save(&photo)));
        }

        #[unsafe(method(imagePickerControllerDidCancel:))]
        fn cancelled(&self, picker: &UIImagePickerController) {
            answer(self.close(picker), Err(PhotoError::Cancelled));
        }
    }

    // SAFETY: The protocol has no required methods.
    unsafe impl UINavigationControllerDelegate for Listener {}

    // SAFETY: The signature matches UIKit's.
    unsafe impl UIAdaptivePresentationControllerDelegate for Listener {
        /// The photo picker doesn't say so itself when the user swipes it away.
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn swiped_away(&self, _presentation: &UIPresentationController) {
            answer(*self.ivars(), Err(PhotoError::Cancelled));
        }
    }
);

impl Listener {
    fn new(token: Token, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(token);
        // SAFETY: `init` is the designated initializer of `NSObject`.
        unsafe { msg_send![super(this), init] }
    }

    fn close(&self, picker: &UIViewController) -> Token {
        let token = *self.ivars();
        picker.dismissViewControllerAnimated_completion(true, None);
        token
    }
}

/// Write a photo to a file that iOS deletes when it needs the space.
fn save(photo: &UIImage) -> Result<Photo, PhotoError> {
    let failed = |reason: &str| PhotoError::Failed(reason.to_owned());
    // SAFETY: Only this thread uses the photo.
    let size = unsafe { photo.size() };
    // SAFETY: Only this thread uses the photo.
    let scale = unsafe { photo.scale() };
    let shrink = (LONGEST / (size.width.max(size.height) * scale)).min(1.0);
    let smaller = (shrink < 1.0).then(|| {
        photo.imageByPreparingThumbnailOfSize(CGSize::new(
            (size.width * shrink).round(),
            (size.height * shrink).round(),
        ))
    });
    let content = smaller
        .flatten()
        .as_deref()
        .unwrap_or(photo)
        .jpeg_representation(QUALITY)
        .ok_or_else(|| failed("it can't be saved as a JPEG"))?;
    let name = format!("{}.jpg", NSUUID::new().UUIDString());
    let path = PathBuf::from(NSTemporaryDirectory().to_string()).join(name);
    fs::write(&path, content.to_vec()).map_err(|error| failed(&error.to_string()))?;
    Ok(Photo::new(path))
}
