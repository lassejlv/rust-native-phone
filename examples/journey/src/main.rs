//! A journey planner with a sample timetable that works offline.

mod language;

use rust_native_phone::{App, Color, Commands, Icon, TextStyle, View, Weight};

#[derive(Default)]
struct State {
    page: Option<Page>,
    language: language::State,
}

#[derive(Clone, Copy)]
enum Page {
    Trip,
    Language,
}

enum Msg {
    Open(Page),
    Back,
    Language(language::Msg),
}

fn view(s: &State, v: &mut View<Msg>) {
    let text = v.strings();
    v.navigation(Msg::Back, |nav| {
        nav.screen(text.get("Journey"), home).large_title();
        match s.page {
            Some(Page::Trip) => {
                nav.screen(text.get("Trip details"), trip);
            }
            Some(Page::Language) => {
                nav.screen(text.get("Language"), |v| language::view(&s.language, v));
            }
            None => {}
        }
    });
}

fn home(v: &mut View<Msg>) {
    let text = v.strings();
    v.list(|list| {
        list.section(text.get("Next departure"), |rows| {
            rows.row("trip", |v| {
                v.column(|v| {
                    v.label(text.get("Central Station to Harbour"))
                        .weight(Weight::Semibold);
                    v.label("09:12 – 09:38 · 26 min")
                        .color(Color::Secondary)
                        .style(TextStyle::Callout);
                })
                .spacing(4.0);
            })
            .chevron()
            .on_tap(Msg::Open(Page::Trip));
        });
        list.section(text.get("Plan your trip"), |rows| {
            rows.row("schedule", |v| {
                v.icon(Icon::Clock);
                v.label(text.get("View timetable"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Trip));
            rows.row("language", |v| {
                v.icon(Icon::Globe);
                v.label(text.get("Language"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Language));
        });
    });
}

fn trip(v: &mut View<Msg>) {
    let text = v.strings();
    v.list(|list| {
        list.section(text.get("Line 4 · Harbour"), |rows| {
            for (time, stop) in STOPS {
                rows.row(stop, |v| {
                    v.label(time).weight(Weight::Medium);
                    v.label(text.get(stop));
                });
            }
        });
    });
}

const STOPS: [(&str, &str); 3] = [
    ("09:12", "Central Station"),
    ("09:24", "Museum Square"),
    ("09:38", "Harbour"),
];

fn update(s: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Open(page) => s.page = Some(page),
        Msg::Back => s.page = None,
        Msg::Language(msg) => language::update(&mut s.language, msg, commands),
    }
}

fn app() -> App<State, Msg> {
    App::new(State::default(), view, update)
        .translations(language::FILES)
        .expect("Journey ships valid translations")
}

fn main() {
    rust_native_phone::run(app());
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::Tester;

    #[test]
    fn a_departure_opens_its_timetable() {
        let mut app = Tester::new(app());
        app.tap("trip");
        assert!(app.shows("Museum Square"));
        app.go_back();
        assert!(!app.shows("Museum Square"));
    }
}
