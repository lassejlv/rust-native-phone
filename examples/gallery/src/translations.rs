use rust_native_phone::{ButtonStyle, Color, Commands, Confirm, Role, View};

use crate::state::Msg::{self as GalleryMsg, Translations};

pub const FILES: [(&str, &str); 2] = [
    ("en", include_str!("../assets/en.strings")),
    ("da", include_str!("../assets/da.strings")),
];

#[derive(Debug, Default)]
pub struct State {
    name: String,
    points: u32,
}

#[derive(Debug)]
pub enum Msg {
    SelectLanguage(usize),
    Name(String),
    AddPoint,
    ShowScore,
    AskReset,
    ResetScore,
}

pub fn view(s: &State, v: &mut View<GalleryMsg>) {
    let text = v.strings();
    let selection = match (text.follows_device(), text.language()) {
        (true, _) => 0,
        (_, Some("da")) => 2,
        _ => 1,
    };
    v.picker(
        text.get("Language"),
        [text.get("Device"), "English", "Dansk"],
        selection,
        |index| Translations(Msg::SelectLanguage(index)),
    )
    .segmented();
    v.text_field(&s.name, |name| Translations(Msg::Name(name)))
        .placeholder(text.get("Name"));
    v.label(score(s, &text));
    v.button(text.get("Add a point"), Translations(Msg::AddPoint));
    v.button(text.get("Show score"), Translations(Msg::ShowScore))
        .style(ButtonStyle::Tonal);
    v.button(text.get("Reset score"), Translations(Msg::AskReset))
        .destructive()
        .enabled(s.points > 0);
    v.divider();
    v.label(text.get("This sentence has no translation."))
        .color(Color::Secondary);
}

fn score(s: &State, text: &rust_native_phone::Strings) -> String {
    let name = if s.name.is_empty() {
        text.get("Player")
    } else {
        &s.name
    };
    text.format("Score for %@: %d", &[&name, &s.points])
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<GalleryMsg>) {
    let text = commands.strings();
    match msg {
        Msg::SelectLanguage(index) => commands.set_language(match index {
            1 => Some("en"),
            2 => Some("da"),
            _ => None,
        }),
        Msg::Name(name) => s.name = name,
        Msg::AddPoint => s.points += 1,
        Msg::ShowScore => commands.alert(text.get("Score"), score(s, &text)),
        Msg::AskReset => commands.confirm(Confirm::new(text.get("Reset score?")).choice(
            text.get("Reset"),
            Role::Destructive,
            Translations(Msg::ResetScore),
        )),
        Msg::ResetScore => s.points = 0,
    }
}

#[cfg(test)]
mod tests {
    use crate::{pages, state};
    use rust_native_phone::{App, EffectKind, Reply, Tester};

    #[test]
    fn switching_language_keeps_the_name_and_score() {
        let mut app = Tester::new(
            App::new(state::State::default(), pages::app, state::update)
                .translations(super::FILES)
                .unwrap(),
        );
        app.tap("Translations");
        app.type_text("Name", "Liv");
        app.tap("Add a point");
        app.pick("Language", 2);
        assert!(app.shows("Point til Liv: 1"));
        assert!(app.shows("This sentence has no translation."));
        app.tap("Vis point");
        app.tap("Nulstil point");
        assert!(matches!(app.take_effects().as_slice(),
            [EffectKind::Dialog(alert), EffectKind::Dialog(question)]
            if alert.cancel == "Okay" && question.cancel == "Annuller"));
        app.tap("Nulstil point");
        app.reply(Reply::Index(0));
        assert!(app.shows("Point til Liv: 0"));
    }
}
