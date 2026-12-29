use std::{fmt, time::SystemTime};

use jiff::{Timestamp, tz::TimeZone};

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

impl DateTime {
    /// The local minute containing `instant`, or `None` for an unknown zone or unsupported year.
    pub fn from_system_time(instant: SystemTime, zone: &str) -> Option<Self> {
        let zone = TimeZone::get(zone).ok()?;
        let local = zone.to_datetime(Timestamp::try_from(instant).ok()?);
        Some(Self {
            date: Date {
                year: local.year().into(),
                month: local.month().unsigned_abs(),
                day: local.day().unsigned_abs(),
            },
            time: Time {
                hour: local.hour().unsigned_abs(),
                minute: local.minute().unsigned_abs(),
            },
        })
    }

    /// Resolve a wall minute in an IANA zone. Repeated minutes use the earlier occurrence;
    /// skipped minutes move forward by the gap. Returns `None` for invalid components or zones.
    pub fn to_system_time(self, zone: &str) -> Option<SystemTime> {
        let local = jiff::civil::DateTime::new(
            self.date.year.try_into().ok()?,
            self.date.month.try_into().ok()?,
            self.date.day.try_into().ok()?,
            self.time.hour.try_into().ok()?,
            self.time.minute.try_into().ok()?,
            0,
            0,
        )
        .ok()?;
        let zone = TimeZone::get(zone).ok()?;
        zone.to_timestamp(local).ok()?.try_into().ok()
    }

    fn resolved(self, zone: &str) -> Self {
        self.to_system_time(zone)
            .and_then(|instant| Self::from_system_time(instant, zone))
            .unwrap_or_else(|| panic!("invalid local date and time {self} in {zone}"))
    }
}

/// Presentation of a date, time or combined picker.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum DatePickerStyle {
    /// A compact field opening the system picker.
    #[default]
    Compact,
    /// Inline scrolling wheels.
    Wheels,
}

/// Options shared by calendar and clock controls.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CalendarOptions {
    /// How to present the picker.
    pub style: DatePickerStyle,
    /// A locale identifier, or the phone's locale.
    pub locale: Option<String>,
    /// First selectable minute on the minimum date or standalone clock.
    pub min_time: Option<Time>,
    /// Last selectable minute on the maximum date or standalone clock.
    pub max_time: Option<Time>,
}

/// A time-of-day control.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TimePicker {
    /// What the time is for.
    pub title: String,
    /// The current time.
    pub time: Time,
    /// Appearance and limits.
    pub options: CalendarOptions,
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
            options: CalendarOptions::default(),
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
            options: CalendarOptions::default(),
            time_zone: None,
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

    pub(crate) fn clamp_date_time(&self, mut value: DateTime) -> DateTime {
        if self.options.min_time.is_none()
            && let Some(date) = self.min_date
        {
            value.date = value.date.max(date);
        }
        if self.options.max_time.is_none()
            && let Some(date) = self.max_date
        {
            value.date = value.date.min(date);
        }
        if let Some(zone) = &self.time_zone {
            value = value.resolved(zone);
        }
        if let Some((date, time)) = self.min_date.zip(self.options.min_time) {
            value = value.max(DateTime { date, time });
        }
        if let Some((date, time)) = self.max_date.zip(self.options.max_time) {
            value = value.min(DateTime { date, time });
        }
        value
    }

    pub(crate) fn resolve(&mut self) {
        if let Some(time) = self.time {
            if let Some(zone) = &self.time_zone {
                for (date, time) in [
                    self.min_date.zip(self.options.min_time),
                    self.max_date.zip(self.options.max_time),
                ]
                .into_iter()
                .flatten()
                {
                    let bound = DateTime { date, time };
                    assert_eq!(bound, bound.resolved(zone), "nonexistent bound in {zone}");
                }
            }
            let value = self.clamp_date_time(DateTime {
                date: self.date,
                time,
            });
            self.date = value.date;
            self.time = Some(value.time);
        } else {
            self.date = self.clamp(self.date);
        }
    }
}

macro_rules! calendar_options {
    ($picker:ty) => {
        impl<M> Handle<'_, M, $picker> {
            /// Choose compact presentation or inline wheels.
            pub fn style(self, style: DatePickerStyle) -> Self {
                self.set(|picker| picker.options.style = style)
            }

            /// Use a locale such as `da-DK` for this picker only.
            pub fn locale(self, locale: impl Into<String>) -> Self {
                self.set(|picker| picker.options.locale = Some(locale.into()))
            }
        }
    };
}

calendar_options!(DatePicker);
calendar_options!(TimePicker);

impl TimePicker {
    pub(crate) fn clamp(&self, time: Time) -> Time {
        let time = self.options.min_time.map_or(time, |min| time.max(min));
        self.options.max_time.map_or(time, |max| time.min(max))
    }
}

impl<M> Handle<'_, M, TimePicker> {
    /// Set the first selectable minute, inclusive.
    ///
    /// # Panics
    /// If the minimum exceeds the maximum.
    pub fn min_time(self, time: Time) -> Self {
        self.set(|picker| {
            assert!(
                picker.options.max_time.is_none_or(|max| time <= max),
                "minimum time exceeds maximum"
            );
            picker.options.min_time = Some(time);
            picker.time = picker.clamp(picker.time);
        })
    }

    /// Set the last selectable minute, inclusive.
    ///
    /// # Panics
    /// If the maximum precedes the minimum.
    pub fn max_time(self, time: Time) -> Self {
        self.set(|picker| {
            assert!(
                picker.options.min_time.is_none_or(|min| time >= min),
                "maximum time precedes minimum"
            );
            picker.options.max_time = Some(time);
            picker.time = picker.clamp(picker.time);
        })
    }
}

impl<M> Handle<'_, M, DatePicker> {
    /// Interpret the day and any wall-clock time in this IANA zone without shifting the fields.
    ///
    /// # Panics
    /// For an unknown zone or an explicit minute bound in a daylight-saving gap.
    pub fn time_zone(self, zone: impl Into<String>) -> Self {
        let zone = zone.into();
        let tz = TimeZone::get(&zone).unwrap_or_else(|_| panic!("unknown time zone {zone}"));
        self.set(|picker| picker.time_zone = Some(tz.iana_name().unwrap_or(&zone).to_owned()))
    }

    /// Set the first selectable day, including all its minutes.
    ///
    /// # Panics
    /// If the minimum is later than the maximum.
    pub fn min_date(self, date: Date) -> Self {
        self.minimum(date, None)
    }

    /// Set the last selectable day, including all its minutes.
    ///
    /// # Panics
    /// If the maximum is earlier than the minimum.
    pub fn max_date(self, date: Date) -> Self {
        self.maximum(date, None)
    }

    /// Set the first selectable minute of a combined picker, inclusive.
    ///
    /// # Panics
    /// For a date-only picker, a nonexistent zoned minute or a minimum after the maximum.
    pub fn min_date_time(self, value: DateTime) -> Self {
        self.minimum(value.date, Some(value.time))
    }

    /// Set the last selectable minute of a combined picker, inclusive.
    ///
    /// # Panics
    /// For a date-only picker, a nonexistent zoned minute or a maximum before the minimum.
    pub fn max_date_time(self, value: DateTime) -> Self {
        self.maximum(value.date, Some(value.time))
    }

    fn minimum(self, date: Date, time: Option<Time>) -> Self {
        self.set(|picker| {
            picker.min_date = Some(date);
            picker.options.min_time = time;
            picker.validate_bounds();
        })
    }

    fn maximum(self, date: Date, time: Option<Time>) -> Self {
        self.set(|picker| {
            picker.max_date = Some(date);
            picker.options.max_time = time;
            picker.validate_bounds();
        })
    }
}

impl DatePicker {
    fn validate_bounds(&self) {
        let (start, end) = (self.options.min_time, self.options.max_time);
        assert!(
            self.time.is_some() || (start.is_none() && end.is_none()),
            "minute bounds require a date_time_picker"
        );
        if let (Some(min), Some(max)) = (self.min_date, self.max_date) {
            assert!(
                min < max || (min == max && start.zip(end).is_none_or(|(a, b)| a <= b)),
                "minimum date exceeds maximum"
            );
        }
    }
}
