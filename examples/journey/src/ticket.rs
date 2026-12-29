use rust_native_phone::{
    Appearance, BlurStyle, Color, Commands, Fit, Gradient, Path, Rows, Shadow, TextAlign,
    TextStyle, View, Weight,
};

use crate::{Msg, Page};

const PAPER: Color = Color::rgb(0xf7fffb);
const MINT: Color = Color::rgb(0xa6f7df);

#[derive(Default)]
pub(super) struct State {
    revealed: bool,
    appearance: usize,
}

pub(super) enum Action {
    ToggleCode,
    ChooseAppearance(usize),
}

pub(super) fn update(s: &mut State, action: Action, commands: &mut Commands<Msg>) {
    match action {
        Action::ToggleCode => s.revealed = !s.revealed,
        Action::ChooseAppearance(index) => {
            let modes = [Appearance::System, Appearance::Light, Appearance::Dark];
            if let Some(&mode) = modes.get(index) {
                s.appearance = index;
                commands.appearance(mode);
            }
        }
    }
}

pub(super) fn entry(rows: &mut Rows<Msg>) {
    rows.row("ticket", |v| {
        v.image("line-four.png")
            .width(24.0)
            .height(24.0)
            .tint(Color::Accent);
        v.label(v.strings().get("Sample ticket"));
    })
    .chevron()
    .on_tap(Msg::Open(Page::Ticket));
}

pub(super) fn view(s: &State, v: &mut View<Msg>) {
    v.scroll(|v| {
        v.column(|v| {
            v.column(|v| {
                v.row(|v| {
                    v.image("line-four.png")
                        .width(32.0)
                        .height(32.0)
                        .tint(MINT)
                        .accessibility("Line 4");
                    v.label("Single journey")
                        .color(PAPER)
                        .weight(Weight::Medium);
                    v.label("1 adult").color(MINT).style(TextStyle::Callout);
                });
                route(v);
                v.drawing(8.0, |d| {
                    d.path(Path::new(0.0, 0.5).line_to(1.0, 0.5))
                        .stroke(PAPER, 1.0)
                        .dash(4.0, 5.0);
                })
                .opacity(0.5);
                v.image("sample-strip.png")
                    .key("ticket-strip")
                    .fit(Fit::Cover)
                    .height(50.0)
                    .tint(PAPER)
                    .blur(if s.revealed { 0.0 } else { 5.0 })
                    .accessibility(if s.revealed {
                        "Sample code"
                    } else {
                        "Code hidden"
                    });
                v.label("Not valid for travel")
                    .align(TextAlign::Center)
                    .style(TextStyle::Caption)
                    .color(PAPER)
                    .opacity(0.8);
            })
            .padding(22.0)
            .spacing(20.0);
            v.column(|v| {
                v.rich_label(|text| {
                    text.link(
                        if s.revealed { "Hide code" } else { "Show code" },
                        Msg::Ticket(Action::ToggleCode),
                    )
                    .weight(Weight::Medium);
                    text.span(" or ").color(Color::Secondary);
                    text.link("view all stops", Msg::Open(Page::Trip));
                    text.span(" on line 4.").color(Color::Secondary);
                });
            })
            .key("ticket-actions")
            .padding_xy(22.0, 16.0)
            .corners([0.0, 0.0, 10.0, 10.0])
            .backdrop_blur(BlurStyle::Thick);
        })
        .key("ticket-face")
        .spacing(0.0)
        .gradient(Gradient::Diagonal(
            Color::rgb(0x11585b),
            Color::rgb(0x102a39),
        ))
        .corners([22.0, 22.0, 10.0, 10.0])
        .border(Color::adaptive(0x246564, 0x457271), 0.75)
        .shadow(Shadow {
            color: Color::rgb(0x001923),
            opacity: 0.22,
            radius: 9.0,
            offset: [0.0, 5.0],
        });
        v.column(|v| {
            v.label("Appearance").weight(Weight::Medium);
            v.picker(
                "Appearance",
                ["System", "Light", "Dark"],
                s.appearance,
                |index| Msg::Ticket(Action::ChooseAppearance(index)),
            )
            .segmented();
        });
    })
    .padding(20.0)
    .spacing(24.0);
}

fn route(v: &mut View<Msg>) {
    v.column(|v| {
        v.row(|v| {
            for (time, align) in [("09:12", TextAlign::Start), ("09:38", TextAlign::End)] {
                v.label(time)
                    .style(TextStyle::Display)
                    .font("platform-digits.ttf")
                    .letter_spacing(0.8)
                    .align(align)
                    .color(PAPER);
            }
        });
        v.drawing(36.0, |d| {
            d.path(
                Path::new(0.035, 0.65)
                    .line_to(0.33, 0.65)
                    .quad_to(0.42, 0.65, 0.46, 0.4)
                    .quad_to(0.5, 0.2, 0.59, 0.2)
                    .line_to(0.965, 0.2),
            )
            .stroke(MINT, 3.0);
            for (x, y) in [(0.035, 0.65), (0.965, 0.2)] {
                d.circle(x, y, 5.0).fill(PAPER).stroke(MINT, 2.0);
            }
            d.rect(0.447, 0.3, 0.473, 0.5).fill(PAPER);
        })
        .accessibility("One intermediate stop");
        v.row(|v| {
            v.label("Central Station")
                .weight(Weight::Medium)
                .color(PAPER);
            v.label("Harbour").weight(Weight::Medium).color(PAPER);
        });
        v.label("26 min via Museum Square")
            .style(TextStyle::Callout)
            .color(MINT);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{EffectKind, Element, Tester};

    #[test]
    fn links_stay_on_the_material_when_the_code_changes() {
        let mut app = Tester::new(crate::app());
        app.tap("ticket");
        app.tap_link("Show code");
        assert!(matches!(&app.node("ticket-actions").unwrap().element,
            Element::Column(stack) if stack.decoration.as_ref().and_then(|d| d.backdrop_blur) == Some(BlurStyle::Thick)));
        assert!(app.shows("Hide code"));
    }

    #[test]
    fn the_sample_code_can_be_revealed_and_hidden() {
        let mut app = Tester::new(crate::app());
        app.tap("ticket");
        assert!(app.shows("09:12"));
        for (link, radius) in [("Show code", 5.0), ("Hide code", 0.0)] {
            assert!(matches!(&app.node("ticket-strip").unwrap().element,
                Element::Image(image) if image.blur == radius && image.tint == Some(PAPER)));
            app.tap_link(link);
        }
        assert!(app.shows("Show code"));
        app.tap_link("view all stops");
        assert!(app.shows("09:24"));
    }

    #[test]
    fn appearance_can_return_to_the_system() {
        let mut app = Tester::new(crate::app());
        assert_eq!(
            app.take_effects(),
            [EffectKind::RegisterPush { at_launch: true }]
        );
        app.tap("ticket");
        for (index, mode) in [
            (2, Appearance::Dark),
            (1, Appearance::Light),
            (0, Appearance::System),
        ] {
            app.pick("Appearance", index);
            assert_eq!(app.take_effects(), [EffectKind::Appearance(mode)]);
        }
    }
}
