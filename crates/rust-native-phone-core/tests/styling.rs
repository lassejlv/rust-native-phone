//! Native styling as seen by the headless tester and Android's wire format.

use rust_native_phone_core::{
    App, BlurStyle, Color, Element, Gradient, Path, Segment, Shadow, Tester, TextStyle, View,
    Weight,
};

fn render(enabled: &bool, v: &mut View<bool>) {
    let stack = v
        .column(|v| {
            let label = v.label("12:15").key("time").style(TextStyle::Title);
            if *enabled {
                label
                    .font("digits.otf")
                    .letter_spacing(-0.5)
                    .strikethrough(true);
            }
            let icon = v.image("icon.png").key("icon");
            if *enabled {
                icon.tint(Color::adaptive(0xff0000, 0xffffff))
                    .opacity(0.45)
                    .blur(3.0);
            }
        })
        .key("card");
    if *enabled {
        stack
            .gradient(Gradient::Vertical(Color::Accent, Color::Background))
            .backdrop_blur(BlurStyle::Thin)
            .corners([4.0, 8.0, 12.0, 16.0])
            .border(Color::Secondary, 1.0)
            .shadow(Shadow {
                color: Color::Primary,
                opacity: 0.12,
                radius: 8.0,
                offset: [1.0, 2.0],
            });
    }
    v.rich_label(|text| {
        text.span("🔆 ").style(TextStyle::Caption);
        text.link("På", true).weight(Weight::Medium);
        text.span(" / ").color(Color::Secondary);
        text.link("Av", false);
    })
    .key("modes");
    v.drawing(24.0, |d| {
        d.path(
            Path::new(0.0, 0.5)
                .quad_to(0.5, 0.0, 1.0, 0.5)
                .line_to(0.5, 1.0)
                .close(),
        )
        .stroke(Color::Accent, 2.0)
        .dash(5.0, 4.0);
        d.circle(0.5, 0.5, 3.0).fill(Color::Primary);
        d.rect(0.1, 0.2, 0.3, 0.4)
            .stroke(Color::Tertiary, 1.0)
            .dash(0.0, 4.0);
    })
    .key("plot");
}

fn launch() -> Tester<bool, bool> {
    Tester::new(App::new(false, render, |state, value, _| *state = value))
}

#[test]
fn inline_links_change_and_reset_a_styled_surface() {
    let mut app = launch();
    assert!(app.shows("🔆 På / Av"));
    assert!(app.shows("På"));
    assert!(app.node("missing").is_none());
    let before = app.node("card").unwrap().clone();
    app.tap_link("På");
    {
        let card = app.node("card").unwrap();
        let Element::Column(stack) = &card.element else {
            panic!("expected column")
        };
        let decoration = stack.decoration.as_ref().unwrap();
        assert_eq!(decoration.corners, Some([4.0, 8.0, 12.0, 16.0]));
        assert_eq!(
            decoration.gradient,
            Some(Gradient::Vertical(Color::Accent, Color::Background))
        );
        assert_eq!(decoration.border, Some((Color::Secondary, 1.0)));
        assert_eq!(decoration.shadow.unwrap().offset, [1.0, 2.0]);
        assert_eq!(decoration.backdrop_blur, Some(BlurStyle::Thin));
        let time = app.node("time").unwrap();
        let Element::Label(label) = &time.element else {
            panic!("expected label")
        };
        assert_eq!(label.font.as_deref(), Some("digits.otf"));
        assert_eq!(label.style, TextStyle::Title);
        assert_eq!(label.letter_spacing, Some(-0.5));
        assert!(label.strikethrough);
        let picture = app.node("icon").unwrap();
        let Element::Image(image) = &picture.element else {
            panic!("expected image")
        };
        assert_eq!(image.tint, Some(Color::adaptive(0xff0000, 0xffffff)));
        assert_eq!(image.blur, 3.0);
        assert_eq!(picture.common.opacity, Some(0.45));
    }
    app.tap_link("Av");
    assert_eq!(*app.node("card").unwrap(), before);
    assert_eq!(app.node("icon").unwrap().common.opacity, None);
    assert!(matches!(&app.node("time").unwrap().element,
        Element::Label(label) if label.font.is_none() && label.letter_spacing.is_none()));
}

#[test]
fn shapes_keep_order_and_invalid_dash_lengths_make_a_solid_stroke() {
    let app = launch();
    let node = app.node("plot").unwrap();
    let Element::Drawing(drawing) = &node.element else {
        panic!("expected drawing")
    };
    assert_eq!(node.common.height, Some(24.0));
    let shapes = &drawing.shapes;
    assert_eq!(shapes[0].path.segments().last(), Some(&Segment::Close));
    assert_eq!(shapes[0].dash, Some([5.0, 4.0]));
    assert_eq!(shapes[1].path.segments(), &[Segment::Circle(0.5, 0.5, 3.0)]);
    assert_eq!(shapes[1].fill, Some(Color::Primary));
    assert_eq!(shapes[2].stroke, Some((Color::Tertiary, 1.0)));
    assert_eq!(shapes[2].dash, None);
}

#[cfg(all(feature = "json", feature = "serde"))]
#[test]
fn android_receives_paths_colors_and_link_positions_in_the_expected_shape() {
    use serde_json::json;
    let mut app = launch();
    app.tap_link("På");
    let serialized = |key| serde_json::to_value(&app.node(key).unwrap().element).unwrap();
    let label = serialized("modes");
    assert_eq!(label["kind"], "rich_label");
    assert_eq!(label["spans"][1]["link"], 0);
    assert_eq!(label["spans"][1]["weight"], "medium");
    assert_eq!(label["spans"][3]["link"], 1);
    assert_eq!(label["spans"][0]["style"], "caption");
    assert_eq!(serialized("icon")["tint"], "#ff0000/#ffffff");
    assert_eq!(serialized("card")["decoration"]["backdrop_blur"], "thin");
    assert_eq!(
        serialized("card")["decoration"]["gradient"],
        json!({"vertical": ["accent", "background"]})
    );
    let drawing = serialized("plot");
    let shape = &drawing["shapes"][0];
    assert_eq!(shape["path"][1], json!({"quad": [0.5, 0.0, 1.0, 0.5]}));
    assert_eq!(shape["path"][3], "close");
    assert_eq!(shape["dash"], json!([5.0, 4.0]));
}
