//! Verify the calendar and modal sheet data sent to Kotlin.

use rust_native_phone_core::{App, Date, DatePickerStyle, DateTime, Detent, Tester, Time, View};
use serde_json::{json, to_value};

#[test]
fn native_controls_get_the_clamped_value_limits_and_both_sheet_stops() {
    let date = Date {
        year: 2027,
        month: 5,
        day: 4,
    };
    let min = DateTime {
        date,
        time: Time {
            hour: 9,
            minute: 42,
        },
    };
    let app = Tester::new(App::new(
        (),
        move |_, v: &mut View<()>| {
            v.sheet((), |v| {
                v.date_time_picker(
                    "Sample",
                    DateTime {
                        date,
                        time: Time::default(),
                    },
                    |_| (),
                )
                .time_zone("Europe/Copenhagen")
                .min_date_time(min)
                .locale("da-DK")
                .style(DatePickerStyle::Wheels)
                .key("local");
            })
            .detents([Detent::Height(480), Detent::Large])
            .key("modal");
        },
        |_, _, _| {},
    ));
    let modal = to_value(&app.node("modal").unwrap().element).unwrap();
    assert_eq!(modal["detent"], json!({"height":480}));
    assert_eq!(modal["expanded"], "large");
    let picker = to_value(&app.node("local").unwrap().element).unwrap();
    assert_eq!(picker["time_zone"], "Europe/Copenhagen");
    assert_eq!(picker["options"]["style"], "wheels");
    assert_eq!(picker["options"]["locale"], "da-DK");
    assert_eq!(picker["min_date"], json!(date));
    assert_eq!(picker["options"]["min_time"], json!(min.time));
    assert_eq!(picker["time"], json!(min.time));
}
