use objc2::{AnyThread, rc::Retained};
use objc2_foundation::{
    NSCalendar, NSCalendarIdentifierGregorian, NSCalendarUnit, NSDate, NSDateComponents, NSLocale,
    NSString, NSTimeZone,
};
use objc2_ui_kit::{UIDatePicker, UIDatePickerMode, UIDatePickerStyle};
use rust_native_phone_core::{Date, DatePickerStyle, DateTime, Time, Value};

mod settings;
pub(crate) use settings::Settings;

fn gregorian(zone: &NSTimeZone) -> Retained<NSCalendar> {
    // SAFETY: Foundation initializes this identifier before launch.
    let identifier = unsafe { NSCalendarIdentifierGregorian };
    let calendar = NSCalendar::initWithCalendarIdentifier(NSCalendar::alloc(), identifier)
        .expect("Foundation always has the Gregorian calendar");
    calendar.setTimeZone(zone);
    calendar
}

fn native(calendar: &NSCalendar, DateTime { date, time }: DateTime) -> Option<Retained<NSDate>> {
    let parts = NSDateComponents::new();
    parts.setYear(isize::try_from(date.year).ok()?);
    parts.setMonth(isize::from(date.month));
    parts.setDay(isize::from(date.day));
    parts.setHour(isize::from(time.hour));
    parts.setMinute(isize::from(time.minute));
    calendar.dateFromComponents(&parts)
}

pub(crate) fn value(picker: &UIDatePicker) -> Option<Value> {
    let units = NSCalendarUnit::Year
        | NSCalendarUnit::Month
        | NSCalendarUnit::Day
        | NSCalendarUnit::Hour
        | NSCalendarUnit::Minute;
    let zone = picker
        .timeZone()
        .unwrap_or_else(|| picker.calendar().timeZone());
    let parts = gregorian(&zone).components_fromDate(units, &picker.date());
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

pub(crate) fn apply(picker: &UIDatePicker, settings: Settings<'_>) {
    let mode = match (settings.date, settings.time) {
        (None, _) => UIDatePickerMode::Time,
        (_, None) => UIDatePickerMode::Date,
        _ => UIDatePickerMode::DateAndTime,
    };
    if picker.datePickerMode() != mode {
        picker.setDatePickerMode(mode);
    }
    let style = match settings.options.style {
        DatePickerStyle::Compact => UIDatePickerStyle::Compact,
        DatePickerStyle::Wheels => UIDatePickerStyle::Wheels,
    };
    if picker.preferredDatePickerStyle() != style {
        picker.setPreferredDatePickerStyle(style);
    }
    let locale = settings
        .options
        .locale
        .as_ref()
        .map(|name| NSLocale::localeWithLocaleIdentifier(&NSString::from_str(name)))
        .unwrap_or_else(NSLocale::currentLocale);
    let zone = settings
        .zone
        .and_then(|name| NSTimeZone::timeZoneWithName(&NSString::from_str(name)))
        .unwrap_or_else(|| NSTimeZone::timeZoneForSecondsFromGMT(0));
    let calendar = gregorian(&zone);
    if picker.locale().as_deref() != Some(&locale)
        || picker.timeZone().as_deref() != Some(&zone)
        || picker.calendar().calendarIdentifier() != calendar.calendarIdentifier()
    {
        picker.setLocale(Some(&locale));
        calendar.setLocale(Some(&locale));
        picker.setCalendar(Some(&calendar));
        picker.setTimeZone(Some(&zone));
    }
    let min = settings.minimum.and_then(|value| native(&calendar, value));
    let max = settings.maximum.and_then(|value| native(&calendar, value));
    if picker.minimumDate() != min || picker.maximumDate() != max {
        picker.setMinimumDate(None);
        picker.setMaximumDate(max.as_deref());
        picker.setMinimumDate(min.as_deref());
    }
    if let Some(current) = native(&calendar, settings.selection())
        && picker.date() != current
    {
        picker.setDate(&current);
    }
}
