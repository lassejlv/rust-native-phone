use rust_native_phone::{Color, TextStyle, View, Weight};

use crate::state::Msg;

pub fn samples(v: &mut View<Msg>) {
    v.divider();
    v.label("Fixed size")
        .style(TextStyle::Callout)
        .color(Color::Secondary);
    v.label("08:45")
        .key("fixed-type")
        .font("platform-digits.ttf")
        .font_size(28.0)
        .line_height(36.5)
        .letter_spacing(-0.5);
    v.label("Follows text size")
        .style(TextStyle::Callout)
        .color(Color::Secondary);
    v.label("Birch and beech\nBirk og bøg")
        .key("scalable-type")
        .weight(Weight::Medium)
        .font_size(19.5)
        .line_height(26.25)
        .letter_spacing(-0.25)
        .scale_with(TextStyle::Body);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pages,
        state::{Page, State, update},
    };
    use rust_native_phone::{App, Element, Tester};

    #[test]
    fn text_page_shows_a_fixed_asset_and_a_scalable_multiline_sample() {
        let mut app = Tester::new(App::new(State::default(), pages::app, update));
        app.tap(Page::Text.title());
        let fixed = app.node("fixed-type").unwrap();
        let scalable = app.node("scalable-type").unwrap();
        assert!(matches!(&fixed.element, Element::Label(label)
            if label.scale_with.is_none() && label.font.as_deref() == Some("platform-digits.ttf")
                && label.font_size == Some(28.0)));
        assert!(matches!(&scalable.element, Element::Label(label)
            if label.scale_with == Some(TextStyle::Body) && label.text.contains('\n')
                && label.line_height == Some(26.25)));
    }
}
