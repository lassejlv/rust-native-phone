use rust_native_phone::{
    ButtonStyle, Color, Commands, Date, DateTime, Icon, NavigationBuilder, TextStyle, Time, View,
    Weight,
};

use crate::Msg::{self, TripSearch};

const FIRST: Date = Date {
    year: 2027,
    month: 2,
    day: 1,
};
const LAST: Date = Date { day: 14, ..FIRST };
const WEEK: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MUSEUM: &str = "Museum Square";
const HARBOUR: &str = "Harbour";

pub(super) struct Search {
    query: String,
    destination: &'static str,
    after: DateTime,
    until: Time,
    expanded: Option<Time>,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            query: String::new(),
            destination: HARBOUR,
            after: DateTime {
                date: FIRST,
                time: Time { hour: 9, minute: 0 },
            },
            until: Time {
                hour: 12,
                minute: 0,
            },
            expanded: None,
        }
    }
}

pub(super) enum Edit {
    FilterStops(String),
    Destination(&'static str),
    Day(Date),
    LeaveAfter(DateTime),
    Until(Time),
    Hours(u8, u8),
    ShowStops(Time),
    CopyTrip(Time),
}

pub(super) fn screen(search: &Search, nav: &mut NavigationBuilder<'_, Msg>) {
    nav.screen("Find a departure", |v| {
        v.scroll(|v| {
            v.label("From Central Station").weight(Weight::Medium);
            let filter = search.query.trim().to_lowercase();
            let mut destinations = [MUSEUM, HARBOUR]
                .into_iter()
                .filter(|stop| stop.to_lowercase().contains(&filter))
                .peekable();
            if destinations.peek().is_none() {
                v.label("No matching stops on line 4.")
                    .color(Color::Secondary);
            } else {
                v.grid(2, |v| {
                    for stop in destinations {
                        v.button(stop, TripSearch(Edit::Destination(stop)))
                            .style(selected(stop == search.destination));
                    }
                })
                .spacing(10.0);
            }
            v.divider();
            v.horizontal_scroll(|v| {
                for day in FIRST.day..=LAST.day {
                    let date = Date { day, ..FIRST };
                    let weekday = WEEK[usize::from(day - 1) % WEEK.len()];
                    v.button(format!("{weekday} {day}"), TripSearch(Edit::Day(date)))
                        .key(date)
                        .style(selected(date == search.after.date));
                }
            })
            .height(56.0)
            .dismiss_keyboard_on_drag();
            v.date_time_picker("Leave after", search.after, |value| {
                TripSearch(Edit::LeaveAfter(value))
            })
            .min_date(FIRST)
            .max_date(LAST);
            v.time_picker("Until", search.until, |time| TripSearch(Edit::Until(time)));
            v.menu_button(
                "Time range",
                [
                    ("Morning", TripSearch(Edit::Hours(8, 12))),
                    ("Afternoon", TripSearch(Edit::Hours(12, 18))),
                    ("All day", TripSearch(Edit::Hours(0, 23))),
                ],
            )
            .icon(Icon::Clock)
            .style(ButtonStyle::Tonal);
            results(search, v);
        })
        .key("departures")
        .spacing(14.0)
        .padding(16.0)
        .dismiss_keyboard_on_drag();
    })
    .search("Find a destination", &search.query, |text| {
        TripSearch(Edit::FilterStops(text))
    });
}

fn selected(active: bool) -> ButtonStyle {
    if active {
        ButtonStyle::Filled
    } else {
        ButtonStyle::Tonal
    }
}

fn arrival(time: Time, destination: &str) -> Time {
    let minute = time.minute + if destination == HARBOUR { 26 } else { 12 };
    Time {
        hour: time.hour + minute / 60,
        minute: minute % 60,
    }
}

fn results(s: &Search, v: &mut View<Msg>) {
    v.label(format!("Line 4 to {}", s.destination))
        .style(TextStyle::Headline);
    let mut found = false;
    for hour in 8..18 {
        for minute in [12, 42] {
            let time = Time { hour, minute };
            if !(s.after.time..=s.until).contains(&time) {
                continue;
            }
            found = true;
            let end = arrival(time, s.destination);
            let expanded = s.expanded == Some(time);
            v.row(|v| {
                v.label(format!("{time} – {end}")).weight(Weight::Medium);
                v.spacer();
                v.label(if s.destination == HARBOUR {
                    "26 min"
                } else {
                    "12 min"
                })
                .color(Color::Secondary);
                v.icon(if expanded {
                    Icon::CircleCheck
                } else {
                    Icon::Info
                })
                .color(Color::Accent);
            })
            .key(time)
            .accessibility(format!(
                "Line 4, {time} to {} at {end}. Show stops",
                s.destination
            ))
            .padding_xy(0.0, 10.0)
            .on_tap(TripSearch(Edit::ShowStops(time)))
            .context_menu([("Copy trip", TripSearch(Edit::CopyTrip(time)))]);
            if expanded {
                v.column(|v| {
                    v.label(format!("{time}  Central Station"));
                    v.label(format!("{}  {MUSEUM}", arrival(time, MUSEUM)));
                    if s.destination == HARBOUR {
                        v.label(format!("{end}  {HARBOUR}"));
                    }
                    v.button("Copy trip", TripSearch(Edit::CopyTrip(time)))
                        .style(ButtonStyle::Plain);
                })
                .padding(12.0)
                .background(Color::Surface)
                .radius(12.0);
            }
            v.divider();
        }
    }
    if !found {
        v.label("No departures in this time range. Try All day.")
            .color(Color::Secondary);
    }
}

pub(super) fn update(s: &mut Search, edit: Edit, commands: &mut Commands<Msg>) {
    match edit {
        Edit::FilterStops(text) => s.query = text,
        Edit::Destination(stop) => {
            s.destination = stop;
            s.query.clear();
            commands.hide_keyboard();
        }
        Edit::Day(date) => {
            s.after.date = date;
            commands.scroll_to(date.to_string());
        }
        Edit::LeaveAfter(value) => {
            s.after = value;
            commands.scroll_to(value.date.to_string());
        }
        Edit::Until(time) => s.until = time,
        Edit::Hours(start, end) => {
            s.after.time = Time {
                hour: start,
                minute: 0,
            };
            s.until = Time {
                hour: end,
                minute: 0,
            };
        }
        Edit::ShowStops(time) => s.expanded = (s.expanded != Some(time)).then_some(time),
        Edit::CopyTrip(time) => commands.copy(format!(
            "{} · Line 4 · Central Station {} to {} {}",
            s.after.date,
            time,
            s.destination,
            arrival(time, s.destination)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{EffectKind, Tester};

    #[test]
    fn finds_a_trip_in_a_bounded_window_and_copies_its_stops() {
        let mut app = Tester::new(crate::app());
        app.tap("Find a departure");
        assert!(app.shows("09:12 – 09:38"));
        app.type_text("Find a destination", "museum");
        assert!(app.focused().is_some());
        app.drag("departures");
        assert_eq!(app.focused(), None);
        assert!(!app.shows("Harbour"));
        app.tap(MUSEUM);
        app.take_effects();
        app.choose_menu("Time range", "Afternoon");
        assert!(!app.shows("09:12 – 09:24"));
        app.pick_date_time(
            "Leave after",
            DateTime {
                date: LAST,
                time: Time {
                    hour: 12,
                    minute: 30,
                },
            },
        );
        assert_eq!(app.scrolled_to().as_deref(), Some("2027-02-14"));
        app.pick_time(
            "Until",
            Time {
                hour: 13,
                minute: 0,
            },
        );
        assert!(app.shows("12:42 – 12:54"));
        assert!(!app.shows("13:12 – 13:24"));
        app.choose_menu("12:42", "Copy trip");
        assert_eq!(
            app.take_effects(),
            [EffectKind::Copy(
                "2027-02-14 · Line 4 · Central Station 12:42 to Museum Square 12:54".into()
            )]
        );
        app.tap("12:42");
        assert!(app.shows("12:54  Museum Square"));
        app.tap("Mon 1");
        assert_eq!(app.scrolled_to().as_deref(), Some("2027-02-01"));
    }
}
