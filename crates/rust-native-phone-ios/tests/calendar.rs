//! Check the wall-clock inputs to UIKit without a simulator.

#[path = "../src/calendar/settings.rs"]
mod settings;

use rust_native_phone_core::{App, Date, DatePickerStyle, DateTime, Tester, Time, View};
use settings::Settings;

#[test]
fn clock_and_its_limits_share_a_day_and_combined_picker_preserves_day_bounds() {
    let day = Date {
        year: 2028,
        month: 2,
        day: 29,
    };
    let start = Time {
        hour: 10,
        minute: 20,
    };
    let end = Time {
        hour: 20,
        minute: 10,
    };
    let app = Tester::new(App::new(
        (),
        move |_, v: &mut View<()>| {
            v.time_picker("Clock", start, |_| ())
                .min_time(start)
                .max_time(end)
                .key("clock");
            v.date_time_picker(
                "Both",
                DateTime {
                    date: day,
                    time: end,
                },
                |_| (),
            )
            .time_zone("Europe/Copenhagen")
            .min_date_time(DateTime {
                date: day,
                time: start,
            })
            .max_date(day)
            .style(DatePickerStyle::Wheels)
            .key("both");
        },
        |_, _, _| {},
    ));
    let clock = app.node("clock").unwrap();
    let clock = Settings::new(&clock.element).unwrap();
    assert_eq!(clock.minimum, Some(clock.selection()));
    assert_eq!(
        clock.maximum,
        Some(DateTime {
            date: clock.selection().date,
            time: end
        })
    );
    let both = app.node("both").unwrap();
    let both = Settings::new(&both.element).unwrap();
    assert_eq!(both.title, "Both");
    assert_eq!(both.zone, Some("Europe/Copenhagen"));
    assert_eq!(both.options.style, DatePickerStyle::Wheels);
    assert_eq!(
        both.selection(),
        DateTime {
            date: day,
            time: end
        }
    );
    assert_eq!(
        both.minimum,
        Some(DateTime {
            date: day,
            time: start
        })
    );
    assert_eq!(both.maximum.unwrap().to_string(), "2028-02-29 23:59");
}
