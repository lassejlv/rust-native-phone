use rust_native_phone::{
    ButtonStyle, Color, Commands, Date, DateTime, Icon, NavigationBuilder, TextStyle, Time, View,
};

use crate::state::{
    Msg::{self, Controls},
    Page,
};

mod wheels;

const FIRST: Date = Date {
    year: 2027,
    month: 5,
    day: 1,
};
const LAST: Date = Date { day: 31, ..FIRST };
const COLORS: [&str; 6] = ["Amber", "Blue", "Coral", "Green", "Indigo", "Red"];

#[derive(Debug)]
pub struct Demo {
    when: DateTime,
    wheels: wheels::Demo,
    number: u8,
    query: String,
    color: &'static str,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            when: DateTime {
                date: FIRST,
                time: Time {
                    hour: 9,
                    minute: 30,
                },
            },
            number: 1,
            wheels: wheels::Demo::default(),
            query: String::new(),
            color: "Blue",
        }
    }
}

#[derive(Debug)]
pub enum Edit {
    Wheels(wheels::Edit),
    Day(Date),
    Time(Time),
    Both(DateTime),
    Number(u8),
    SearchColors(String),
    ChooseColor(&'static str),
    CopyColor(&'static str),
}

pub fn screen(page: Page, s: &Demo, nav: &mut NavigationBuilder<'_, Msg>) {
    let screen = nav.screen(page.title(), |v| match page {
        Page::Calendar => {
            v.scroll(|v| calendar(s, v)).spacing(16.0).padding(16.0);
            s.wheels.sheet(v);
        }
        Page::Scrolling => {
            v.scroll(|v| scrolling(s, v)).spacing(16.0).padding(16.0);
        }
        Page::Menus => menus(s, v),
        _ => unreachable!("handled by the other gallery pages"),
    });
    if page == Page::Menus {
        screen.search("Find a color", &s.query, |text| {
            Controls(Edit::SearchColors(text))
        });
    }
}

fn calendar(s: &Demo, v: &mut View<Msg>) {
    v.label("Choose a day in May 2027. The three controls share one value.")
        .color(Color::Secondary);
    v.date_picker("Date", s.when.date, |date| Controls(Edit::Day(date)))
        .min_date(FIRST)
        .max_date(LAST);
    v.time_picker("Time", s.when.time, |time| Controls(Edit::Time(time)));
    v.date_time_picker("Both", s.when, |value| Controls(Edit::Both(value)))
        .min_date(FIRST)
        .max_date(LAST);
    v.label(s.when.to_string()).style(TextStyle::Headline);
    s.wheels.button(v);
}

fn scrolling(s: &Demo, v: &mut View<Msg>) {
    v.label(format!("Selected: {}", s.number))
        .style(TextStyle::Headline);
    v.horizontal_scroll(|v| {
        for number in 1..=16 {
            v.button(number.to_string(), Controls(Edit::Number(number)))
                .key(format!("number-{number}"))
                .style(if number == s.number {
                    ButtonStyle::Filled
                } else {
                    ButtonStyle::Tonal
                });
        }
    })
    .height(56.0);
    v.label("Tap a number below to bring it into view.")
        .color(Color::Secondary);
    v.grid(4, |v| {
        for number in 1..=16 {
            v.button(number.to_string(), Controls(Edit::Number(number)))
                .style(ButtonStyle::Plain);
        }
    })
    .spacing(10.0)
    .key("numbers");
}

fn menus(s: &Demo, v: &mut View<Msg>) {
    v.column(|v| {
        v.label(format!("Selected: {}", s.color))
            .style(TextStyle::Headline);
        v.menu_button(
            "Color actions",
            [
                ("Copy name", Controls(Edit::CopyColor(s.color))),
                ("Reset to blue", Controls(Edit::ChooseColor("Blue"))),
            ],
        )
        .icon(Icon::More)
        .style(ButtonStyle::Tonal);
    })
    .padding(16.0);
    let query = s.query.trim().to_lowercase();
    v.list(|list| {
        list.section("Colors", |rows| {
            let mut found = false;
            for color in COLORS {
                if !color.to_lowercase().contains(&query) {
                    continue;
                }
                found = true;
                rows.row(color, |v| {
                    v.label(color);
                    if color == s.color {
                        v.spacer();
                        v.icon(Icon::Check).color(Color::Accent);
                    }
                })
                .on_tap(Controls(Edit::ChooseColor(color)))
                .context_menu([
                    ("Select", Controls(Edit::ChooseColor(color))),
                    ("Copy name", Controls(Edit::CopyColor(color))),
                ]);
            }
            if !found {
                rows.row("empty", |v| {
                    v.label("No matching colors").color(Color::Secondary);
                });
            }
        })
        .footer("Hold a color for its menu. Drag the list to close the keyboard.");
    })
    .key("colors")
    .dismiss_keyboard_on_drag();
}

pub fn update(s: &mut Demo, edit: Edit, commands: &mut Commands<Msg>) {
    match edit {
        Edit::Wheels(edit) => s.wheels.update(edit),
        Edit::Day(date) => s.when.date = date,
        Edit::Time(time) => s.when.time = time,
        Edit::Both(value) => s.when = value,
        Edit::Number(number) => {
            s.number = number;
            commands.scroll_to(format!("number-{number}"));
        }
        Edit::SearchColors(query) => s.query = query,
        Edit::ChooseColor(color) => s.color = color,
        Edit::CopyColor(color) => commands.copy(color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, EffectKind, Tester};

    #[test]
    fn calendars_grids_and_menus_are_interactive() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap(Page::Calendar.title());
        app.pick_date("Date", LAST);
        app.pick_time(
            "Time",
            Time {
                hour: 20,
                minute: 3,
            },
        );
        assert!(app.shows("2027-05-31 20:03"));
        app.go_back();
        app.tap(Page::Scrolling.title());
        app.tap("16");
        assert_eq!(app.grid_columns("numbers"), Some(4));
        assert_eq!(app.scrolled_to().as_deref(), Some("number-16"));
        app.go_back();
        app.tap(Page::Menus.title());
        app.type_text("Find a color", "red");
        assert!(app.focused().is_some());
        app.drag("colors");
        assert_eq!(app.focused(), None);
        assert!(!app.shows("Coral"));
        app.choose_menu("Red", "Select");
        app.choose_menu("Color actions", "Copy name");
        assert_eq!(app.take_effects(), [EffectKind::Copy("Red".into())]);
    }
}
