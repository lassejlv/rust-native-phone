//! Public control interactions without a phone.

use rust_native_phone_core::{App, Date, DateTime, Tester, Time};

const MONDAY: Date = Date {
    year: 2028,
    month: 2,
    day: 28,
};
const TUESDAY: Date = Date { day: 29, ..MONDAY };
const MORNING: Time = Time {
    hour: 9,
    minute: 12,
};

#[test]
fn navigation_search_and_menus_use_the_current_query() {
    let mut app = Tester::new(App::new(
        String::new(),
        |query, v| {
            v.navigation(String::new(), |nav| {
                nav.screen("Items", |v| {
                    v.menu_button(
                        "Filter",
                        [("Early", "Early".into()), ("Late", "Late".into())],
                    );
                    v.row(|v| {
                        v.label("Match");
                    })
                    .context_menu([("Select", format!("Selected: {query}"))]);
                    v.button("Reset", String::new())
                        .context_menu([("Restore", "Morning".into())]);
                    v.list(|list| {
                        list.section("", |rows| {
                            rows.row(42, |v| {
                                v.label("Quick");
                            })
                            .context_menu([("Use", "Quick".into())]);
                        })
                        .footer("Shortcuts");
                    });
                })
                .search("Search items", query, |q| q);
            });
        },
        |s, message, _| *s = message,
    ));
    app.type_text("Search items", "M");
    app.choose_menu("Match", "Select");
    assert_eq!(*app.state(), "Selected: M");
    app.choose_menu("Filter", "Late");
    assert!(app.shows("Late"));
    app.choose_menu("42", "Use");
    assert_eq!(*app.state(), "Quick");
    app.choose_menu("Reset", "Restore");
    assert_eq!(*app.state(), "Morning");
    app.tap("Reset");
    assert!(app.state().is_empty());
}

#[test]
fn reveals_new_grid_children_and_unmounted_rows_after_rendering() {
    let mut app = Tester::new(App::new(
        false,
        |open, v| {
            v.button("Expand", "extra");
            v.button("Last", "row-99");
            v.horizontal_scroll(|v| {
                v.button("Start", "first").key("first");
                if *open {
                    v.grid(2, |v| {
                        v.label("One");
                        v.label("Two");
                        v.label("Three").key("extra");
                    })
                    .key("numbers");
                }
            })
            .key("rail")
            .dismiss_keyboard_on_drag();
            v.text_field("", |_| "missing").key("field");
            v.list(|list| {
                list.section("", |rows| {
                    for i in 0..100 {
                        rows.row(format!("row-{i}"), |v| {
                            v.label(i.to_string());
                        });
                    }
                });
            })
            .key("results")
            .dismiss_keyboard_on_drag();
        },
        |open, key, commands| {
            *open = true;
            commands.focus("field");
            commands.scroll_to(key);
        },
    ));
    app.tap("Expand");
    assert_eq!(app.grid_columns("numbers"), Some(2));
    assert_eq!(app.scrolled_to().as_deref(), Some("extra"));
    assert_eq!(app.focused().as_deref(), Some("field"));
    app.drag("rail");
    assert_eq!(app.focused(), None);
    app.tap("Last");
    assert_eq!(app.scrolled_to().as_deref(), Some("row-99"));
    app.drag("results");
    assert_eq!(app.focused(), None);
}

#[test]
fn pickers_exchange_wall_clock_values_and_include_both_endpoints() {
    let mut app = Tester::new(App::new(
        DateTime {
            date: MONDAY,
            time: MORNING,
        },
        |s, v| {
            let current = *s;
            v.date_picker("Day", s.date, move |date| DateTime { date, ..current })
                .min_date(MONDAY)
                .max_date(TUESDAY);
            v.time_picker("Time", s.time, move |time| DateTime { time, ..current });
            v.date_time_picker("Both", *s, |value| value)
                .max_date(TUESDAY)
                .min_date(MONDAY);
        },
        |s, value, _| *s = value,
    ));
    app.pick_date("Day", TUESDAY);
    app.pick_time(
        "Time",
        Time {
            hour: 23,
            minute: 59,
        },
    );
    assert_eq!(app.state().to_string(), "2028-02-29 23:59");
    app.pick_date_time(
        "Both",
        DateTime {
            date: MONDAY,
            time: MORNING,
        },
    );
    assert_eq!(app.state().to_string(), "2028-02-28 09:12");
    app.pick_date("Day", Date { day: 27, ..MONDAY });
    assert_eq!(app.state().date, MONDAY);
    app.pick_date_time(
        "Both",
        DateTime {
            date: Date {
                month: 3,
                day: 1,
                ..MONDAY
            },
            time: MORNING,
        },
    );
    assert_eq!(app.state().date, TUESDAY);
}
