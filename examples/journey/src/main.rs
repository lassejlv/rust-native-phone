//! A journey planner with a sample timetable that works offline.

mod account;
mod alerts;
mod departure_updates;
mod language;
mod live_updates;
mod route_details;
mod route_map;
mod tracking;
mod trip_search;

use rust_native_phone::{App, Color, Commands, Icon, TextStyle, View, Weight};

mod ticket;

#[derive(Default)]
struct State {
    page: Option<Page>,
    alerts: alerts::Settings,
    tracking: tracking::State,
    route_details: route_details::State,
    route_map: route_map::State,
    ticket: ticket::State,
    departures: departure_updates::Departures,
    trip_search: trip_search::Search,
    live_updates: live_updates::State,
    account: account::Account,
    language: language::State,
}

#[derive(Clone, Copy)]
enum Page {
    Account,
    Trip,
    Alerts,
    Tracking,
    RouteDetails,
    RouteMap,
    Ticket,
    DepartureUpdates,
    TripSearch,
    LiveUpdates,
    Language,
}

enum Msg {
    Account(account::Action),
    TripSearch(trip_search::Edit),
    Departures(departure_updates::Msg),
    Open(Page),
    Back,
    Alerts(alerts::Msg),
    Tracking(tracking::Action),
    RouteDetails(route_details::Message),
    RouteMap(route_map::Msg),
    Ticket(ticket::Action),
    LiveUpdates(live_updates::Msg),
    Language(language::Msg),
}

fn view(s: &State, v: &mut View<Msg>) {
    let text = v.strings();
    v.navigation(Msg::Back, |nav| {
        nav.screen(text.get("Journey"), home).large_title();
        match s.page {
            Some(Page::TripSearch) => trip_search::screen(&s.trip_search, nav),
            Some(Page::Trip) => {
                nav.screen(text.get("Trip details"), trip);
            }
            Some(Page::Language) => {
                nav.screen(text.get("Language"), |v| language::view(&s.language, v));
            }
            Some(Page::Alerts) => {
                nav.screen(text.get("Trip alerts"), |v| alerts::view(&s.alerts, v));
            }
            Some(Page::Tracking) => {
                nav.screen(text.get("Track trip"), |v| tracking::view(&s.tracking, v));
            }
            Some(Page::RouteDetails) => {
                nav.screen(text.get("Route details"), |v| {
                    route_details::view(&s.route_details, v)
                });
            }
            Some(Page::RouteMap) => {
                nav.screen(text.get("Route map"), |v| route_map::view(&s.route_map, v));
            }
            Some(Page::Ticket) => {
                nav.screen(text.get("Sample ticket"), |v| ticket::view(&s.ticket, v));
            }
            Some(Page::DepartureUpdates) => {
                nav.screen(text.get("Departure updates"), |v| {
                    departure_updates::view(&s.departures, v)
                });
            }
            Some(Page::LiveUpdates) => {
                nav.screen(text.get("Live updates"), |v| s.live_updates.view(v));
            }
            Some(Page::Account) => {
                nav.screen(text.get("Account"), |v| account::view(&s.account, v));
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
            rows.row("track", |v| {
                v.icon(Icon::Bell);
                v.label(text.get("Track trip"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Tracking));
            rows.row("route-map", |v| {
                v.icon(Icon::Location);
                v.label(text.get("Route map"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::RouteMap));
            departure_updates::entry(rows);
            rows.row("live-updates", |v| {
                v.icon(Icon::Refresh);
                v.label(text.get("Live updates"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::LiveUpdates));
        });
        list.section(text.get("Plan your trip"), |rows| {
            rows.row("route-details", |v| {
                v.icon(Icon::Location);
                v.label(text.get("Route details"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::RouteDetails));
            ticket::entry(rows);
            rows.row("trip-search", |v| {
                v.icon(Icon::Search);
                v.label(text.get("Find a departure"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::TripSearch));
            rows.row("schedule", |v| {
                v.icon(Icon::Clock);
                v.label(text.get("View timetable"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Trip));
            rows.row("alerts", |v| {
                v.icon(Icon::Bell);
                v.label(text.get("Trip alerts"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Alerts));
        });
        list.section(text.get("Personal"), |rows| {
            rows.row("language", |v| {
                v.icon(Icon::Globe);
                v.label(text.get("Language"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Language));
            rows.row("account", |v| {
                v.icon(Icon::Person);
                v.label(text.get("Account"));
            })
            .chevron()
            .on_tap(Msg::Open(Page::Account));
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
        Msg::Open(Page::Alerts) => alerts::open(s, commands),
        Msg::Alerts(message) => alerts::update(s, message, commands),
        Msg::Open(Page::Tracking) => {
            s.page = Some(Page::Tracking);
            tracking::refresh(&mut s.tracking, commands);
        }
        Msg::Open(Page::RouteMap) => {
            s.page = Some(Page::RouteMap);
            route_map::open(&mut s.route_map, commands);
        }
        Msg::RouteMap(message) => route_map::update(&mut s.route_map, message, commands),
        Msg::Departures(msg) => departure_updates::update(&mut s.departures, msg, commands),
        Msg::TripSearch(edit) => trip_search::update(&mut s.trip_search, edit, commands),
        Msg::Account(action) => account::update(&mut s.account, action, commands),
        Msg::Open(page) => s.page = Some(page),
        Msg::Tracking(action) => tracking::update(&mut s.tracking, action, commands),
        Msg::RouteDetails(message) => s.route_details.update(message),
        Msg::Ticket(action) => ticket::update(&mut s.ticket, action, commands),
        Msg::Back => {
            if matches!(s.page.take(), Some(Page::LiveUpdates)) {
                s.live_updates.stop(commands);
            }
        }
        Msg::LiveUpdates(msg) => s.live_updates.update(msg, commands),
        Msg::Language(msg) => language::update(&mut s.language, msg, commands),
    }
}

fn app() -> App<State, Msg> {
    tracking::listen(App::new(State::default(), view, update).on_push(alerts::push))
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
