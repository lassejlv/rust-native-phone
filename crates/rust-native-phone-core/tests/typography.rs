//! Label metrics in the headless tree.

use rust_native_phone_core::{App, Element, Tester, TextStyle, View, Weight};

#[test]
fn sizes_are_independent_and_invalid_values_restore_native_defaults() {
    let app = Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.number(7).key("size").font_size(16.5).line_height(0.0);
            v.label("Only height")
                .key("height")
                .line_height(27.125)
                .font_size(-1.0);
            v.label("Native")
                .key("native")
                .font_size(16.0)
                .font_size(f32::NAN)
                .line_height(22.0)
                .line_height(f32::INFINITY)
                .letter_spacing(f32::NEG_INFINITY);
        },
        |_, _, _| {},
    ));
    for (key, size, height) in [
        ("size", Some(16.5), None),
        ("height", None, Some(27.125)),
        ("native", None, None),
    ] {
        let node = app.node(key).unwrap();
        let Element::Label(label) = &node.element else {
            panic!("expected label")
        };
        assert_eq!(label.font_size, size);
        assert_eq!(label.line_height, height);
        assert_eq!(label.letter_spacing, None);
    }
}

#[test]
fn a_label_can_switch_between_fixed_scaled_and_native_metrics() {
    let mut app = Tester::new(App::new(
        0,
        |mode: &u8, v: &mut View<u8>| {
            let label = v
                .label("Lærk\nBøg")
                .key("sample")
                .style(TextStyle::Headline)
                .weight(Weight::Medium)
                .font("wood.otf")
                .letter_spacing(-0.375);
            if *mode != 2 {
                let label = label.font_size(18.25).line_height(23.75);
                if *mode == 1 {
                    label.scale_with(TextStyle::Body);
                }
            }
            v.button("Scale", 1);
            v.button("Reset", 2);
        },
        |mode, next, _| *mode = next,
    ));
    for (action, size, height, scale) in [
        (None, Some(18.25), Some(23.75), None),
        (
            Some("Scale"),
            Some(18.25),
            Some(23.75),
            Some(TextStyle::Body),
        ),
        (Some("Reset"), None, None, None),
    ] {
        if let Some(title) = action {
            app.tap(title);
        }
        let node = app.node("sample").unwrap();
        let Element::Label(label) = &node.element else {
            panic!("expected label")
        };
        assert_eq!(label.font_size, size);
        assert_eq!(label.line_height, height);
        assert_eq!(label.scale_with, scale);
        assert_eq!(label.style, TextStyle::Headline);
        assert_eq!(label.weight, Some(Weight::Medium));
        assert_eq!(label.font.as_deref(), Some("wood.otf"));
        assert_eq!(label.letter_spacing, Some(-0.375));
        assert_eq!(node.common.height, None);
    }
}
