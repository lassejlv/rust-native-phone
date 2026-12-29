use rust_native_phone::{Date, DatePickerStyle, DateTime, Detent, TextStyle, Time, View};

use crate::state::Msg;

const DAY: Date = Date {
    year: 2027,
    month: 3,
    day: 28,
};
const FIRST: DateTime = DateTime {
    date: DAY,
    time: Time {
        hour: 1,
        minute: 45,
    },
};
const LAST: DateTime = DateTime {
    date: DAY,
    time: Time {
        hour: 4,
        minute: 15,
    },
};

#[derive(Debug)]
pub struct Demo {
    open: bool,
    sample: DateTime,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            open: false,
            sample: FIRST,
        }
    }
}

#[derive(Debug)]
pub enum Edit {
    Show(bool),
    Sample(DateTime),
}

fn message(edit: Edit) -> Msg {
    Msg::Controls(super::Edit::Wheels(edit))
}

impl Demo {
    pub fn button(&self, v: &mut View<Msg>) {
        v.button("Try the wheels", message(Edit::Show(true)));
    }

    pub fn sheet(&self, v: &mut View<Msg>) {
        if !self.open {
            return;
        }
        v.sheet(message(Edit::Show(false)), |v| {
            v.scroll(|v| {
                v.label("Copenhagen").style(TextStyle::Title);
                v.label("The clocks jump from 01:59 to 03:00 on March 28.");
                v.date_time_picker("Local time", self.sample, |value| {
                    message(Edit::Sample(value))
                })
                .style(DatePickerStyle::Wheels)
                .locale("da-DK")
                .time_zone("Europe/Copenhagen")
                .min_date_time(FIRST)
                .max_date_time(LAST);
                v.label(self.sample.to_string()).style(TextStyle::Headline);
                v.button("Done", message(Edit::Show(false)));
            })
            .padding(16.0)
            .spacing(12.0);
        })
        .detents([Detent::Height(480), Detent::Large]);
    }

    pub fn update(&mut self, edit: Edit) {
        match edit {
            Edit::Show(open) => self.open = open,
            Edit::Sample(value) => self.sample = value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, Tester};

    #[test]
    fn edit_across_the_clock_change_then_reopen() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap(state::Page::Calendar.title());
        app.tap("Try the wheels");
        assert_eq!(
            app.sheet_detents(),
            Some(vec![Detent::Height(480), Detent::Large])
        );
        app.pick_date_time(
            "Local time",
            DateTime {
                date: DAY,
                time: Time {
                    hour: 2,
                    minute: 32,
                },
            },
        );
        app.tap("Done");
        assert!(!app.shows("Local time"));
        app.tap("Try the wheels");
        assert!(app.shows("2027-03-28 03:32"));
        app.dismiss_sheet();
        assert_eq!(app.sheet_detents(), None);
    }
}
