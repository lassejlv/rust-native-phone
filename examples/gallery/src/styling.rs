use rust_native_phone::{
    Appearance, BlurStyle, Color, Commands, Fit, Gradient, Path, Shadow, TextStyle, View, Weight,
};

use crate::state::{Msg, State};

pub fn appearance(s: &mut State, index: usize, commands: &mut Commands<Msg>) {
    let modes = [Appearance::System, Appearance::Light, Appearance::Dark];
    if let Some(&mode) = modes.get(index) {
        s.theme = index;
        commands.appearance(mode);
    }
}

pub fn page(s: &State, v: &mut View<Msg>) {
    let tint = Color::adaptive(0x173959, 0xb5defb);
    v.label("Appearance").weight(Weight::Medium);
    v.picker(
        "Appearance",
        ["System", "Light", "Dark"],
        s.theme,
        Msg::Theme,
    )
    .segmented();
    let panel = v
        .column(|v| {
            v.row(|v| {
                v.image("line-four.png")
                    .tint(tint)
                    .width(32.0)
                    .height(32.0)
                    .accessibility("Line 4");
                v.label("Departure").weight(Weight::Medium).color(tint);
                v.label("09:12")
                    .key("digits")
                    .font("platform-digits.ttf")
                    .letter_spacing(1.0)
                    .style(TextStyle::Display)
                    .color(tint);
            });
            v.drawing(56.0, |d| {
                d.rect(0.03, 0.44, 0.97, 0.56).fill(Color::Background);
                d.path(Path::new(0.03, 0.5).line_to(0.97, 0.5))
                    .stroke(tint, 1.5)
                    .dash(6.0, 4.0);
                d.path(
                    Path::new(0.03, 0.5)
                        .quad_to(0.27, -0.2, 0.5, 0.5)
                        .move_to(0.5, 0.5)
                        .quad_to(0.72, 1.2, 0.97, 0.5),
                )
                .stroke(tint, 2.0);
                for x in [0.03, 0.5, 0.97] {
                    d.circle(x, 0.5, 5.0).fill(tint);
                }
            })
            .key("drawing")
            .accessibility("A curved line connecting three stops");
        })
        .key("departure")
        .padding(16.0)
        .corners([16.0, 4.0, 16.0, 4.0])
        .gradient(Gradient::Horizontal(
            Color::adaptive(0xd9ecff, 0x132b44),
            Color::adaptive(0xe2f8ef, 0x123838),
        ))
        .border(Color::adaptive(0xb7d8ec, 0x255869), 1.0)
        .shadow(Shadow {
            color: Color::rgb(0x091e30),
            opacity: 0.2,
            radius: 5.0,
            offset: [0.0, 3.0],
        });
    if s.blur_panel {
        panel.backdrop_blur(BlurStyle::Regular);
    }
    v.toggle("Blur panel background", s.blur_panel, Msg::PanelBlur);
    v.label("A font and tinted icon from the assets folder.")
        .style(TextStyle::Callout)
        .color(Color::Secondary);
    v.image("mountains.png")
        .key("mountains")
        .fit(Fit::Cover)
        .height(160.0)
        .radius(12.0)
        .opacity(if s.blurred { 0.7 } else { 1.0 })
        .blur(if s.blurred { 8.0 } else { 0.0 })
        .accessibility("Mountains");
    v.rich_label(|text| {
        text.span("Picture: ").weight(Weight::Semibold);
        text.link(
            if s.blurred {
                "Restore"
            } else {
                "Blur and fade"
            },
            Msg::ToggleImageBlur,
        )
        .color(tint);
        text.span(" or ").color(Color::Secondary);
        text.link("follow system appearance", Msg::Theme(0));
        text.span(".");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pages,
        state::{Page, update},
    };
    use rust_native_phone::{App, EffectKind, Element, Tester};

    #[test]
    fn panel_blur_changes_the_backdrop_not_the_contents() {
        let mut app = Tester::new(App::new(State::default(), pages::app, update));
        app.tap(Page::Styling.title());
        let before = app.node("digits").unwrap().clone();
        for enabled in [true, false] {
            app.set_toggle("Blur panel background", enabled);
            let panel = app.node("departure").unwrap();
            let Element::Column(stack) = &panel.element else {
                panic!("expected a panel")
            };
            assert_eq!(
                stack.decoration.as_ref().unwrap().backdrop_blur,
                enabled.then_some(BlurStyle::Regular)
            );
            assert_eq!(*app.node("digits").unwrap(), before);
        }
    }

    #[test]
    fn links_change_the_picture_and_the_appearance_independently() {
        let mut app = Tester::new(App::new(State::default(), pages::app, update));
        app.tap(Page::Styling.title());
        app.pick("Appearance", 2);
        app.tap_link("Blur and fade");
        assert!(app.shows("Picture: Restore or follow system appearance."));
        let image = app.node("mountains").unwrap();
        assert_eq!(image.common.opacity, Some(0.7));
        assert!(matches!(&image.element, Element::Image(props) if props.blur == 8.0));
        drop(image);
        app.tap_link("follow system appearance");
        assert_eq!(
            app.take_effects(),
            [
                EffectKind::Appearance(Appearance::Dark),
                EffectKind::Appearance(Appearance::System),
            ]
        );
        app.tap_link("Restore");
        assert!(
            matches!(&app.node("mountains").unwrap().element, Element::Image(props) if props.blur == 0.0)
        );
    }
}
