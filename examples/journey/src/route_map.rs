use std::time::Duration;

use rust_native_phone::{
    ButtonStyle, Color, Commands, Coordinate, Insets, LocationError, LocationPermission, MapCamera,
    MapLine, MapStyle, TextStyle, View, Weight, platform,
};

use super::Msg as AppMsg;

const STOPS: [(&str, &str, Coordinate); 3] = [
    (
        "Central Station",
        "09:12",
        Coordinate::new(55.6725, 12.5648),
    ),
    ("Museum Square", "09:24", Coordinate::new(55.6766, 12.5771)),
    ("Harbour", "09:38", Coordinate::new(55.6796, 12.5945)),
];

#[derive(Default)]
pub(super) struct State {
    selected: usize,
    style: usize,
    locked: bool,
    following: bool,
    centered: bool,
    finding: bool,
    position: Option<Coordinate>,
    revision: u32,
    status: String,
}

pub(super) enum Msg {
    SelectStop(usize),
    MapStyle(usize),
    Gestures(bool),
    ShowRoute,
    FindMe,
    Follow(bool),
    LocationPermission(LocationPermission),
    LocationFound(u32, Result<Coordinate, LocationError>),
    PositionChanged(Result<Coordinate, LocationError>),
}

fn message(msg: Msg) -> AppMsg {
    AppMsg::RouteMap(msg)
}

pub(super) fn open(s: &mut State, commands: &mut Commands<AppMsg>) {
    s.following = false;
    s.centered = false;
    s.finding = false;
    s.position = None;
    s.revision = s.revision.wrapping_add(1);
    commands.location_permission(|status| message(Msg::LocationPermission(status)));
}

pub(super) fn update(s: &mut State, msg: Msg, commands: &mut Commands<AppMsg>) {
    match msg {
        Msg::SelectStop(index) => s.selected = index,
        Msg::MapStyle(style) => s.style = style,
        Msg::Gestures(enabled) => s.locked = !enabled,
        Msg::ShowRoute => {
            s.following = false;
            s.centered = false;
            s.finding = false;
            s.revision = s.revision.wrapping_add(1);
            s.status.clear();
        }
        Msg::LocationPermission(permission) => {
            s.status = match permission {
                LocationPermission::Denied => "Allow location in Settings to see your position.",
                LocationPermission::NotDetermined => "Find me asks for your location.",
                LocationPermission::Granted => "Location access allowed",
            }
            .into();
        }
        Msg::FindMe => {
            s.finding = true;
            s.status = "Finding your position…".into();
            let revision = s.revision;
            commands.location(Duration::from_secs(15), move |result| {
                message(Msg::LocationFound(revision, result))
            });
        }
        Msg::LocationFound(revision, result) => {
            if s.revision == revision {
                s.finding = false;
                show_position(s, result);
            }
        }
        Msg::Follow(on) => {
            s.following = on;
            s.centered = on;
            s.status = if on {
                "Waiting for your position…"
            } else {
                ""
            }
            .into();
        }
        Msg::PositionChanged(result) => show_position(s, result),
    }
}

fn show_position(s: &mut State, result: Result<Coordinate, LocationError>) {
    s.centered = result.is_ok();
    match result {
        Ok(position) => {
            s.position = Some(position);
            s.status = if s.following {
                "Following your position"
            } else {
                "Position found"
            }
            .into();
        }
        Err(error) => {
            s.following = false;
            s.position = None;
            s.status = error.to_string();
        }
    }
}

pub(super) fn view(s: &State, v: &mut View<AppMsg>) {
    if s.following {
        v.watch_location(|position| message(Msg::PositionChanged(position)));
    }
    let style = platform! {
        ios => if s.style == 0 { MapStyle::Muted } else { MapStyle::Satellite },
        android => MapStyle::Url(if s.style == 0 {
            "https://tiles.openfreemap.org/styles/positron"
        } else {
            "asset://satellite.json"
        }.into()),
    };
    let [start, museum, end] = STOPS.map(|stop| stop.2);
    let camera = if s.centered {
        MapCamera::Follow
    } else {
        MapCamera::Fit {
            points: vec![start, museum, end],
            insets: Insets {
                top: 40.0,
                start: 42.0,
                bottom: 56.0,
                end: 42.0,
            },
            revision: s.revision,
        }
    };
    v.scroll(|v| {
        v.map(style, |map| {
            map.line(MapLine::new(
                [start, Coordinate::new(55.6754, 12.5683), museum],
                Color::rgb(0x1759c7),
                5.0,
            ));
            map.line(
                MapLine::new(
                    [museum, Coordinate::new(55.6802, 12.5863), end],
                    Color::rgb(0xac4800),
                    4.0,
                )
                .dashes([8.0, 4.0]),
            );
            for (index, (stop, time, point)) in STOPS.into_iter().enumerate() {
                let selected = index == s.selected;
                map.marker(stop, point, |v| {
                    v.label((index + 1).to_string())
                        .weight(Weight::Semibold)
                        .color(if selected {
                            Color::OnAccent
                        } else {
                            Color::Primary
                        });
                })
                .padding_xy(15.0, 10.0)
                .radius(24.0)
                .background(if selected {
                    Color::Accent
                } else {
                    Color::Background
                })
                .accessibility(format!("{stop}, {time}"))
                .on_tap(message(Msg::SelectStop(index)));
            }
            if let Some(position) = s.position {
                map.user_position(position);
            }
        })
        .key("line-4")
        .height(320.0)
        .camera(camera)
        .gestures(!s.locked);
        v.column(|v| {
            let (stop, time, _) = STOPS[s.selected];
            v.row(|v| {
                v.label(stop).weight(Weight::Semibold);
                v.spacer();
                v.label(time).weight(Weight::Medium);
            });
            v.label("Line 4 · Central Station to Harbour")
                .color(Color::Secondary)
                .style(TextStyle::Callout);
            v.picker("Map style", ["Muted", "Satellite"], s.style, |index| {
                message(Msg::MapStyle(index))
            })
            .segmented();
            v.row(|v| {
                v.button("Find me", message(Msg::FindMe))
                    .enabled(!s.finding && !s.following);
                v.button("Whole route", message(Msg::ShowRoute))
                    .style(ButtonStyle::Tonal);
            });
            v.toggle("Follow me", s.following, |on| message(Msg::Follow(on)))
                .enabled(!s.finding);
            v.toggle("Map gestures", !s.locked, |on| message(Msg::Gestures(on)));
            if !s.status.is_empty() {
                v.label(&s.status)
                    .style(TextStyle::Callout)
                    .color(Color::Secondary);
            }
        })
        .spacing(12.0)
        .padding(16.0);
    })
    .spacing(0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{Reply, Tester};

    #[test]
    fn route_map_follows_until_the_screen_closes() {
        let mut app = Tester::new(crate::app());
        app.tap("route-map");
        app.reply(Reply::LocationPermission(LocationPermission::NotDetermined));
        app.tap("Museum Square");
        assert!(app.shows("09:24"));
        app.pick("Map style", 1);
        app.set_toggle("Map gestures", false);
        let map = app.map("line-4").unwrap();
        assert!(!map.gestures);
        assert_eq!(map.style, MapStyle::Satellite);
        assert_eq!(map.lines[1].dashes, [8.0, 4.0]);
        app.tap("Find me");
        app.reply(Reply::Location(Err(LocationError::Timeout)));
        assert!(app.shows("Location request timed out"));
        app.tap("Find me");
        app.reply(Reply::Location(Ok(STOPS[0].2)));
        assert_eq!(app.map("line-4").unwrap().camera, Some(MapCamera::Follow));
        assert!(!app.is_watching_location());
        app.set_toggle("Follow me", true);
        let at = STOPS[1].2;
        app.location(Ok(at));
        assert_eq!(app.map("line-4").unwrap().user_position, Some(at));
        assert_eq!(app.map("line-4").unwrap().camera, Some(MapCamera::Follow));
        app.tap("Whole route");
        assert!(!app.is_watching_location());
        app.set_toggle("Follow me", true);
        app.go_back();
        assert!(!app.is_watching_location());
    }
}
