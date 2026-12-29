use objc2::{AnyThread, rc::Retained};
use objc2_foundation::{
    NSCalendar, NSCalendarIdentifierGregorian, NSCalendarUnit, NSDate, NSDateComponents, NSTimeZone,
};
use objc2_ui_kit::{UIDatePicker, UIDatePickerMode};
use rust_native_phone_core::{Date, DateTime, Time, Value};

fn gregorian() -> Retained<NSCalendar> {
    // SAFETY: Foundation initializes this identifier before launch.
    let identifier = unsafe { NSCalendarIdentifierGregorian };
    let calendar = NSCalendar::initWithCalendarIdentifier(NSCalendar::alloc(), identifier)
        .expect("Foundation always has the Gregorian calendar");
    calendar.setTimeZone(&NSTimeZone::timeZoneForSecondsFromGMT(0));
    calendar
}

fn native(date: Date, time: Time) -> Option<Retained<NSDate>> {
    let parts = NSDateComponents::new();
    parts.setYear(isize::try_from(date.year).ok()?);
    parts.setMonth(isize::from(date.month));
    parts.setDay(isize::from(date.day));
    parts.setHour(isize::from(time.hour));
    parts.setMinute(isize::from(time.minute));
    gregorian().dateFromComponents(&parts)
}

pub(crate) fn value(picker: &UIDatePicker) -> Option<Value> {
    let units = NSCalendarUnit::Year
        | NSCalendarUnit::Month
        | NSCalendarUnit::Day
        | NSCalendarUnit::Hour
        | NSCalendarUnit::Minute;
    let parts = gregorian().components_fromDate(units, &picker.date());
    let date = Date {
        year: i32::try_from(parts.year()).ok()?,
        month: u8::try_from(parts.month()).ok()?,
        day: u8::try_from(parts.day()).ok()?,
    };
    let time = Time {
        hour: u8::try_from(parts.hour()).ok()?,
        minute: u8::try_from(parts.minute()).ok()?,
    };
    Some(match picker.datePickerMode() {
        UIDatePickerMode::Time => Value::Time(time),
        UIDatePickerMode::DateAndTime => Value::DateTime(DateTime { date, time }),
        _ => Value::Date(date),
    })
}

pub(crate) fn apply(
    picker: &UIDatePicker,
    date: Option<Date>,
    time: Option<Time>,
    min: Option<Date>,
    max: Option<Date>,
) {
    let mode = match (date, time) {
        (None, _) => UIDatePickerMode::Time,
        (_, None) => UIDatePickerMode::Date,
        _ => UIDatePickerMode::DateAndTime,
    };
    if picker.datePickerMode() != mode {
        picker.setDatePickerMode(mode);
    }
    let min = min.and_then(|day| native(day, Time::default()));
    let max = max.and_then(|day| {
        native(
            day,
            Time {
                hour: 23,
                minute: 59,
            },
        )
    });
    if picker.minimumDate() != min || picker.maximumDate() != max {
        picker.setMinimumDate(None);
        picker.setMaximumDate(max.as_deref());
        picker.setMinimumDate(min.as_deref());
    }
    let day = date.unwrap_or(Date {
        year: 2000,
        month: 1,
        day: 1,
    });
    if let Some(current) = native(day, time.unwrap_or_default())
        && picker.date() != current
    {
        picker.setDate(&current);
    }
}

pub(crate) fn configure(picker: &UIDatePicker) {
    picker.setCalendar(Some(&gregorian()));
    picker.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
}
