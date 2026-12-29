//! The Android label contract, including the absence of overrides on reused views.

use rust_native_phone_core::{App, Tester, TextStyle, View};

#[test]
fn label_sizes_reach_android_only_when_requested() {
    let app = Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.label("Natural").key("natural");
            v.label("Fixed")
                .key("fixed")
                .font_size(15.75)
                .line_height(20.5);
            v.label("Scaled")
                .key("scaled")
                .scale_with(TextStyle::Callout)
                .font("ink.ttf")
                .font_size(17.25)
                .line_height(22.125)
                .letter_spacing(-0.25);
        },
        |_, _, _| {},
    ));
    let serialized = |key| serde_json::to_value(&app.node(key).unwrap().element).unwrap();
    let native = serialized("natural");
    assert!(native.get("font_size").is_none());
    assert!(native.get("line_height").is_none());
    let fixed = serialized("fixed");
    assert_eq!(fixed["font_size"], 15.75);
    assert_eq!(fixed["line_height"], 20.5);
    assert!(fixed.get("scale_with").is_none());
    let scaled = serialized("scaled");
    assert_eq!(scaled["style"], "body");
    assert_eq!(scaled["scale_with"], "callout");
    assert_eq!(scaled["font_size"], 17.25);
    assert_eq!(scaled["line_height"], 22.125);
    assert_eq!(scaled["font"], "ink.ttf");
    assert_eq!(scaled["letter_spacing"], -0.25);
}
