use std::fmt;

use super::{Date, DatePicker, Element, Handle, Slot, Value, View};

/// A time of day, without a date or time zone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Time {
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// A Gregorian day and wall-clock time, not a UTC instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct DateTime {
    /// The calendar day.
    pub date: Date,
    /// The time on that day.
    pub time: Time,
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.date, self.time)
    }
}

/// A time-of-day control.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TimePicker {
    /// What the time is for.
    pub title: String,
    /// The current time.
    pub time: Time,
}

impl<M: 'static> View<M> {
    /// Pick hours and minutes in the phone's preferred clock format.
    pub fn time_picker(
        &mut self,
        title: impl Into<String>,
        time: Time,
        change: impl FnOnce(Time) -> M + 'static,
    ) -> Handle<'_, M, TimePicker> {
        self.add(Element::TimePicker(TimePicker {
            title: title.into(),
            time,
        }))
        .handle(Slot::Change, move |value| match value {
            Value::Time(time) => Some(change(time)),
            _ => None,
        })
    }

    /// Pick a calendar day and a time together.
    pub fn date_time_picker(
        &mut self,
        title: impl Into<String>,
        value: DateTime,
        change: impl FnOnce(DateTime) -> M + 'static,
    ) -> Handle<'_, M, DatePicker> {
        self.add(Element::DatePicker(DatePicker {
            title: title.into(),
            date: value.date,
            time: Some(value.time),
            min_date: None,
            max_date: None,
        }))
        .handle(Slot::Change, move |value| match value {
            Value::DateTime(value) => Some(change(value)),
            _ => None,
        })
    }
}

impl DatePicker {
    pub(crate) fn clamp(&self, date: Date) -> Date {
        let date = self.min_date.map_or(date, |min| date.max(min));
        self.max_date.map_or(date, |max| date.min(max))
    }
}

impl<M> Handle<'_, M, DatePicker> {
    /// Set the first selectable day, including all its minutes.
    ///
    /// # Panics
    /// If the minimum is later than the maximum.
    pub fn min_date(self, date: Date) -> Self {
        self.set(|picker| {
            assert!(
                picker.max_date.is_none_or(|max| date <= max),
                "minimum date exceeds maximum"
            );
            picker.min_date = Some(date);
            picker.date = picker.clamp(picker.date);
        })
    }

    /// Set the last selectable day, including all its minutes.
    ///
    /// # Panics
    /// If the maximum is earlier than the minimum.
    pub fn max_date(self, date: Date) -> Self {
        self.set(|picker| {
            assert!(
                picker.min_date.is_none_or(|min| date >= min),
                "maximum date precedes minimum"
            );
            picker.max_date = Some(date);
            picker.date = picker.clamp(picker.date);
        })
    }
}
