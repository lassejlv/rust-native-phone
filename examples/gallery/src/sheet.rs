use rust_native_phone::{
    Align, ButtonStyle, Color, Icon, Shadow, TextStyle, View, Weight, platform,
};

use crate::state::Msg;

const INKS: [(&str, u32); 12] = [
    ("Pine", 0x154a42),
    ("Clay", 0x903f29),
    ("Plum", 0x672d4c),
    ("Fjord", 0x164668),
    ("Bark", 0x473229),
    ("Moss", 0x435322),
    ("Night", 0x15171a),
    ("Brick", 0x822a29),
    ("Lagoon", 0x005861),
    ("Walnut", 0x67441e),
    ("Slate", 0x454958),
    ("Iris", 0x473865),
];

#[derive(Debug, Default)]
pub struct State {
    ink: usize,
    height: usize,
}

#[derive(Debug)]
pub enum Message {
    Select(usize),
    Resize(usize),
}

impl State {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Select(ink) => self.ink = ink,
            Message::Resize(height) => self.height = height,
        }
    }

    pub fn view(&self, v: &mut View<Msg>) {
        use Message::{Resize, Select};
        let text = v.strings();
        let (name, ink) = INKS[self.ink];
        let (status, action) = if self.height == 0 {
            ("Collapsed", "Expand samples")
        } else {
            ("Expanded", "Collapse samples")
        };
        v.layers(|v| {
            v.column(|_| {}).background(Color::rgb(ink));
            v.column(|v| {
                v.spacer();
                v.label(name)
                    .style(TextStyle::Title)
                    .weight(Weight::Medium)
                    .color(Color::rgb(0xffffff));
                v.spacer();
            })
            .align(Align::Center)
            .above_sheet()
            .key("sample");
            v.row(|v| {
                v.button(
                    text.get("Next ink"),
                    Msg::Swatches(Select((self.ink + 1) % INKS.len())),
                )
                .style(platform! {
                    ios => ButtonStyle::Glass,
                    android => ButtonStyle::Tonal,
                });
            })
            .padding(16.0)
            .layer(Align::End, Align::End)
            .above_sheet()
            .key("next-ink");
            v.drag_sheet(
                [184, 412],
                self.height,
                |i| Msg::Swatches(Resize(i)),
                |v| {
                    v.column(|v| {
                        v.label(text.get("Ink samples"))
                            .style(TextStyle::Headline)
                            .weight(Weight::Medium);
                        for (index, &(title, hex)) in INKS.iter().enumerate() {
                            v.row(|v| {
                                v.column(|_| {})
                                    .width(26.0)
                                    .height(26.0)
                                    .radius(13.0)
                                    .background(Color::rgb(hex));
                                v.label(title);
                                v.spacer();
                                if index == self.ink {
                                    v.icon(Icon::CircleCheck);
                                }
                            })
                            .height(48.0)
                            .spacing(12.0)
                            .accessibility(title)
                            .accessibility_selected(index == self.ink)
                            .on_tap(Msg::Swatches(Select(index)));
                        }
                    })
                    .spacing(4.0)
                    .padding_xy(20.0, 8.0);
                },
            )
            .top_radius(22.0)
            .background(Color::Background)
            .shadow(Shadow {
                color: Color::rgb(0),
                opacity: 0.18,
                radius: 12.0,
                offset: [0.0, -3.0],
            })
            .header_height(30.0)
            .grip(46.0, 5.0)
            .scroll_to_top_on_change(true)
            .accessibility(text.get("Ink samples"))
            .accessibility_value(text.get(status))
            .accessibility_actions([(text.get(action), Msg::Swatches(Resize(1 - self.height)))])
            .key("inks");
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{pages, state, translations};
    use rust_native_phone::{App, Tester};

    #[test]
    fn the_handle_uses_the_current_language_and_keeps_the_preview_interactive() {
        let app = App::new(state::State::default(), pages::app, state::update)
            .translations(translations::FILES)
            .unwrap();
        let mut app = Tester::with_device_language(app, "da-DK");
        app.tap(state::Page::LinkedSheet.title());
        assert!(app.node("sample").unwrap().common.above_sheet);
        assert!(app.node("next-ink").unwrap().common.above_sheet);
        app.accessibility_action("Farveprøver", "Udvid farveprøver");
        assert_eq!(
            app.semantics("inks").unwrap().actions,
            ["Fold farveprøver sammen"]
        );
        app.tap("Næste farve");
        assert_eq!(app.state().sheet_demo.ink, 1);
        app.set_device_language("en");
        app.accessibility_action("inks", "Collapse samples");
        assert_eq!(app.state().sheet_demo.height, 0);
        app.tap_sheet_handle("inks");
        app.tap("Iris");
        assert_eq!(app.state().sheet_demo.ink, 11);
        assert_eq!(app.state().sheet_demo.height, 1);
        app.drag_sheet("inks", 0);
        assert_eq!(
            app.semantics("inks").unwrap().value.as_deref(),
            Some("Collapsed")
        );
    }
}
