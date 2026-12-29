use rust_native_phone_core::{CalendarOptions, Date, DateTime, Element, Time};

pub(crate) struct Settings<'a> {
    pub(crate) title: &'a str,
    pub(crate) options: &'a CalendarOptions,
    pub(crate) zone: Option<&'a str>,
    pub(crate) date: Option<Date>,
    pub(crate) time: Option<Time>,
    pub(crate) minimum: Option<DateTime>,
    pub(crate) maximum: Option<DateTime>,
}

impl<'a> Settings<'a> {
    pub(crate) fn new(element: &'a Element) -> Option<Self> {
        Some(match element {
            Element::DatePicker(p) => Self {
                title: &p.title,
                options: &p.options,
                zone: p.time_zone.as_deref(),
                date: Some(p.date),
                time: p.time,
                minimum: p.min_date.map(|date| DateTime {
                    date,
                    time: p.options.min_time.unwrap_or_default(),
                }),
                maximum: p.max_date.map(|date| DateTime {
                    date,
                    time: p.options.max_time.unwrap_or(Time {
                        hour: 23,
                        minute: 59,
                    }),
                }),
            },
            Element::TimePicker(p) => Self {
                title: &p.title,
                options: &p.options,
                zone: None,
                date: None,
                time: Some(p.time),
                minimum: p
                    .options
                    .min_time
                    .map(|time| DateTime { date: ANCHOR, time }),
                maximum: p
                    .options
                    .max_time
                    .map(|time| DateTime { date: ANCHOR, time }),
            },
            _ => return None,
        })
    }

    pub(crate) fn selection(&self) -> DateTime {
        DateTime {
            date: self.date.unwrap_or(ANCHOR),
            time: self.time.unwrap_or_default(),
        }
    }
}

const ANCHOR: Date = Date {
    year: 2000,
    month: 1,
    day: 1,
};
