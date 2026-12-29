use std::{cell::Cell, rc::Rc};

use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel},
    sel,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSCalendar, NSCalendarIdentifierGregorian,
    NSCalendarUnit, NSDate, NSDateComponents, NSDictionary, NSNumber, NSObject, NSString,
    ns_string,
};
use objc2_quartz_core::kCACornerCurveContinuous;
use objc2_ui_kit::{
    NSFontAttributeName, NSLayoutConstraint, NSLineBreakMode, NSObjectUIAccessibility,
    NSStrikethroughStyleAttributeName, NSTextAlignment, NSUnderlineStyle, UIAction,
    UIActivityIndicatorView, UIActivityIndicatorViewStyle, UIBarButtonItem, UIBarButtonItemStyle,
    UIButton, UIButtonConfiguration, UIButtonConfigurationSize, UIColor,
    UIContentSizeCategoryAdjusting, UIControl, UIControlEvents, UIDatePicker, UIDatePickerMode,
    UIDatePickerStyle, UIFont, UIGestureRecognizer, UIGestureRecognizerState,
    UIImageSymbolConfiguration, UIImageView, UIKeyboardType, UILabel, UILayoutConstraintAxis,
    UILongPressGestureRecognizer, UIMenu, UIMenuElement, UIMenuElementState, UIProgressView,
    UIReturnKeyType, UIScrollViewDelegate, UISegmentedControl, UISlider, UIStackView,
    UIStackViewAlignment, UISwitch, UITapGestureRecognizer, UITextAutocapitalizationType,
    UITextAutocorrectionType, UITextField, UITextFieldDelegate, UITextFieldViewMode,
    UITextInputTraits, UITextView, UITextViewDelegate, UIView, UIViewContentMode,
};
use rust_native_phone_core::{
    Button, ButtonStyle, Date, DatePicker, Element, IconView, Keyboard, Label, NativeView, Node,
    NodeId, Picker, PickerStyle, Progress, Role, Slider, Slot, TextAlign, TextArea, TextField,
    TextStyle, Toggle, Tree, Value,
};

use crate::{
    application::{runtime, send},
    backend::Mounted,
    images::Picture,
    style,
};

const FIELD_HEIGHT: f64 = 48.0;
const FIELD_INSET: f64 = 14.0;
const FIELD_RADIUS: f64 = 14.0;
const TEXT_AREA_HEIGHT: f64 = 112.0;

type NativeFactory = Box<dyn Fn(MainThreadMarker) -> Retained<UIView>>;

/// Show a view made with UIKit, or any other Apple framework, in the app.
///
/// `make` runs once, when the view first shows.
pub fn native_view(make: impl Fn(MainThreadMarker) -> Retained<UIView> + 'static) -> NativeView {
    let factory: NativeFactory = Box::new(make);
    NativeView::from_factory(factory)
}

/// A native control and the target that listens to it.
pub(crate) enum Control {
    Spacer(Retained<UIView>),
    Divider(Retained<UIView>),
    Label(Retained<UILabel>),
    Icon(Retained<UIImageView>),
    Image(Rc<Picture>),
    AppleSignIn {
        button: Retained<UIControl>,
        _target: Retained<Target>,
    },
    Button(
        Retained<UIButton>,
        #[expect(dead_code, reason = "controls don't retain targets")] Retained<Target>,
    ),
    TextField(
        Retained<UITextField>,
        #[expect(dead_code, reason = "controls don't retain targets")] Retained<Target>,
    ),
    TextArea {
        area: Retained<UITextView>,
        hint: Retained<UILabel>,
        _target: Retained<Target>,
    },
    Toggle {
        row: Titled,
        switch: Retained<UISwitch>,
        _target: Retained<Target>,
    },
    Slider {
        slider: Retained<UISlider>,
        range: Cell<Slider>,
        _target: Retained<Target>,
    },
    Picker {
        id: NodeId,
        row: Titled,
        menu: Retained<UIButton>,
        segments: Retained<UISegmentedControl>,
        _target: Retained<Target>,
    },
    DatePicker {
        row: Titled,
        picker: Retained<UIDatePicker>,
        _target: Retained<Target>,
    },
    Progress {
        stack: Retained<UIStackView>,
        bar: Retained<UIProgressView>,
        spinner: Retained<UIActivityIndicatorView>,
    },
    Native(Retained<UIView>),
}

/// A title on one side of a row and a control on the other.
pub(crate) struct Titled {
    stack: Retained<UIStackView>,
    label: Retained<UILabel>,
}

impl Titled {
    fn new(mtm: MainThreadMarker) -> Self {
        let stack = UIStackView::new(mtm);
        stack.setAlignment(UIStackViewAlignment::Center);
        stack.setSpacing(12.0);
        let label = new_label(mtm);
        // SAFETY: The font is valid.
        unsafe { label.setFont(Some(&style::font(TextStyle::Body, None))) };
        stack.addArrangedSubview(&label);
        Self { stack, label }
    }

    fn set_title(&self, title: &str) {
        self.label.setText(Some(&NSString::from_str(title)));
        self.label.setHidden(title.is_empty());
    }
}

impl Control {
    pub(crate) fn new(id: NodeId, node: &Node, tree: &Tree, mtm: MainThreadMarker) -> Self {
        let control = match &node.element {
            Element::Divider(_) => Self::Divider(new_divider(mtm)),
            Element::Label(_) => Self::Label(new_label(mtm)),
            Element::Icon(_) => Self::Icon(new_image(mtm)),
            Element::Image(_) => Self::Image(Rc::new(Picture::new(new_image(mtm)))),
            Element::AppleSignInButton(_) => {
                let target = Target::new(id, mtm);
                let button = crate::account::apple_button(mtm);
                target.listen(&button, sel!(press:), UIControlEvents::TouchUpInside);
                Self::AppleSignIn {
                    button,
                    _target: target,
                }
            }
            Element::Button(_) => {
                let target = Target::new(id, mtm);
                let button = UIButton::new(mtm);
                target.listen(&button, sel!(press:), UIControlEvents::TouchUpInside);
                hug(&button, 252.0);
                Self::Button(button, target)
            }
            Element::TextField(_) => new_text_field(id, tree.in_list_row(id), mtm),
            Element::TextArea(_) => new_text_area(id, mtm),
            Element::Toggle(_) => {
                let row = Titled::new(mtm);
                let switch = UISwitch::new(mtm);
                let target = Target::new(id, mtm);
                target.listen(&switch, sel!(change:), UIControlEvents::ValueChanged);
                hug(&switch, 1000.0);
                row.stack.addArrangedSubview(&switch);
                Self::Toggle {
                    row,
                    switch,
                    _target: target,
                }
            }
            Element::Slider(props) => {
                let slider = UISlider::new(mtm);
                let target = Target::new(id, mtm);
                target.listen(&slider, sel!(change:), UIControlEvents::ValueChanged);
                Self::Slider {
                    slider,
                    range: Cell::new(*props),
                    _target: target,
                }
            }
            Element::Picker(_) => new_picker(id, mtm),
            Element::DatePicker(_) => {
                let row = Titled::new(mtm);
                let picker = UIDatePicker::new(mtm);
                picker.setDatePickerMode(UIDatePickerMode::Date);
                picker.setPreferredDatePickerStyle(UIDatePickerStyle::Compact);
                let target = Target::new(id, mtm);
                target.listen(&picker, sel!(change:), UIControlEvents::ValueChanged);
                hug(&picker, 1000.0);
                row.stack.addArrangedSubview(&picker);
                Self::DatePicker {
                    row,
                    picker,
                    _target: target,
                }
            }
            Element::Progress(_) => {
                let stack = UIStackView::new(mtm);
                stack.setAlignment(UIStackViewAlignment::Center);
                let bar = UIProgressView::new(mtm);
                let spinner = UIActivityIndicatorView::initWithActivityIndicatorStyle(
                    UIActivityIndicatorView::alloc(mtm),
                    UIActivityIndicatorViewStyle::Medium,
                );
                stack.addArrangedSubview(&bar);
                stack.addArrangedSubview(&spinner);
                Self::Progress {
                    stack,
                    bar,
                    spinner,
                }
            }
            Element::Native(native) => {
                let made = native.factory::<NativeFactory>().map(|make| make(mtm));
                Self::Native(made.unwrap_or_else(|| UIView::new(mtm)))
            }
            _ => Self::Spacer(new_spacer(mtm)),
        };
        control
            .view()
            .setTranslatesAutoresizingMaskIntoConstraints(false);
        control
    }

    pub(crate) fn view(&self) -> Retained<UIView> {
        match self {
            Self::Spacer(view) | Self::Divider(view) | Self::Native(view) => view.clone(),
            Self::Label(label) => Retained::into_super(label.clone()),
            Self::Icon(image) => Retained::into_super(image.clone()),
            Self::Image(picture) => picture.view(),
            Self::Button(button, _) => Retained::into_super(Retained::into_super(button.clone())),
            Self::AppleSignIn { button, .. } => Retained::into_super(button.clone()),
            Self::TextField(field, _) => Retained::into_super(Retained::into_super(field.clone())),
            Self::TextArea { area, .. } => Retained::into_super(Retained::into_super(area.clone())),
            Self::Toggle { row, .. } | Self::Picker { row, .. } | Self::DatePicker { row, .. } => {
                Retained::into_super(row.stack.clone())
            }
            Self::Slider { slider, .. } => {
                Retained::into_super(Retained::into_super(slider.clone()))
            }
            Self::Progress { stack, .. } => Retained::into_super(stack.clone()),
        }
    }

    pub(crate) fn focus(&self) {
        self.view().becomeFirstResponder();
    }

    pub(crate) fn apply(&self, node: &Node) {
        match (self, &node.element) {
            (Self::Label(label), Element::Label(props)) => apply_label(label, props),
            (Self::Icon(view), Element::Icon(props)) => apply_icon(view, props),
            (Self::Image(picture), Element::Image(props)) => picture.apply(props, &node.common),
            (Self::Button(button, _), Element::Button(props)) => apply_button(button, props),
            (Self::TextField(field, _), Element::TextField(props)) => {
                apply_text_field(field, props)
            }
            (Self::TextArea { area, hint, .. }, Element::TextArea(props)) => {
                apply_text_area(area, hint, props);
            }
            (Self::Toggle { row, switch, .. }, Element::Toggle(props)) => {
                apply_toggle(row, switch, props);
            }
            (Self::Slider { slider, range, .. }, Element::Slider(props)) => {
                range.set(*props);
                apply_slider(slider, props);
            }
            (
                Self::Picker {
                    id,
                    row,
                    menu,
                    segments,
                    ..
                },
                Element::Picker(props),
            ) => apply_picker(*id, row, menu, segments, props),
            (Self::DatePicker { row, picker, .. }, Element::DatePicker(props)) => {
                apply_date_picker(row, picker, props);
            }
            (Self::Progress { bar, spinner, .. }, Element::Progress(props)) => {
                apply_progress(bar, spinner, *props);
            }
            _ => {}
        }
    }

    /// What the user has set the control to.
    fn value(&self) -> Option<Value> {
        match self {
            Self::TextField(field, _) => Some(Value::Text(
                field
                    .text()
                    .map(|text| text.to_string())
                    .unwrap_or_default(),
            )),
            Self::TextArea { area, hint, .. } => {
                let text = area.text().to_string();
                hint.setHidden(!text.is_empty());
                Some(Value::Text(text))
            }
            Self::Toggle { switch, .. } => Some(Value::Bool(switch.isOn())),
            Self::Slider { slider, range, .. } => {
                Some(Value::Number(snap(slider.value().into(), &range.get())))
            }
            Self::Picker { segments, .. } => usize::try_from(segments.selectedSegmentIndex())
                .ok()
                .map(Value::Index),
            Self::DatePicker { picker, .. } => date_from(&picker.date()).map(Value::Date),
            _ => None,
        }
    }
}

fn snap(value: f64, range: &Slider) -> f64 {
    let snapped = if range.step > 0.0 {
        range.min + ((value - range.min) / range.step).round() * range.step
    } else {
        value
    };
    snapped.clamp(range.min, range.max)
}

/// Let a view keep its natural width when a row has space to spare.
fn hug(view: &UIView, priority: f32) {
    view.setContentHuggingPriority_forAxis(priority, UILayoutConstraintAxis::Horizontal);
    view.setContentCompressionResistancePriority_forAxis(
        priority.max(751.0),
        UILayoutConstraintAxis::Horizontal,
    );
}

pub(crate) fn round(view: &UIView, radius: f64) {
    let layer = view.layer();
    layer.setCornerRadius(radius);
    // SAFETY: The curve is a constant that Core Animation sets before the app launches.
    layer.setCornerCurve(unsafe { kCACornerCurveContinuous });
    view.setClipsToBounds(radius > 0.0);
}

pub(crate) fn new_spacer(mtm: MainThreadMarker) -> Retained<UIView> {
    let spacer = UIView::new(mtm);
    for axis in [
        UILayoutConstraintAxis::Horizontal,
        UILayoutConstraintAxis::Vertical,
    ] {
        spacer.setContentHuggingPriority_forAxis(1.0, axis);
        spacer.setContentCompressionResistancePriority_forAxis(1.0, axis);
    }
    spacer.setTag(SPACER_TAG);
    spacer
}

/// Marks spacers so stacks can share space between them.
const SPACER_TAG: isize = 0x52_4E_50;

/// Give all spacers in a stack the same share of the spare space.
pub(crate) fn share_evenly(stack: &UIStackView) {
    let name = ns_string!("rnp-equal-spacers");
    for old in stack.constraints() {
        if old
            .identifier()
            .is_some_and(|identifier| &*identifier == name)
        {
            old.setActive(false);
        }
    }
    let spacers: Vec<_> = stack
        .arrangedSubviews()
        .iter()
        .filter(|view| view.tag() == SPACER_TAG)
        .collect();
    let horizontal = stack.axis() == UILayoutConstraintAxis::Horizontal;
    for pair in spacers.windows(2) {
        let same = if horizontal {
            pair[1]
                .widthAnchor()
                .constraintEqualToAnchor(&pair[0].widthAnchor())
        } else {
            pair[1]
                .heightAnchor()
                .constraintEqualToAnchor(&pair[0].heightAnchor())
        };
        same.setPriority(500.0);
        same.setIdentifier(Some(name));
        same.setActive(true);
    }
}

/// How firmly a label in a row keeps the width of its words. The one that stretches lets go
/// before anything else does.
const STRETCHED_LABEL: f32 = 249.0;
const SNUG_LABEL: f32 = 252.0;

/// Set whether a label in a row takes the spare width or stays as wide as its words.
///
/// Only the stretched label may wrap. With two labels that wrap, a stack view gives each of
/// them half of the row, no matter how short they are.
pub(crate) fn fit_in_row(label: &UILabel, props: &Label, stretched: bool) {
    let priority = if stretched {
        STRETCHED_LABEL
    } else {
        SNUG_LABEL
    };
    label.setContentHuggingPriority_forAxis(priority, UILayoutConstraintAxis::Horizontal);
    label.setNumberOfLines(line_limit(label, props));
}

fn line_limit(label: &UILabel, props: &Label) -> isize {
    let hugging = label.contentHuggingPriorityForAxis(UILayoutConstraintAxis::Horizontal);
    if props.lines == 0 && hugging >= SNUG_LABEL {
        1
    } else {
        isize::try_from(props.lines).unwrap_or(0)
    }
}

fn new_divider(mtm: MainThreadMarker) -> Retained<UIView> {
    let line = UIView::new(mtm);
    line.setBackgroundColor(Some(&UIColor::separatorColor()));
    line.heightAnchor()
        .constraintEqualToConstant(0.5)
        .setActive(true);
    line
}

fn new_label(mtm: MainThreadMarker) -> Retained<UILabel> {
    let label = UILabel::new(mtm);
    label.setNumberOfLines(0);
    label.setAdjustsFontForContentSizeCategory(true);
    label
        .setContentCompressionResistancePriority_forAxis(740.0, UILayoutConstraintAxis::Horizontal);
    label
}

fn new_image(mtm: MainThreadMarker) -> Retained<UIImageView> {
    let view = UIImageView::new(mtm);
    view.setContentMode(UIViewContentMode::ScaleAspectFit);
    view.setContentHuggingPriority_forAxis(253.0, UILayoutConstraintAxis::Horizontal);
    view
}

fn new_text_field(id: NodeId, in_row: bool, mtm: MainThreadMarker) -> Control {
    let field = UITextField::new(mtm);
    let target = Target::new(id, mtm);
    target.listen(&field, sel!(change:), UIControlEvents::EditingChanged);
    field.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    field.setFont(Some(&style::font(TextStyle::Body, None)));
    field.setAdjustsFontForContentSizeCategory(true);
    field.setContentHuggingPriority_forAxis(50.0, UILayoutConstraintAxis::Horizontal);
    if !in_row {
        field.setBackgroundColor(Some(&UIColor::tertiarySystemFillColor()));
        round(&field, FIELD_RADIUS);
        field
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(FIELD_HEIGHT)
            .setActive(true);
        let inset = || {
            let view = UIView::new(mtm);
            // Let taps through, so they reach the field.
            view.setUserInteractionEnabled(false);
            view.widthAnchor()
                .constraintEqualToConstant(FIELD_INSET)
                .setActive(true);
            view
        };
        field.setLeftView(Some(&inset()));
        field.setLeftViewMode(UITextFieldViewMode::Always);
        field.setRightView(Some(&inset()));
        field.setRightViewMode(UITextFieldViewMode::Always);
    }
    Control::TextField(field, target)
}

fn new_text_area(id: NodeId, mtm: MainThreadMarker) -> Control {
    let area = UITextView::new(mtm);
    let target = Target::new(id, mtm);
    // SAFETY: The delegate is kept alive next to the text view.
    unsafe {
        area.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        area.setFont(Some(&style::font(TextStyle::Body, None)));
    }
    area.setAdjustsFontForContentSizeCategory(true);
    area.setScrollEnabled(false);
    area.setBackgroundColor(Some(&UIColor::tertiarySystemFillColor()));
    round(&area, FIELD_RADIUS);
    let inset = FIELD_INSET - area.textContainer().lineFragmentPadding();
    area.setTextContainerInset(objc2_ui_kit::UIEdgeInsets {
        top: FIELD_INSET,
        left: inset,
        bottom: FIELD_INSET,
        right: inset,
    });
    let hint = new_label(mtm);
    hint.setTranslatesAutoresizingMaskIntoConstraints(false);
    // SAFETY: The font and color are valid.
    unsafe {
        hint.setFont(Some(&style::font(TextStyle::Body, None)));
        hint.setTextColor(Some(&UIColor::placeholderTextColor()));
    }
    area.addSubview(&hint);
    let frame = area.frameLayoutGuide();
    let constraints = [
        area.heightAnchor()
            .constraintGreaterThanOrEqualToConstant(TEXT_AREA_HEIGHT),
        hint.topAnchor()
            .constraintEqualToAnchor_constant(&frame.topAnchor(), FIELD_INSET),
        hint.leadingAnchor()
            .constraintEqualToAnchor_constant(&frame.leadingAnchor(), FIELD_INSET),
        hint.trailingAnchor()
            .constraintEqualToAnchor_constant(&frame.trailingAnchor(), -FIELD_INSET),
    ];
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints), mtm);
    Control::TextArea {
        area,
        hint,
        _target: target,
    }
}

fn new_picker(id: NodeId, mtm: MainThreadMarker) -> Control {
    let row = Titled::new(mtm);
    let menu = UIButton::new(mtm);
    menu.setConfiguration(Some(&UIButtonConfiguration::plainButtonConfiguration(mtm)));
    menu.setShowsMenuAsPrimaryAction(true);
    menu.setChangesSelectionAsPrimaryAction(true);
    hug(&menu, 252.0);
    let segments = UISegmentedControl::new(mtm);
    let target = Target::new(id, mtm);
    target.listen(&segments, sel!(change:), UIControlEvents::ValueChanged);
    row.stack.addArrangedSubview(&menu);
    row.stack.addArrangedSubview(&segments);
    Control::Picker {
        id,
        row,
        menu,
        segments,
        _target: target,
    }
}

fn apply_label(label: &UILabel, props: &Label) {
    let text = NSString::from_str(&props.text);
    // SAFETY: The font and color are valid.
    unsafe {
        label.setFont(Some(&style::font(props.style, props.weight)));
        label.setTextColor(Some(&style::color(props.color)));
    }
    if props.strikethrough {
        // SAFETY: The name is a constant that UIKit sets before the app launches.
        let name = unsafe { NSStrikethroughStyleAttributeName };
        let single = NSNumber::new_isize(NSUnderlineStyle::Single.0);
        let attributes: Retained<NSDictionary<NSAttributedStringKey, AnyObject>> =
            NSDictionary::from_slices(&[name], &[&*single as &AnyObject]);
        // SAFETY: The dictionary maps the strikethrough attribute to a number.
        let struck = unsafe {
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &text,
                Some(&attributes),
            )
        };
        label.setAttributedText(Some(&struck));
    } else {
        label.setAttributedText(None);
        label.setText(Some(&text));
    }
    label.setNumberOfLines(line_limit(label, props));
    label.setTextAlignment(match props.align {
        TextAlign::Start => NSTextAlignment::Natural,
        TextAlign::Center => NSTextAlignment::Center,
        TextAlign::End => NSTextAlignment::Right,
    });
}

pub(crate) fn font_attributes(
    font: &UIFont,
) -> Retained<NSDictionary<NSAttributedStringKey, AnyObject>> {
    // SAFETY: The name is a constant that UIKit sets before the app launches.
    let name = unsafe { NSFontAttributeName };
    NSDictionary::from_slices(&[name], &[font as &AnyObject])
}

fn apply_icon(view: &UIImageView, props: &IconView) {
    /// SF Symbols draw a little larger than their point size.
    const OPTICAL: f64 = 0.88;
    let size =
        UIImageSymbolConfiguration::configurationWithPointSize(f64::from(props.size) * OPTICAL);
    view.setPreferredSymbolConfiguration(Some(&size));
    view.setImage(style::symbol(props.icon).as_deref());
    // SAFETY: The color is valid.
    unsafe { view.setTintColor(Some(&style::color(props.color))) };
}

fn apply_button(button: &UIButton, props: &Button) {
    let mtm = button.mtm();
    let has_glass = objc2::available!(ios = 26.0);
    let configuration = match props.style {
        ButtonStyle::Filled => UIButtonConfiguration::filledButtonConfiguration(mtm),
        ButtonStyle::Plain => UIButtonConfiguration::plainButtonConfiguration(mtm),
        ButtonStyle::Glass if has_glass => UIButtonConfiguration::glassButtonConfiguration(mtm),
        _ => UIButtonConfiguration::grayButtonConfiguration(mtm),
    };
    if props.title.is_empty() {
        configuration.setTitle(None);
    } else {
        configuration.setTitle(Some(&NSString::from_str(&props.title)));
    }
    configuration.setImage(props.icon.and_then(style::symbol).as_deref());
    configuration.setImagePadding(8.0);
    configuration.setTitleLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    if props.style != ButtonStyle::Plain {
        configuration.setButtonSize(UIButtonConfigurationSize::Large);
    }
    let destructive = props.role == Role::Destructive;
    if props.style == ButtonStyle::Filled {
        if destructive {
            configuration.setBaseBackgroundColor(Some(&UIColor::systemRedColor()));
        } else {
            configuration.setBaseForegroundColor(Some(&style::color(
                rust_native_phone_core::Color::OnAccent,
            )));
        }
    } else if destructive {
        configuration.setBaseForegroundColor(Some(&UIColor::systemRedColor()));
    }
    button.setConfiguration(Some(&configuration));
    button.setEnabled(props.enabled);
}

fn apply_text_field(field: &UITextField, props: &TextField) {
    let current = field
        .text()
        .map(|text| text.to_string())
        .unwrap_or_default();
    if current != props.text {
        field.setText(Some(&NSString::from_str(&props.text)));
    }
    field.setPlaceholder(Some(&NSString::from_str(&props.placeholder)));
    field.setEnabled(props.enabled);
    field.setSecureTextEntry(props.secure);
    field.setReturnKeyType(UIReturnKeyType::Done);
    let (keyboard, prose) = match props.keyboard {
        Keyboard::Text => (UIKeyboardType::Default, !props.secure),
        Keyboard::Number => (UIKeyboardType::NumberPad, false),
        Keyboard::Decimal => (UIKeyboardType::DecimalPad, false),
        Keyboard::Email => (UIKeyboardType::EmailAddress, false),
        Keyboard::Phone => (UIKeyboardType::PhonePad, false),
        Keyboard::Url => (UIKeyboardType::URL, false),
    };
    field.setKeyboardType(keyboard);
    field.setAutocapitalizationType(if prose {
        UITextAutocapitalizationType::Sentences
    } else {
        UITextAutocapitalizationType::None
    });
    field.setAutocorrectionType(if prose {
        UITextAutocorrectionType::Default
    } else {
        UITextAutocorrectionType::No
    });
}

fn apply_text_area(area: &UITextView, hint: &UILabel, props: &TextArea) {
    let current = area.text().to_string();
    if current != props.text {
        area.setText(Some(&NSString::from_str(&props.text)));
    }
    hint.setText(Some(&NSString::from_str(&props.placeholder)));
    hint.setHidden(!props.text.is_empty());
}

fn apply_toggle(row: &Titled, switch: &UISwitch, props: &Toggle) {
    row.set_title(&props.title);
    if switch.isOn() != props.on {
        switch.setOn_animated(props.on, switch.window().is_some());
    }
    switch.setEnabled(props.enabled);
    if !props.title.is_empty() {
        switch.setAccessibilityLabel(Some(&NSString::from_str(&props.title)), switch.mtm());
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "UIKit sliders use 32-bit floats"
)]
fn apply_slider(slider: &UISlider, props: &Slider) {
    slider.setMinimumValue(props.min as f32);
    slider.setMaximumValue(props.max as f32);
    let value = props.value as f32;
    if (slider.value() - value).abs() > f32::EPSILON {
        slider.setValue(value);
    }
}

fn apply_picker(
    id: NodeId,
    row: &Titled,
    menu: &UIButton,
    segments: &UISegmentedControl,
    props: &Picker,
) {
    let mtm = menu.mtm();
    let segmented = props.style == PickerStyle::Segmented;
    row.set_title(if segmented { "" } else { &props.title });
    menu.setHidden(segmented);
    segments.setHidden(!segmented);
    let title = NSString::from_str(&props.title);
    if segmented {
        segments.setAccessibilityLabel(Some(&title), mtm);
        let same = segments.numberOfSegments() == props.options.len()
            && props.options.iter().enumerate().all(|(index, option)| {
                segments
                    .titleForSegmentAtIndex(index)
                    .is_some_and(|title| title.to_string() == *option)
            });
        if !same {
            segments.removeAllSegments();
            for (index, option) in props.options.iter().enumerate() {
                segments.insertSegmentWithTitle_atIndex_animated(
                    Some(&NSString::from_str(option)),
                    index,
                    false,
                );
            }
        }
        segments.setSelectedSegmentIndex(isize::try_from(props.selected).unwrap_or(-1));
        return;
    }
    menu.setAccessibilityLabel(Some(&title), mtm);
    let actions: Vec<Retained<UIMenuElement>> = props
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let chosen = RcBlock::new(move |_: std::ptr::NonNull<UIAction>| {
                send(id, Slot::Change, Value::Index(index));
            });
            // SAFETY: UIKit copies the block before this returns.
            let action = unsafe {
                UIAction::actionWithTitle_image_identifier_handler(
                    &NSString::from_str(option),
                    None,
                    None,
                    RcBlock::as_ptr(&chosen),
                    mtm,
                )
            };
            action.setState(if index == props.selected {
                UIMenuElementState::On
            } else {
                UIMenuElementState::Off
            });
            Retained::into_super(action)
        })
        .collect();
    let children = NSArray::from_retained_slice(&actions);
    menu.setMenu(Some(&UIMenu::menuWithChildren(&children, mtm)));
}

fn gregorian() -> Retained<NSCalendar> {
    // SAFETY: The identifier is a constant that Foundation sets before the app launches.
    let identifier = unsafe { NSCalendarIdentifierGregorian };
    NSCalendar::initWithCalendarIdentifier(NSCalendar::alloc(), identifier)
        .expect("Foundation always has the Gregorian calendar")
}

fn date_from(date: &NSDate) -> Option<Date> {
    let units = NSCalendarUnit::Year | NSCalendarUnit::Month | NSCalendarUnit::Day;
    let parts = gregorian().components_fromDate(units, date);
    Some(Date {
        year: i32::try_from(parts.year()).ok()?,
        month: u8::try_from(parts.month()).ok()?,
        day: u8::try_from(parts.day()).ok()?,
    })
}

fn apply_date_picker(row: &Titled, picker: &UIDatePicker, props: &DatePicker) {
    row.set_title(&props.title);
    if date_from(&picker.date()) == Some(props.date) {
        return;
    }
    let parts = NSDateComponents::new();
    parts.setYear(isize::try_from(props.date.year).unwrap_or(1970));
    parts.setMonth(isize::from(props.date.month));
    parts.setDay(isize::from(props.date.day));
    if let Some(date) = gregorian().dateFromComponents(&parts) {
        picker.setDate(&date);
    }
}

fn apply_progress(bar: &UIProgressView, spinner: &UIActivityIndicatorView, props: Progress) {
    bar.setHidden(props.value.is_none());
    spinner.setHidden(props.value.is_some());
    match props.value {
        Some(value) => {
            spinner.stopAnimating();
            bar.setProgress_animated(value, bar.window().is_some());
        }
        None => spinner.startAnimating(),
    }
}

define_class!(
    /// Turns UIKit's target-action and delegate calls into app events for one element.
    // SAFETY: `NSObject` may be subclassed and `Target` doesn't implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPTarget"]
    #[ivars = NodeId]
    pub(crate) struct Target;

    impl Target {
        #[unsafe(method(press:))]
        fn press(&self, _sender: &AnyObject) {
            send(*self.ivars(), Slot::Press, Value::None);
        }

        /// UIKit also calls this while the finger moves and when it lifts.
        #[unsafe(method(hold:))]
        fn hold(&self, recognizer: &UIGestureRecognizer) {
            if recognizer.state() == UIGestureRecognizerState::Began {
                send(*self.ivars(), Slot::LongPress, Value::None);
            }
        }

        #[unsafe(method(refresh:))]
        fn refresh(&self, _sender: &AnyObject) {
            send(*self.ivars(), Slot::Refresh, Value::None);
        }

        #[unsafe(method(change:))]
        fn change(&self, _sender: &AnyObject) {
            self.send_value();
        }
    }

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Target {}

    // SAFETY: The signature matches UIKit's.
    unsafe impl UITextFieldDelegate for Target {
        #[unsafe(method(textFieldShouldReturn:))]
        fn should_return(&self, field: &UITextField) -> bool {
            let id = *self.ivars();
            let submits = matches!(
                runtime().renderer().tree().get(id).map(|node| &node.element),
                Some(Element::TextField(props)) if props.submits
            );
            if submits {
                send(id, Slot::Submit, Value::None);
            } else {
                field.resignFirstResponder();
            }
            false
        }
    }

    // SAFETY: The protocol's methods are all optional.
    unsafe impl UIScrollViewDelegate for Target {}

    // SAFETY: The signature matches UIKit's.
    unsafe impl UITextViewDelegate for Target {
        #[unsafe(method(textViewDidChange:))]
        fn did_change(&self, _view: &UITextView) {
            self.send_value();
        }
    }
);

impl Target {
    pub(crate) fn new(id: NodeId, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(id);
        // SAFETY: `init` is the designated initializer of `NSObject`.
        unsafe { msg_send![super(this), init] }
    }

    pub(crate) fn listen(&self, control: &UIControl, action: Sel, events: UIControlEvents) {
        // SAFETY: `Target` has all the selectors this crate passes, with one object argument.
        unsafe { control.addTarget_action_forControlEvents(Some(self), action, events) };
    }

    pub(crate) fn tap_recognizer(&self) -> Retained<UIGestureRecognizer> {
        let recognizer = UITapGestureRecognizer::new(self.mtm());
        // SAFETY: `Target` has a `press:` method with one object argument.
        unsafe { recognizer.addTarget_action(self, sel!(press:)) };
        Retained::into_super(recognizer)
    }

    pub(crate) fn hold_recognizer(&self) -> Retained<UIGestureRecognizer> {
        let recognizer = UILongPressGestureRecognizer::new(self.mtm());
        // SAFETY: `Target` has a `hold:` method that takes this recognizer.
        unsafe { recognizer.addTarget_action(self, sel!(hold:)) };
        Retained::into_super(recognizer)
    }

    pub(crate) fn bar_item(&self) -> Retained<UIBarButtonItem> {
        // SAFETY: `Target` has a `press:` method with one object argument.
        unsafe {
            UIBarButtonItem::initWithTitle_style_target_action(
                UIBarButtonItem::alloc(self.mtm()),
                None,
                UIBarButtonItemStyle::Plain,
                Some(self),
                Some(sel!(press:)),
            )
        }
    }

    fn send_value(&self) {
        let id = *self.ivars();
        let mounted = runtime().backend().get(id);
        if let Some(Mounted::Control(control)) = mounted.as_deref()
            && let Some(value) = control.value()
        {
            send(id, Slot::Change, value);
        }
    }
}
