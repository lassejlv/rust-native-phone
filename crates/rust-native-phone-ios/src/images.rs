//! Pictures. The ones from the web load in the background, shrink to the size they are shown at
//! and stay in memory for the next time.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    path::PathBuf,
    rc::{Rc, Weak},
    sync::atomic::{AtomicU64, Ordering},
};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchQueueGlobalPriority, GlobalQueueIdentifier};
use objc2::rc::Retained;
use objc2_core_foundation::CGSize;
use objc2_core_image::CIImage;
use objc2_foundation::{
    NSBundle, NSCache, NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSString, NSURL,
    NSURLResponse, NSURLSessionDataTask,
};
use objc2_ui_kit::{
    NSLayoutConstraint, UIColor, UIImage, UIImageRenderingMode, UIImageView, UITraitEnvironment,
    UIView, UIViewContentMode,
};
use rust_native_phone_core::{Common, Fit, Image, ImageSource};

use crate::{application::runtime, controls::round, effects::session};

/// Memory for pictures that aren't on the screen, in bytes. iOS also empties it when it runs low.
const MEMORY: usize = 64 * 1024 * 1024;

thread_local! {
    static KEPT: Retained<NSCache<NSString, UIImage>> = {
        // SAFETY: The cache is new and only used on this thread.
        unsafe {
            let kept = NSCache::new();
            kept.setTotalCostLimit(MEMORY);
            kept
        }
    };
    static LOADING: RefCell<HashMap<String, Loading>> = RefCell::default();
}

/// A picture on its way, and the views that wait for it.
struct Loading {
    /// Tells it apart from a cancelled request for the same picture.
    number: u64,
    /// The request to cancel when nobody waits any more. Files have none.
    task: Option<Retained<NSURLSessionDataTask>>,
    views: Vec<Weak<Picture>>,
}

/// The space a picture gets, in pixels.
#[derive(Debug, Clone, Copy)]
struct Frame {
    width: Option<f64>,
    height: Option<f64>,
    fit: Fit,
    screen: CGSize,
    scale: f64,
}

impl Frame {
    /// How much smaller a picture can get without looking worse. Never more than 1.
    fn shrinks(&self, picture: CGSize) -> f64 {
        let across = self.width.unwrap_or(self.screen.width) / picture.width;
        let down = self.height.map(|height| height / picture.height);
        let factor = match self.fit {
            Fit::Contain => down.map_or(across, |down| across.min(down)),
            Fit::Cover => down.map_or(across, |down| across.max(down)),
        };
        factor.min(1.0)
    }
}

/// An image view and the picture it should show.
pub(crate) struct Picture {
    source: RefCell<Option<Retained<UIImage>>>,
    blur: Cell<f32>,
    template: Cell<bool>,
    view: Retained<UIImageView>,
    /// Keeps the picture's proportions where the app didn't set both sides.
    shape: RefCell<Option<Retained<NSLayoutConstraint>>>,
    /// The picture from the web that is shown or on its way.
    wanted: RefCell<Option<String>>,
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.stop_waiting();
    }
}

impl Picture {
    pub(crate) fn new(view: Retained<UIImageView>) -> Self {
        Self {
            source: RefCell::default(),
            blur: Cell::default(),
            template: Cell::default(),
            view,
            shape: RefCell::default(),
            wanted: RefCell::default(),
        }
    }

    pub(crate) fn view(&self) -> Retained<UIView> {
        Retained::into_super(self.view.clone())
    }

    pub(crate) fn apply(self: &Rc<Self>, props: &Image, common: &Common) {
        self.blur.set(props.blur);
        self.template.set(props.tint.is_some());
        // SAFETY: The tint is a valid UIColor or nil to inherit the parent tint.
        unsafe {
            self.view
                .setTintColor(props.tint.map(crate::style::color).as_deref())
        };
        self.view.setContentMode(match props.fit {
            Fit::Contain => UIViewContentMode::ScaleAspectFit,
            Fit::Cover => UIViewContentMode::ScaleAspectFill,
        });
        round(&self.view, props.radius.into());
        self.view.setClipsToBounds(true);
        match &props.source {
            ImageSource::Asset(path) => {
                self.stop_waiting();
                self.show(asset(path).as_deref());
            }
            ImageSource::Web(address) => {
                self.load(address, self.frame(props.fit, common), |name, frame| {
                    request(address, name, frame)
                });
            }
            ImageSource::File(path) => {
                // A file can change while its name stays the same.
                let changed = fs::metadata(path).and_then(|about| about.modified());
                let label = format!("{changed:?} {}", path.display());
                self.load(&label, self.frame(props.fit, common), |name, frame| {
                    Some(open(path.clone(), name, frame))
                });
            }
        }
    }

    fn frame(&self, fit: Fit, common: &Common) -> Frame {
        let root = runtime().backend().root().view();
        let (size, scale) = root.map_or((CGSize::ZERO, 1.0), |root| {
            // SAFETY: The main thread may read the screen's scale.
            let scale = unsafe { root.traitCollection().displayScale() };
            (root.bounds().size, scale)
        });
        Frame {
            width: common.width.map(|points| f64::from(points) * scale),
            height: common.height.map(|points| f64::from(points) * scale),
            fit,
            screen: CGSize::new(size.width * scale, size.height * scale),
            scale,
        }
    }

    /// Show a picture from memory, or wait for `start` to bring it.
    fn load(
        self: &Rc<Self>,
        label: &str,
        frame: Frame,
        start: impl FnOnce(String, Frame) -> Option<Loading>,
    ) {
        let name = format!(
            "{:?} {:?} {:?} {label}",
            frame.width, frame.height, frame.fit
        );
        if self.wanted.borrow().as_ref() == Some(&name) {
            self.render();
            return;
        }
        self.stop_waiting();
        *self.wanted.borrow_mut() = Some(name.clone());
        // SAFETY: The cache is only used on this thread.
        let kept = KEPT.with(|kept| unsafe { kept.objectForKey(&NSString::from_str(&name)) });
        self.show(kept.as_deref());
        if kept.is_some() {
            return;
        }
        self.view
            .setBackgroundColor(Some(&UIColor::tertiarySystemFillColor()));
        LOADING.with_borrow_mut(|loading| {
            if let Some(same) = loading.get_mut(&name) {
                same.views.push(Rc::downgrade(self));
            } else if let Some(mut new) = start(name.clone(), frame) {
                new.views.push(Rc::downgrade(self));
                loading.insert(name, new);
            }
        });
    }

    fn show(&self, picture: Option<&UIImage>) {
        self.source.replace(picture.map(objc2::Message::retain));
        self.render();
        self.view.setBackgroundColor(None);
        if let Some(old) = self.shape.take() {
            old.setActive(false);
        }
        let Some(picture) = picture else { return };
        // SAFETY: Nothing else uses the picture while the main thread reads its size.
        let size = unsafe { picture.size() };
        if size.width > 0.0 {
            let shape = self.view.heightAnchor().constraintEqualToAnchor_multiplier(
                &self.view.widthAnchor(),
                size.height / size.width,
            );
            shape.setPriority(999.0);
            shape.setActive(true);
            self.shape.replace(Some(shape));
        }
    }

    fn render(&self) {
        let source = self.source.borrow();
        let mut picture = source.as_deref();
        let blurred;
        if let Some(original) = picture
            && self.blur.get() > 0.0
        {
            // SAFETY: The immutable image and its orientation are read on the main thread;
            // clamping before the filter and cropping afterwards preserve its finite extent.
            unsafe {
                if let Some(bitmap) = original.CGImage() {
                    let input = CIImage::imageWithCGImage(&bitmap);
                    let sigma = f64::from(self.blur.get()) * original.scale();
                    let output = input
                        .imageByClampingToExtent()
                        .imageByApplyingGaussianBlurWithSigma(sigma)
                        .imageByCroppingToRect(input.extent());
                    blurred = UIImage::imageWithCIImage_scale_orientation(
                        &output,
                        original.scale(),
                        original.imageOrientation(),
                    );
                    picture = Some(&blurred);
                }
            }
        }
        let template;
        if self.template.get()
            && let Some(image) = picture
        {
            template = image.imageWithRenderingMode(UIImageRenderingMode::AlwaysTemplate);
            picture = Some(&template);
        }
        self.view.setImage(picture);
    }

    /// Cancel the request unless another view waits for the same picture.
    fn stop_waiting(&self) {
        let Some(name) = self.wanted.take() else {
            return;
        };
        // The app may be shutting down.
        let _ = LOADING.try_with(|loading| {
            let mut loading = loading.borrow_mut();
            let Some(entry) = loading.get_mut(&name) else {
                return;
            };
            entry.views.retain(|view| {
                view.upgrade()
                    .is_some_and(|view| !std::ptr::eq(&raw const *view, self))
            });
            if entry.views.is_empty() {
                if let Some(task) = &entry.task {
                    task.cancel();
                }
                loading.remove(&name);
            }
        });
    }
}

fn asset(path: &str) -> Option<Retained<UIImage>> {
    let folder = NSBundle::mainBundle().resourcePath()?;
    UIImage::imageWithContentsOfFile(&NSString::from_str(&format!("{folder}/assets/{path}")))
}

fn next_number() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Decode a picture and hand it over without holding up the main thread.
fn decode_later(
    content: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
    name: String,
    number: u64,
    frame: Frame,
) {
    let workers = GlobalQueueIdentifier::Priority(DispatchQueueGlobalPriority::Default);
    DispatchQueue::global_queue(workers).exec_async(move || {
        let picture = content().and_then(|bytes| decode(&NSData::from_vec(bytes), frame));
        DispatchQueue::main().exec_async(move || finish(&name, number, picture.as_deref()));
    });
}

fn open(path: PathBuf, name: String, frame: Frame) -> Loading {
    let number = next_number();
    decode_later(move || fs::read(path).ok(), name, number, frame);
    Loading {
        number,
        task: None,
        views: Vec::new(),
    }
}

fn request(address: &str, name: String, frame: Frame) -> Option<Loading> {
    let number = next_number();
    let url = NSURL::URLWithString(&NSString::from_str(address))?;
    let finished = RcBlock::new(
        move |data: *mut NSData, response: *mut NSURLResponse, _error: *mut NSError| {
            // SAFETY: Foundation passes valid or null pointers for the duration of the call.
            let (data, response) = unsafe { (data.as_ref(), response.as_ref()) };
            let status = response
                .and_then(|response| response.downcast_ref::<NSHTTPURLResponse>())
                .map(NSHTTPURLResponse::statusCode);
            let bytes = data.filter(|_| status.is_some_and(|status| (200..300).contains(&status)));
            let bytes = bytes.map(NSData::to_vec);
            // The session calls back on one thread, which other requests need too.
            decode_later(move || bytes, name.clone(), number, frame);
        },
    );
    let request = NSMutableURLRequest::requestWithURL(&url);
    // SAFETY: The block only uses values that may move to another thread.
    let task = unsafe { session().dataTaskWithRequest_completionHandler(&request, &finished) };
    task.resume();
    Some(Loading {
        number,
        task: Some(task),
        views: Vec::new(),
    })
}

/// Decode a picture at the size it is shown at. A photo from a camera would otherwise take
/// around 50 MB.
fn decode(data: &NSData, frame: Frame) -> Option<Retained<UIImage>> {
    let picture = UIImage::imageWithData(data)?;
    // SAFETY: Nothing else uses the new picture.
    let size = unsafe { picture.size() };
    let factor = frame.shrinks(size);
    let ready = if factor < 1.0 {
        picture.imageByPreparingThumbnailOfSize(CGSize::new(
            (size.width * factor).round().max(1.0),
            (size.height * factor).round().max(1.0),
        ))
    } else {
        picture.imageByPreparingForDisplay()
    }?;
    // SAFETY: Nothing else uses the new picture.
    unsafe {
        let pixels = ready.CGImage()?;
        Some(UIImage::imageWithCGImage_scale_orientation(
            &pixels,
            frame.scale,
            ready.imageOrientation(),
        ))
    }
}

fn finish(name: &str, number: u64, picture: Option<&UIImage>) {
    if let Some(picture) = picture {
        // SAFETY: The cache is only used on this thread, and nothing changes the picture.
        KEPT.with(|kept| unsafe {
            let (size, scale) = (picture.size(), picture.scale());
            let bytes = size.width * size.height * scale * scale * 4.0;
            kept.setObject_forKey_cost(picture, &NSString::from_str(name), bytes as usize);
        });
    }
    let Some(done) = LOADING.with_borrow_mut(|loading| {
        let current = loading.get(name)?.number == number;
        current.then(|| loading.remove(name))?
    }) else {
        return;
    };
    for view in done.views.iter().filter_map(Weak::upgrade) {
        match picture {
            Some(picture) => view.show(Some(picture)),
            // Forget it, so the next time the view changes or scrolls into sight tries again.
            None => drop(view.wanted.take()),
        }
    }
}
