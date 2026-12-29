use rust_native_phone::{ButtonStyle, Color, Commands, Confirm, Role, View, Weight};

use crate::{Msg::Language, STOPS};

pub const FILES: [(&str, &str); 2] = [
    ("en", include_str!("../assets/en.strings")),
    ("da", include_str!("../assets/da.strings")),
];

#[derive(Default)]
pub struct State {
    destination: usize,
}

pub enum Msg {
    SelectLanguage(usize),
    SelectDestination(usize),
    ShowRequest,
    ChooseShare,
    ShareTimetable,
    ShareStop,
}

pub fn view(s: &State, v: &mut View<crate::Msg>) {
    let text = v.strings();
    let selection = match (text.follows_device(), text.language()) {
        (true, _) => 0,
        (_, Some("da")) => 2,
        _ => 1,
    };
    v.scroll(|v| {
        v.picker(
            text.get("Language"),
            [text.get("Device"), "English", "Dansk"],
            selection,
            |index| Language(Msg::SelectLanguage(index)),
        )
        .segmented();
        v.column(|v| {
            v.label(text.format("Line %d to %@", &[&4, &text.get("Harbour")]))
                .weight(Weight::Medium);
            v.label("09:12 – 09:38 · 26 min").color(Color::Secondary);
        })
        .spacing(4.0);
        v.picker(
            text.get("Get off at"),
            STOPS[1..].iter().map(|(_, stop)| text.get(stop)),
            s.destination,
            |index| Language(Msg::SelectDestination(index)),
        );
        v.button(text.get("Show stop request"), Language(Msg::ShowRequest));
        v.button(text.get("Share trip"), Language(Msg::ChooseShare))
            .style(ButtonStyle::Tonal);
    })
    .padding(16.0)
    .spacing(16.0);
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<crate::Msg>) {
    let text = commands.strings();
    let (time, stop) = STOPS[s.destination + 1];
    let stop = text.get(stop);
    match msg {
        Msg::SelectLanguage(index) => commands.set_language(match index {
            1 => Some("en"),
            2 => Some("da"),
            _ => None,
        }),
        Msg::SelectDestination(index) => {
            if index < STOPS.len() - 1 {
                s.destination = index;
            }
        }
        Msg::ShowRequest => commands.alert(
            text.get("Stop request"),
            text.format("Please tell me when we reach %@.", &[&stop]),
        ),
        Msg::ChooseShare => commands.confirm(
            Confirm::new(text.get("What would you like to share?"))
                .choice(
                    text.get("Timetable"),
                    Role::Normal,
                    Language(Msg::ShareTimetable),
                )
                .choice(
                    format!("{time} · {stop}"),
                    Role::Normal,
                    Language(Msg::ShareStop),
                ),
        ),
        Msg::ShareTimetable => commands.share(
            STOPS
                .map(|(time, name)| format!("{time} · {}", text.get(name)))
                .join("\n"),
        ),
        Msg::ShareStop => commands.share(format!("{time} · {stop}")),
    }
}

#[cfg(test)]
mod tests {
    use rust_native_phone::{EffectKind, Reply, Tester};

    #[test]
    fn the_trip_and_destination_survive_language_changes() {
        let mut app = Tester::with_device_language(crate::app(), "da-DK");
        assert_eq!(
            app.take_effects(),
            [EffectKind::RegisterPush { at_launch: true }]
        );
        app.tap("Sprog");
        app.pick("Stå af ved", 1);
        app.pick("Sprog", 1);
        assert!(app.shows("Line 4 to Harbour"));
        app.tap("Show stop request");
        assert!(
            matches!(app.take_effects().as_slice(), [EffectKind::Dialog(d)]
            if d.message == "Please tell me when we reach Harbour." && d.cancel == "OK")
        );
        app.pick("Language", 0);
        assert!(app.shows("Linje 4 til Havnen"));
        app.tap("Del rejse");
        app.reply(Reply::Index(1));
        assert_eq!(
            app.take_effects(),
            [EffectKind::Share("09:38 · Havnen".into())]
        );
        app.go_back();
        app.tap("Se køreplan");
        assert!(app.shows("Museumspladsen"));
    }
}
