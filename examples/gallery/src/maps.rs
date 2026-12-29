use std::time::Duration;

use rust_native_phone::{
    ButtonStyle, Color, Commands, Coordinate, Insets, LocationError, LocationPermission, MapCamera,
    MapLine, MapStyle, TextStyle, View, platform,
};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct State {
    satellite: bool,
    locked: bool,
    following: bool,
    centered: bool,
    position: Option<Coordinate>,
    revision: u32,
    status: String,
}

#[derive(Debug)]
pub enum Msg {
    Marker(&'static str),
    Satellite(bool),
    Locked(bool),
    FitRoute,
    CheckPermission,
    Permission(LocationPermission),
    Locate,
    Located(Result<Coordinate, LocationError>),
    Follow(bool),
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<AppMsg>) {
    match msg {
        Msg::Marker(name) => s.status = format!("Selected {name}"),
        Msg::Satellite(on) => s.satellite = on,
        Msg::Locked(on) => s.locked = on,
        Msg::FitRoute => {
            s.following = false;
            s.centered = false;
            s.revision = s.revision.wrapping_add(1);
        }
        Msg::CheckPermission => commands.location_permission(|p| AppMsg::Maps(Msg::Permission(p))),
        Msg::Permission(p) => {
            s.status = match p {
                LocationPermission::Granted => "Location allowed",
                LocationPermission::Denied => "Location denied",
                LocationPermission::NotDetermined => "Not requested yet",
            }
            .into();
        }
        Msg::Locate => {
            s.status = "Locating…".into();
            commands.location(Duration::from_secs(12), |result| {
                AppMsg::Maps(Msg::Located(result))
            });
        }
        Msg::Located(Ok(point)) => {
            s.centered = true;
            s.position = Some(point);
            s.status = format!("{:.5}, {:.5}", point.latitude, point.longitude);
        }
        Msg::Located(Err(error)) => {
            s.following = false;
            s.centered = false;
            s.position = None;
            s.status = error.to_string();
        }
        Msg::Follow(on) => {
            s.following = on;
            s.centered = on;
        }
    }
}

pub fn view(s: &State, v: &mut View<AppMsg>) {
    if s.following {
        v.watch_location(|result| AppMsg::Maps(Msg::Located(result)));
    }
    let style = platform! {
        ios => if s.satellite { MapStyle::Satellite } else { MapStyle::Muted },
        android => MapStyle::Url(if s.satellite {
            "asset://satellite.json"
        } else {
            "https://tiles.openfreemap.org/styles/positron"
        }.into()),
    };
    let a = Coordinate::new(48.8583, 2.2945);
    let b = Coordinate::new(48.8642, 2.3146);
    let c = Coordinate::new(48.8607, 2.3376);
    v.map(style, |map| {
        map.line(MapLine::new([a, b], Color::rgb(0x1762ba), 6.0));
        map.line(MapLine::new([b, c], Color::rgb(0xa22a62), 4.0).dashes([8.0, 6.0]));
        for (name, point) in [("Tower", a), ("Museum", c)] {
            map.marker(name, point, |v| {
                v.label(name)
                    .style(TextStyle::Callout)
                    .color(Color::OnAccent);
            })
            .background(Color::Accent)
            .padding(12.0)
            .radius(22.0)
            .accessibility(name)
            .on_tap(AppMsg::Maps(Msg::Marker(name)));
        }
        if let Some(position) = s.position {
            map.user_position(position);
        }
    })
    .height(280.0)
    .key("gallery-map")
    .gestures(!s.locked)
    .camera(if s.centered {
        MapCamera::Follow
    } else {
        MapCamera::Fit {
            points: vec![a, b, c],
            insets: Insets {
                top: 32.0,
                start: 52.0,
                bottom: 48.0,
                end: 52.0,
            },
            revision: s.revision,
        }
    });
    v.label(if s.status.is_empty() {
        "Tap either marker"
    } else {
        &s.status
    })
    .color(Color::Secondary);
    v.toggle("Satellite", s.satellite, |on| {
        AppMsg::Maps(Msg::Satellite(on))
    });
    v.toggle("Lock map", s.locked, |on| AppMsg::Maps(Msg::Locked(on)));
    v.toggle("Follow me", s.following, |on| AppMsg::Maps(Msg::Follow(on)));
    v.button("Fit route", AppMsg::Maps(Msg::FitRoute))
        .style(ButtonStyle::Tonal);
    v.button("Locate once", AppMsg::Maps(Msg::Locate));
    v.button("Check permission", AppMsg::Maps(Msg::CheckPermission))
        .style(ButtonStyle::Plain);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{App, Reply, Tester};

    #[test]
    fn a_denial_stops_the_watch_and_leaves_markers_usable() {
        let mut app = Tester::new(App::new(
            crate::state::State::default(),
            crate::pages::app,
            crate::state::update,
        ));
        app.tap("Maps and location");
        app.tap("Check permission");
        app.reply(Reply::LocationPermission(LocationPermission::NotDetermined));
        assert!(app.shows("Not requested yet"));
        app.set_toggle("Follow me", true);
        assert!(app.is_watching_location());
        app.location(Err(LocationError::Denied));
        assert!(app.shows("Location access denied"));
        assert!(!app.is_watching_location());
        app.set_toggle("Lock map", true);
        app.tap("Tower");
        assert!(app.shows("Selected Tower"));
    }
}
