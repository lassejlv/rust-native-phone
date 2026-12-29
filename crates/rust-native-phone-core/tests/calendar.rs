//! Calendar inputs pass through the same bounds and clock changes as on a phone.

use std::time::{Duration, UNIX_EPOCH};

use rust_native_phone_core::{
    App, Date, DatePickerStyle, DateTime, Detent, Element, Tester, Time, View,
};

const ZONE: &str = "Europe/Copenhagen";
const HOUR: Duration = Duration::from_secs(3600);

fn march(day: u8, hour: u8, minute: u8) -> DateTime {
    DateTime {
        date: Date {
            year: 2027,
            month: 3,
            day,
        },
        time: Time { hour, minute },
    }
}

#[test]
fn elapsed_hour_and_local_hour_differ_at_both_clock_changes() {
    let spring = UNIX_EPOCH + Duration::from_secs(1_806_196_500);
    assert_eq!(
        DateTime::from_system_time(spring, ZONE),
        Some(march(28, 3, 15))
    );
    assert_eq!(
        DateTime::from_system_time(spring - HOUR, ZONE),
        Some(march(28, 1, 15))
    );
    assert_eq!(march(28, 2, 15).to_system_time(ZONE), Some(spring));
    let autumn = UNIX_EPOCH + Duration::from_secs(1_824_945_300);
    let repeated = DateTime::from_system_time(autumn, ZONE).unwrap();
    assert_eq!(repeated.to_string(), "2027-10-31 02:15");
    assert_eq!(repeated.to_system_time(ZONE), Some(autumn - HOUR));
    assert_eq!(DateTime::from_system_time(autumn, "Invalid/Zone"), None);
    assert_eq!(march(32, 0, 0).to_system_time(ZONE), None);
}

#[test]
fn zoned_display_and_messages_obey_both_endpoint_minutes() {
    let start = march(28, 1, 15);
    let end = march(29, 0, 7);
    let mut app = Tester::new(App::new(
        march(27, 23, 59),
        move |s, v| {
            v.date_time_picker("Start", *s, |value| value)
                .max_date_time(end)
                .locale("da-DK")
                .min_date_time(start)
                .time_zone(ZONE)
                .style(DatePickerStyle::Wheels)
                .key("start");
        },
        |s, value, _| *s = value,
    ));
    assert_eq!(*app.state(), march(27, 23, 59));
    {
        let node = app.node("start").unwrap();
        let Element::DatePicker(picker) = &node.element else {
            panic!()
        };
        assert_eq!((picker.date, picker.time), (start.date, Some(start.time)));
        assert_eq!(picker.options.locale.as_deref(), Some("da-DK"));
        assert_eq!(picker.options.style, DatePickerStyle::Wheels);
        assert_eq!(picker.time_zone.as_deref(), Some(ZONE));
    }
    for (input, expected) in [
        (march(28, 1, 14), start),
        (start, start),
        (march(28, 2, 27), march(28, 3, 27)),
        (march(28, 23, 55), march(28, 23, 55)),
        (end, end),
        (march(29, 0, 8), end),
        (march(30, 0, 1), end),
    ] {
        app.pick_date_time("Start", input);
        assert_eq!(*app.state(), expected);
    }
}

#[test]
fn whole_day_bounds_resolve_the_clock_on_the_destination_day() {
    let mut app = Tester::new(App::new(
        march(28, 1, 30),
        |s, v| {
            v.date_time_picker("Local", *s, |value| value)
                .time_zone(ZONE)
                .min_date(march(28, 0, 0).date);
        },
        |s, value, _| *s = value,
    ));
    app.pick_date_time("Local", march(27, 2, 30));
    assert_eq!(*app.state(), march(28, 3, 30));
}

#[test]
#[should_panic(expected = "nonexistent bound")]
fn an_explicit_bound_must_exist_in_the_requested_zone() {
    Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.date_time_picker("Local", march(28, 1, 30), |_| ())
                .min_date_time(march(28, 2, 30))
                .time_zone(ZONE);
        },
        |_, _, _| {},
    ));
}

#[test]
fn standalone_clock_clamps_display_and_input_without_emitting_an_initial_message() {
    let start = Time {
        hour: 10,
        minute: 45,
    };
    let end = Time {
        hour: 11,
        minute: 15,
    };
    let mut app = Tester::new(App::new(
        Time::default(),
        move |s, v| {
            v.time_picker("Time", *s, |time| time)
                .style(DatePickerStyle::Wheels)
                .max_time(end)
                .min_time(start)
                .key("clock");
        },
        |s, time, _| *s = time,
    ));
    assert_eq!(*app.state(), Time::default());
    assert!(
        matches!(&app.node("clock").unwrap().element, Element::TimePicker(p) if p.time == start)
    );
    app.pick_time(
        "Time",
        Time {
            hour: 11,
            minute: 16,
        },
    );
    assert_eq!(*app.state(), end);
    app.pick_time("Time", Time::default());
    assert_eq!(*app.state(), start);
}

#[test]
#[should_panic(expected = "minimum date exceeds maximum")]
fn reversed_bounds_on_the_same_day_are_invalid() {
    Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.date_time_picker("Start", march(28, 9, 0), |_| ())
                .max_date_time(march(28, 9, 0))
                .min_date_time(march(28, 9, 1));
        },
        |_, _, _| {},
    ));
}

#[test]
#[should_panic(expected = "expected two increasing sheet detents")]
fn descending_sheet_stops_are_invalid() {
    Tester::new(App::new(
        (),
        |_, v| {
            v.sheet((), |_| {})
                .detents([Detent::Large, Detent::Height(480)]);
        },
        |_, _, _| {},
    ));
}

#[test]
fn replacing_a_pair_with_a_single_detent_clears_the_second_stop() {
    use Detent::{Height, Large, Medium};
    let mut app = Tester::new(App::new(
        0,
        |state, v| {
            if *state < 3 {
                let sheet = v
                    .sheet(3, |v| {
                        v.button("Next", *state + 1);
                    })
                    .detents([Height(480), Large]);
                match *state {
                    1 => {
                        sheet.detent(Height(240));
                    }
                    2 => {
                        sheet.detent(Medium);
                    }
                    _ => {}
                }
            }
        },
        |s, value, _| *s = value,
    ));
    assert_eq!(app.sheet_detent(), Some(Height(480)));
    assert_eq!(app.sheet_detents(), Some(vec![Height(480), Large]));
    app.tap("Next");
    assert_eq!(app.sheet_detents(), Some(vec![Height(240)]));
    app.tap("Next");
    assert_eq!(app.sheet_detents(), Some(vec![Medium, Large]));
    app.dismiss_sheet();
    assert_eq!(app.sheet_detents(), None);
}
