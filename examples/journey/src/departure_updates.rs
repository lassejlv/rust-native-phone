use std::time::Duration;

use rust_native_phone::{Animation, Color, Commands, Icon, Pressed, Rows, TextStyle, View, Weight};

use super::{Msg as AppMsg, Page};

#[derive(Default)]
pub(super) struct Departures {
    delayed: bool,
    refreshing: bool,
    stops: bool,
}

pub(super) enum Msg {
    RefreshTimes,
    TimesReceived,
    ToggleStops,
}

pub(super) fn entry(rows: &mut Rows<'_, AppMsg>) {
    rows.row("departure-updates", |v| {
        v.icon(Icon::Refresh);
        v.label(v.strings().get("Departure updates"));
    })
    .pressed(Pressed::Dim)
    .chevron()
    .on_tap(AppMsg::Open(Page::DepartureUpdates));
}

pub(super) fn update(s: &mut Departures, msg: Msg, commands: &mut Commands<AppMsg>) {
    match msg {
        Msg::RefreshTimes => {
            if !s.refreshing {
                s.refreshing = true;
                commands.after(
                    Duration::from_millis(1200),
                    AppMsg::Departures(Msg::TimesReceived),
                );
            }
        }
        Msg::TimesReceived => {
            s.refreshing = false;
            s.delayed = !s.delayed;
        }
        Msg::ToggleStops => s.stops = !s.stops,
    }
}

pub(super) fn view(s: &Departures, v: &mut View<AppMsg>) {
    let delay = if s.delayed { 4 } else { 0 };
    let minutes = 12 + delay;
    v.scroll(|v| {
        v.column(|v| {
            v.label("Central Station").style(TextStyle::Title);
            v.label("Line 4 to Harbour").color(Color::Secondary);
        })
        .spacing(4.0);
        v.row(|v| {
            v.label(format!("09:{minutes:02}"))
                .style(TextStyle::Display);
            v.spacer();
            v.number(minutes)
                .key("departure-minutes")
                .style(TextStyle::Title)
                .weight(Weight::Semibold)
                .animate(Animation::Spring)
                .accessibility(format!("{minutes} minutes until departure"));
            v.label("min").color(Color::Secondary);
        })
        .key("departure-time")
        .opacity(if s.refreshing { 0.55 } else { 1.0 })
        .animate(Animation::EaseOut);
        if s.refreshing {
            v.placeholder()
                .key("departure-loading")
                .accessibility("Checking departure time")
                .transition(Animation::EaseOut);
        } else {
            v.label(if s.delayed {
                "4 min late · Scheduled 09:12"
            } else {
                "On time"
            })
            .key("departure-status")
            .color(Color::Secondary)
            .transition(Animation::EaseOut);
        }
        let toggle = if s.stops { "Hide stops" } else { "Show stops" };
        v.row(|v| {
            v.icon(Icon::List).color(Color::Accent);
            v.label(toggle).weight(Weight::Medium);
        })
        .padding_xy(0.0, 12.0)
        .key("toggle-stops")
        .accessibility(toggle)
        .on_tap(AppMsg::Departures(Msg::ToggleStops))
        .pressed(Pressed::Scale)
        .animate(Animation::Spring);
        if s.stops {
            v.column(|v| {
                for (time, name) in [(24 + delay, "Museum Square"), (38 + delay, "Harbour")] {
                    v.row(|v| {
                        v.label(format!("09:{time:02}")).weight(Weight::Medium);
                        v.label(name);
                    });
                }
            })
            .key("departure-stops")
            .spacing(12.0)
            .transition(Animation::EaseOut);
        }
        v.button("Refresh times", AppMsg::Departures(Msg::RefreshTimes))
            .key("refresh-times")
            .icon(Icon::Refresh)
            .enabled(!s.refreshing)
            .pressed(Pressed::Dim)
            .animate(Animation::Spring);
        v.label("Sample timetable at 09:00. Refresh to simulate a delay or a return to schedule.")
            .key("departure-source")
            .style(TextStyle::Callout)
            .color(Color::Secondary)
            .animate(Animation::Spring);
    })
    .padding(20.0)
    .spacing(16.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{Reply, Tester};

    #[test]
    fn refreshing_changes_the_minutes_and_visible_stops() {
        let mut app = Tester::new(crate::app());
        app.tap("departure-updates");
        assert!(app.shows("12"));
        assert_eq!(
            app.motion("toggle-stops").unwrap().pressed,
            Some(Pressed::Scale)
        );
        app.tap("Show stops");
        assert!(app.shows("09:24"));
        app.tap("Refresh times");
        assert!(app.motion("departure-loading").unwrap().pulse);
        assert!(app.motion("departure-time").unwrap().opacity < 1.0);
        app.reply(Reply::Done);
        assert!(app.motion("departure-loading").is_none());
        assert_eq!(app.motion("departure-minutes").unwrap().number, Some(16));
        assert!(app.shows("09:42"));
        app.tap("Hide stops");
        assert!(!app.shows("Museum Square"));
        app.tap("Refresh times");
        app.reply(Reply::Done);
        assert!(app.shows("On time"));
        assert!(app.shows("12"));
    }
}
