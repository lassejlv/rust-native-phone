//! A journey planner with a sample timetable that works offline.

mod route_details;

use rust_native_phone::{App, Color, Commands, Icon, TextStyle, View, Weight};

#[derive(Default)]
struct State {
    page: Option<Page>,
    route_details: route_details::State,
}

#[derive(Clone, Copy)]
enum Page {
    Trip,
    RouteDetails,
}

enum Msg {
    Open(Page),
    Back,
    RouteDetails(route_details::Message),
}

fn view(s: &State, v: &mut View<Msg>) {
    v.navigation(Msg::Back, |nav| {
        nav.screen("Journey", home).large_title();
        match s.page {
            Some(Page::Trip) => {
                nav.screen("Trip details", trip);
            }
            Some(Page::RouteDetails) => {
                nav.screen("Route details", |v| {
                    route_details::view(&s.route_details, v)
                });
            }
            None => {}
        }
    });
}

fn home(v: &mut View<Msg>) {
    v.list(|list| {
        list.section("Next departure", |rows| {
            rows.row("trip", |v| {
                v.column(|v| {
                    v.label("Central Station to Harbour")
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
        list.section("Plan your trip", |rows| {
            rows.row("route-details", |v| {
                v.icon(Icon::Location);
                v.label("Route details");
            })
            .chevron()
            .on_tap(Msg::Open(Page::RouteDetails));
            rows.row("schedule", |v| {
                v.icon(Icon::Clock);
                v.label("View timetable");
            })
            .chevron()
            .on_tap(Msg::Open(Page::Trip));
        });
    });
}

fn trip(v: &mut View<Msg>) {
    v.list(|list| {
        list.section("Line 4 · Harbour", |rows| {
            for (time, stop) in [
                ("09:12", "Central Station"),
                ("09:24", "Museum Square"),
                ("09:38", "Harbour"),
            ] {
                rows.row(stop, |v| {
                    v.label(time).weight(Weight::Medium);
                    v.label(stop);
                });
            }
        });
    });
}

fn update(s: &mut State, msg: Msg, _commands: &mut Commands<Msg>) {
    match msg {
        Msg::Open(page) => s.page = Some(page),
        Msg::Back => s.page = None,
        Msg::RouteDetails(message) => s.route_details.update(message),
    }
}

fn app() -> App<State, Msg> {
    App::new(State::default(), view, update)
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
