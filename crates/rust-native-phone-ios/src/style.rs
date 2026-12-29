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
use rust_native_phone_core::{Color, Icon, TextStyle, Weight};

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

pub(crate) fn asset_font(style: TextStyle, name: &NSString) -> Option<Retained<UIFont>> {
    let style = text_style(style);
    let font = UIFont::fontWithName_size(name, base_size(style))?;
    Some(UIFontMetrics::metricsForTextStyle(style).scaledFontForFont(&font))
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
