use std::{cell::OnceCell, ptr::NonNull};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::{NSBundle, NSString};
use objc2_ui_kit::{
    UIColor, UIContentSizeCategoryLarge, UIFont, UIFontDescriptor, UIFontMetrics, UIFontTextStyle,
    UIFontTextStyleBody, UIFontTextStyleFootnote, UIFontTextStyleHeadline,
    UIFontTextStyleLargeTitle, UIFontTextStyleSubheadline, UIFontTextStyleTitle2, UIFontWeight,
    UIFontWeightBold, UIFontWeightMedium, UIFontWeightRegular, UIFontWeightSemibold, UIImage,
    UITraitCollection, UIUserInterfaceStyle,
};
use rust_native_phone_core::{Color, Icon, Label, TextStyle, Weight};

/// Light and dark accents the build tool wrote to the app's `Info.plist`.
#[derive(Debug, Clone, Copy)]
struct Accent {
    light: u32,
    dark: u32,
}

fn accent() -> Option<Accent> {
    thread_local! {
        static ACCENT: OnceCell<Option<Accent>> = const { OnceCell::new() };
    }
    let read = |key: &str| {
        let value = NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str(key))?;
        let hex = value.downcast_ref::<NSString>()?.to_string();
        u32::from_str_radix(&hex, 16).ok()
    };
    ACCENT.with(|cell| {
        *cell.get_or_init(|| {
            Some(Accent {
                light: read("RNPAccentLight")?,
                dark: read("RNPAccentDark")?,
            })
        })
    })
}

pub(crate) fn custom_accent() -> Option<Retained<UIColor>> {
    accent().map(|accent| dynamic(accent.light, accent.dark))
}

pub(crate) fn color(color: Color) -> Retained<UIColor> {
    match color {
        Color::Primary => UIColor::labelColor(),
        Color::Secondary => UIColor::secondaryLabelColor(),
        Color::Tertiary => UIColor::tertiaryLabelColor(),
        Color::Accent => custom_accent().unwrap_or_else(UIColor::tintColor),
        Color::OnAccent => accent().map_or_else(UIColor::whiteColor, |accent| {
            dynamic(contrast(accent.light), contrast(accent.dark))
        }),
        Color::Destructive => UIColor::systemRedColor(),
        Color::Background => UIColor::systemBackgroundColor(),
        Color::Surface => UIColor::secondarySystemBackgroundColor(),
        Color::Custom { light, dark } => dynamic(light, dark),
        _ => UIColor::clearColor(),
    }
}

/// Black or white, whichever reads better on `hex`.
fn contrast(hex: u32) -> u32 {
    let [_, red, green, blue] = hex.to_be_bytes();
    let brightness = u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114;
    if brightness > 150_000 {
        0x000000
    } else {
        0xFF_FF_FF
    }
}

fn rgb(hex: u32) -> Retained<UIColor> {
    let [_, red, green, blue] = hex.to_be_bytes().map(|byte| f64::from(byte) / 255.0);
    UIColor::colorWithRed_green_blue_alpha(red, green, blue, 1.0)
}

fn dynamic(light: u32, dark: u32) -> Retained<UIColor> {
    if light == dark {
        return rgb(light);
    }
    let provider = RcBlock::new(move |traits: NonNull<UITraitCollection>| {
        // SAFETY: UIKit passes a valid trait collection for the duration of the call.
        let style = unsafe { traits.as_ref().userInterfaceStyle() };
        let is_dark = style == UIUserInterfaceStyle::Dark;
        let color = rgb(if is_dark { dark } else { light });
        NonNull::new(Retained::autorelease_ptr(color)).expect("a color is never null")
    });
    // SAFETY: The block returns a valid, autoreleased color.
    unsafe { UIColor::colorWithDynamicProvider(&provider) }
}

fn font_weight(weight: Weight) -> UIFontWeight {
    // SAFETY: These are constants that UIKit sets before the app launches.
    unsafe {
        match weight {
            Weight::Regular => UIFontWeightRegular,
            Weight::Medium => UIFontWeightMedium,
            Weight::Semibold => UIFontWeightSemibold,
            Weight::Bold => UIFontWeightBold,
        }
    }
}

fn text_style(style: TextStyle) -> &'static UIFontTextStyle {
    // SAFETY: These are constants that UIKit sets before the app launches.
    unsafe {
        match style {
            TextStyle::Display => UIFontTextStyleLargeTitle,
            TextStyle::Title => UIFontTextStyleTitle2,
            TextStyle::Headline => UIFontTextStyleHeadline,
            TextStyle::Body => UIFontTextStyleBody,
            TextStyle::Callout => UIFontTextStyleSubheadline,
            TextStyle::Caption => UIFontTextStyleFootnote,
        }
    }
}

/// A font that follows the user's text size setting.
pub(crate) fn font(style: TextStyle, weight: Option<Weight>) -> Retained<UIFont> {
    let style = text_style(style);
    match weight {
        None => UIFont::preferredFontForTextStyle(style),
        Some(weight) => weighted_font(style, weight),
    }
}

pub(crate) fn weighted_font(style: &UIFontTextStyle, weight: Weight) -> Retained<UIFont> {
    let font = UIFont::systemFontOfSize_weight(base_size(style), font_weight(weight));
    UIFontMetrics::metricsForTextStyle(style).scaledFontForFont(&font)
}

pub(crate) fn label_metrics(
    props: &Label,
    name: Option<&NSString>,
    traits: &UITraitCollection,
) -> (Retained<UIFont>, Option<f64>) {
    let metrics = props
        .scale_with
        .map(|style| UIFontMetrics::metricsForTextStyle(text_style(style)));
    let height = props.line_height.map(|points| {
        let value = f64::from(points);
        metrics.as_ref().map_or(value, |metrics| {
            metrics.scaledValueForValue_compatibleWithTraitCollection(value, Some(traits))
        })
    });
    let style = text_style(props.style);
    let size = props.font_size.map(f64::from);
    let base = || size.unwrap_or_else(|| base_size(style));
    let face = name.and_then(|name| UIFont::fontWithName_size(name, base()));
    let font = if size.is_some() || props.weight.is_some() || face.is_some() {
        let font = face.unwrap_or_else(|| {
            UIFont::systemFontOfSize_weight(
                base(),
                font_weight(props.weight.unwrap_or(Weight::Regular)),
            )
        });
        let scaling = if size.is_some() {
            metrics
        } else {
            Some(UIFontMetrics::metricsForTextStyle(style))
        };
        match scaling {
            Some(metrics) => {
                metrics.scaledFontForFont_compatibleWithTraitCollection(&font, Some(traits))
            }
            None => font,
        }
    } else {
        UIFont::preferredFontForTextStyle_compatibleWithTraitCollection(style, Some(traits))
    };
    (font, height)
}

fn base_size(style: &UIFontTextStyle) -> f64 {
    // SAFETY: The category is a constant that UIKit sets before the app launches.
    let normal = unsafe {
        UITraitCollection::traitCollectionWithPreferredContentSizeCategory(
            UIContentSizeCategoryLarge,
        )
    };
    let descriptor =
        UIFontDescriptor::preferredFontDescriptorWithTextStyle_compatibleWithTraitCollection(
            style,
            Some(&normal),
        );
    // SAFETY: Font descriptors for text styles always have a size.
    unsafe { descriptor.pointSize() }
}

pub(crate) fn symbol(icon: Icon) -> Option<Retained<UIImage>> {
    UIImage::systemImageNamed(&NSString::from_str(icon.symbol()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_ui_kit::UIContentSizeCategoryAccessibilityLarge;
    use rust_native_phone_core::{App, Element, Tester, View};

    #[test]
    fn dynamic_type_scales_only_requested_metrics_and_keeps_the_face() {
        let app = Tester::new(App::new(
            (),
            |_, v: &mut View<()>| {
                v.label("Ink")
                    .key("sample")
                    .style(TextStyle::Display)
                    .font_size(19.5)
                    .line_height(26.25);
            },
            |_, _, _| {},
        ));
        let node = app.node("sample").unwrap();
        let Element::Label(mut label) = node.element.clone() else {
            panic!("expected label")
        };
        let name = NSString::from_str("HelveticaNeue-Italic");
        // SAFETY: UIKit defines both size category constants before launch.
        let (normal, large) = unsafe {
            (
                UITraitCollection::traitCollectionWithPreferredContentSizeCategory(
                    UIContentSizeCategoryLarge,
                ),
                UITraitCollection::traitCollectionWithPreferredContentSizeCategory(
                    UIContentSizeCategoryAccessibilityLarge,
                ),
            )
        };
        let measure = |props: &Label, traits: &UITraitCollection| {
            let (font, height) = label_metrics(props, Some(&name), traits);
            // SAFETY: The returned UIFont has a name and a point size.
            unsafe {
                assert_eq!(font.fontName(), name);
                (font.pointSize(), height.unwrap())
            }
        };
        assert_eq!(measure(&label, &normal), (19.5, 26.25));
        assert_eq!(measure(&label, &large), (19.5, 26.25));
        label.scale_with = Some(TextStyle::Body);
        let small = measure(&label, &normal);
        let big = measure(&label, &large);
        assert!(big.0 > small.0 && big.1 > small.1);
        let body = UIFontMetrics::metricsForTextStyle(text_style(TextStyle::Body));
        assert_eq!(
            big.1,
            body.scaledValueForValue_compatibleWithTraitCollection(26.25, Some(&large))
        );
    }
}
