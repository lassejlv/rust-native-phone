use rust_native_phone::{
    ButtonStyle, Color, Coordinate, Icon, Insets, LocationFix, MapCamera, MapGestures, MapStyle,
    MarkerAnchor, View, platform,
};

use crate::state::Msg::{self, MapControls};

#[derive(Debug, Default)]
pub struct Demo {
    selected: usize,
    revision: u32,
    rotate: bool,
    hide_compass: bool,
    #[cfg(not(target_os = "android"))]
    style: usize,
    #[cfg(not(target_os = "android"))]
    places: bool,
}

#[derive(Debug)]
pub enum Edit {
    Select(usize),
    Recenter,
    Rotate(bool),
    Compass(bool),
    #[cfg(not(target_os = "android"))]
    Style(usize),
    #[cfg(not(target_os = "android"))]
    Places(bool),
}

impl Demo {
    pub fn update(&mut self, edit: Edit) {
        match edit {
            Edit::Select(index) => self.selected = index,
            Edit::Recenter => self.revision = self.revision.wrapping_add(1),
            Edit::Rotate(on) => self.rotate = on,
            Edit::Compass(on) => self.hide_compass = !on,
            #[cfg(not(target_os = "android"))]
            Edit::Style(index) => self.style = index,
            #[cfg(not(target_os = "android"))]
            Edit::Places(on) => self.places = on,
        }
    }

    pub fn view(&self, v: &mut View<Msg>) {
        let samples = [
            LocationFix::new(Coordinate::new(37.770, -122.485), Some(18.0)),
            LocationFix::new(Coordinate::new(37.771, -122.473), None),
        ];
        let style = platform! {
            ios => match self.style {
                1 => MapStyle::Muted,
                2 => MapStyle::Hybrid,
                _ => MapStyle::Standard,
            },
            android => MapStyle::Url("https://tiles.openfreemap.org/styles/positron".into()),
        };
        let map = v
            .map(style, |map| {
                for (i, sample) in samples.iter().enumerate() {
                    let name = format!("Sample {}", i + 1);
                    map.anchored_marker(&name, sample.coordinate, MarkerAnchor::Bottom, |v| {
                        v.icon(platform! {
                            ios => Icon::Symbol("mappin"),
                            android => Icon::Location,
                            host => Icon::Location,
                        })
                        .size(44.0)
                        .color(if self.selected == i {
                            Color::Accent
                        } else {
                            Color::Secondary
                        });
                    })
                    .accessibility(name)
                    .on_tap(MapControls(Edit::Select(i)));
                }
            })
            .key("sample-map")
            .height(300.0)
            .camera(MapCamera::Fit {
                points: samples.map(|sample| sample.coordinate).into(),
                insets: Insets {
                    top: 60.0,
                    start: 52.0,
                    bottom: 36.0,
                    end: 52.0,
                },
                revision: self.revision,
            })
            .gestures(MapGestures {
                rotate: self.rotate,
                pitch: self.rotate,
                ..Default::default()
            })
            .shows_compass(!self.hide_compass);
        #[cfg(not(target_os = "android"))]
        map.shows_scale(true).shows_points_of_interest(self.places);
        #[cfg(target_os = "android")]
        let _ = map;
        let accuracy = match samples[self.selected].horizontal_accuracy_meters {
            Some(meters) => format!("Accuracy: {meters} m"),
            None => "Accuracy unknown".into(),
        };
        v.label(format!("Sample {} · {accuracy}", self.selected + 1));
        v.button("Show both pins", MapControls(Edit::Recenter))
            .style(ButtonStyle::Tonal);
        #[cfg(not(target_os = "android"))]
        {
            v.picker(
                "Map style",
                ["Standard", "Muted", "Hybrid"],
                self.style,
                |i| MapControls(Edit::Style(i)),
            )
            .segmented();
            v.toggle("Points of interest", self.places, |on| {
                MapControls(Edit::Places(on))
            });
        }
        v.toggle("Rotate and tilt", self.rotate, |on| {
            MapControls(Edit::Rotate(on))
        });
        v.toggle("Compass", !self.hide_compass, |on| {
            MapControls(Edit::Compass(on))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{App, Tester};

    #[test]
    fn samples_are_tappable_without_location_access() {
        let mut app = Tester::new(App::new(
            crate::state::State::default(),
            crate::pages::app,
            crate::state::update,
        ));
        app.tap("Map controls");
        assert!(app.shows("Sample 1 · Accuracy: 18 m"));
        app.tap("Sample 2");
        assert!(app.shows("Sample 2 · Accuracy unknown"));
        assert!(!app.is_watching_location());
        assert!(app.take_effects().is_empty());
        app.set_toggle("Rotate and tilt", true);
        app.tap("Show both pins");
        let map = app.map("sample-map").unwrap();
        assert!(map.gesture_options.pitch && map.gesture_options.rotate);
        assert!(matches!(
            map.camera,
            Some(MapCamera::Fit { revision: 1, .. })
        ));
    }
}
