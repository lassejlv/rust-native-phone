use std::{cell::RefCell, collections::HashMap, ptr};

use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObjectProtocol, ProtocolObject},
};
use objc2_core_foundation::{CFURL, CGRect};
use objc2_core_graphics::{CGDataProvider, CGFont};
use objc2_core_text::{CTFontManagerRegisterFontsForURL, CTFontManagerScope};
use objc2_foundation::{
    NSBundle, NSDictionary, NSMutableAttributedString, NSNumber, NSObject, NSRange, NSString, NSURL,
};
use objc2_ui_kit::{
    NSBaselineOffsetAttributeName, NSFontAttributeName, NSForegroundColorAttributeName,
    NSKernAttributeName, NSLinkAttributeName, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSStrikethroughStyleAttributeName, NSTextAlignment,
    NSUnderlineStyle, NSUnderlineStyleAttributeName, UIAction, UIColor,
    UIContentSizeCategoryAdjusting, UIEdgeInsets, UILabel, UIResponder, UIScrollViewDelegate,
    UITextItem, UITextView, UITextViewDelegate, UITraitCollection, UITraitEnvironment, UIView,
};
use rust_native_phone_core::{Label, NodeId, RichLabel, Slot, TextAlign, Value};

use crate::{application::send, style};

fn register(asset: &str) -> Option<Retained<NSString>> {
    let folder = NSBundle::mainBundle().resourcePath()?;
    let url = CFURL::from_file_path(format!("{folder}/assets/{asset}"))?;
    let provider = CGDataProvider::with_url(Some(&url))?;
    let font = CGFont::with_data_provider(&provider)?;
    let name = CGFont::post_script_name(Some(&font))?;
    // SAFETY: The bundle file URL is valid and no error output is requested.
    unsafe { CTFontManagerRegisterFontsForURL(&url, CTFontManagerScope::Process, ptr::null_mut()) };
    Some(NSString::from_str(&name.to_string()))
}

fn font_name(asset: &str) -> Option<Retained<NSString>> {
    thread_local! {
        static FONTS: RefCell<HashMap<String, Option<Retained<NSString>>>> = RefCell::default();
    }
    FONTS.with_borrow_mut(|fonts| {
        fonts
            .entry(asset.to_owned())
            .or_insert_with(|| register(asset))
            .clone()
    })
}

define_class!(
    // SAFETY: UILabel supports subclassing. UIKit calls this view on the main thread.
    #[unsafe(super(UILabel, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPLabel"]
    #[ivars = RefCell<Option<Box<Label>>>]
    pub(crate) struct LabelView;

    impl LabelView {
        #[unsafe(method(traitCollectionDidChange:))]
        fn traits_changed(&self, previous: Option<&UITraitCollection>) {
            // SAFETY: Matches UIView's trait change callback.
            let () = unsafe { msg_send![super(self), traitCollectionDidChange: previous] };
            let props = self.ivars().borrow();
            let Some(props) = props.as_ref() else { return };
            // SAFETY: Both trait collections are immutable snapshots.
            if previous.is_some_and(|old| unsafe {
                old.preferredContentSizeCategory() == self.traitCollection().preferredContentSizeCategory()
            }) {
                return;
            }
            if let Some(text) = self.text() {
                render(self, &text, props);
            }
        }
    }
);

impl LabelView {
    pub(crate) fn make(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::default());
        // SAFETY: initWithFrame: is UILabel's designated initializer.
        unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] }
    }

    pub(crate) fn apply(&self, props: &Label) {
        let native = props.font_size.is_none() && props.line_height.is_none();
        let dynamic = props.font_size.is_none() || props.scale_with.is_some();
        self.ivars()
            .replace((!native && dynamic).then(|| Box::new(props.clone())));
        self.setAdjustsFontForContentSizeCategory(native);
        set_label_text(self, &props.text, props);
    }
}

pub(crate) fn set_label_text(label: &UILabel, value: &str, props: &Label) {
    render(label, &NSString::from_str(value), props);
}

fn render(label: &UILabel, text: &NSString, props: &Label) {
    let name = props.font.as_deref().and_then(font_name);
    let (font, height) = style::label_metrics(props, name.as_deref(), &label.traitCollection());
    let color = style::color(props.color);
    let alignment = match props.align {
        TextAlign::Start => NSTextAlignment::Natural,
        TextAlign::Center => NSTextAlignment::Center,
        TextAlign::End => NSTextAlignment::Right,
    };
    label.setAttributedText(None);
    // SAFETY: Both values are UIKit objects of the required types.
    unsafe {
        label.setFont(Some(&font));
        label.setTextColor(Some(&color));
    }
    if !props.strikethrough && props.letter_spacing.is_none() && height.is_none() {
        label.setText(Some(text));
        label.setTextAlignment(alignment);
        return;
    }
    let styled =
        NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), text);
    let range = NSRange::new(0, styled.length());
    // SAFETY: Font, color and paragraph are UIKit objects; numeric attributes take NSNumbers.
    // The range covers the entire UTF-16 string.
    unsafe {
        styled.addAttribute_value_range(NSFontAttributeName, &font, range);
        styled.addAttribute_value_range(NSForegroundColorAttributeName, &color, range);
        if let Some(height) = height {
            let paragraph = NSMutableParagraphStyle::new();
            paragraph.setMinimumLineHeight(height);
            paragraph.setMaximumLineHeight(height);
            paragraph.setAlignment(alignment);
            paragraph.setLineBreakMode(label.lineBreakMode());
            styled.addAttribute_value_range(NSParagraphStyleAttributeName, &paragraph, range);
            styled.addAttribute_value_range(
                NSBaselineOffsetAttributeName,
                &NSNumber::new_f64((height - font.lineHeight()) / 2.0),
                range,
            );
        }
        if props.strikethrough {
            styled.addAttribute_value_range(
                NSStrikethroughStyleAttributeName,
                &NSNumber::new_isize(NSUnderlineStyle::Single.0),
                range,
            );
        }
        if let Some(spacing) = props.letter_spacing {
            styled.addAttribute_value_range(
                NSKernAttributeName,
                &NSNumber::new_f32(spacing),
                range,
            );
        }
    }
    label.setAttributedText(Some(&styled));
    label.setTextAlignment(alignment);
}

pub(crate) struct RichLabelView {
    text: Retained<UITextView>,
    _delegate: Retained<Links>,
}

impl RichLabelView {
    pub(crate) fn new(id: NodeId, mtm: MainThreadMarker) -> Self {
        let text = UITextView::new(mtm);
        text.setEditable(false);
        text.setSelectable(true);
        text.setScrollEnabled(false);
        text.setTextContainerInset(UIEdgeInsets {
            top: 0.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        });
        text.textContainer().setLineFragmentPadding(0.0);
        text.setBackgroundColor(Some(&UIColor::clearColor()));
        text.setAdjustsFontForContentSizeCategory(true);
        let this = Links::alloc(mtm).set_ivars(id);
        // SAFETY: `init` is NSObject's designated initializer.
        let delegate: Retained<Links> = unsafe { msg_send![super(this), init] };
        let underline = NSNumber::new_isize(NSUnderlineStyle::Single.0);
        // SAFETY: The attribute expects a number and this view owns its delegate.
        unsafe {
            let links = NSDictionary::from_slices(
                &[NSUnderlineStyleAttributeName],
                &[&*underline as &AnyObject],
            );
            text.setLinkTextAttributes(Some(&links));
            text.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        }
        Self {
            text,
            _delegate: delegate,
        }
    }

    pub(crate) fn view(&self) -> Retained<UIView> {
        Retained::into_super(Retained::into_super(self.text.clone()))
    }

    pub(crate) fn apply(&self, label: &RichLabel) {
        let styled = NSMutableAttributedString::initWithString(
            NSMutableAttributedString::alloc(),
            &NSString::from_str(&label.text),
        );
        let mut start = 0;
        for span in &label.spans {
            let range = NSRange::new(start, span.text.encode_utf16().count());
            start += range.length;
            // SAFETY: Ranges partition the string in UTF-16 code units. The keys expect
            // a UIFont, a UIColor and a URL, respectively.
            unsafe {
                styled.addAttribute_value_range(
                    NSFontAttributeName,
                    &style::font(span.style, span.weight),
                    range,
                );
                styled.addAttribute_value_range(
                    NSForegroundColorAttributeName,
                    &style::color(span.color),
                    range,
                );
                if let Some(index) = span.link
                    && let Some(url) =
                        NSURL::URLWithString(&NSString::from_str(&format!("rnp-link:{index}")))
                {
                    styled.addAttribute_value_range(NSLinkAttributeName, &url, range);
                }
            }
        }
        self.text.setAttributedText(Some(&styled));
    }
}

define_class!(
    // SAFETY: NSObject supports subclassing, with no custom drop behavior.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPInlineLinks"]
    #[ivars = NodeId]
    struct Links;

    // SAFETY: NSObject provides the required protocol methods.
    unsafe impl NSObjectProtocol for Links {}
    // SAFETY: This protocol has only optional methods.
    unsafe impl UIScrollViewDelegate for Links {}
    // SAFETY: The callback matches UITextViewDelegate's signature and ownership.
    unsafe impl UITextViewDelegate for Links {
        #[unsafe(method_id(textView:primaryActionForTextItem:defaultAction:))]
        fn action(
            &self,
            _: &UITextView,
            item: &UITextItem,
            _: &UIAction,
        ) -> Option<Retained<UIAction>> {
            self.link_action(item)
        }
    }
);

impl Links {
    fn link_action(&self, item: &UITextItem) -> Option<Retained<UIAction>> {
        let id = *self.ivars();
        let index = item
            .link()?
            .absoluteString()?
            .to_string()
            .strip_prefix("rnp-link:")?
            .parse()
            .ok()?;
        let tapped = RcBlock::new(move |_: ptr::NonNull<UIAction>| {
            send(id, Slot::TextLink, Value::Index(index));
        });
        // SAFETY: UIKit copies the block before returning.
        Some(unsafe { UIAction::actionWithHandler(RcBlock::as_ptr(&tapped), self.mtm()) })
    }
}
