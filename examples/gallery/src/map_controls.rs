use rust_native_phone::{
    Align, ButtonStyle, Color, Coordinate, Icon, Insets, MapCamera, MapStyle, NavigationBuilder,
    View, platform,
};

use crate::state::{Msg as AppMsg, Page};

#[derive(Debug, Default)]
pub struct State {
    show_bar: bool,
    revision: u32,
}

#[derive(Debug)]
pub enum Msg {
    ToggleBar,
    Fit,
}

impl State {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::ToggleBar => self.show_bar = !self.show_bar,
            Msg::Fit => self.revision = self.revision.wrapping_add(1),
        }
    }

    pub fn screen(&self, nav: &mut NavigationBuilder<AppMsg>) {
        nav.screen(Page::MapControls.title(), |v| {
            v.layers(|v| {
                self.map(v);
                if !self.show_bar {
                    controls(v);
                }
            });
        })
        .navigation_bar_hidden(!self.show_bar)
        .action("Hide bar", AppMsg::MapControls(Msg::ToggleBar));
    }

    fn map(&self, v: &mut View<AppMsg>) {
        let style = platform! {
            ios => MapStyle::Muted,
            android => MapStyle::Url("https://tiles.openfreemap.org/styles/positron".into()),
        };
        let elm = Coordinate::new(55.8692, -4.2871);
        let ash = Coordinate::new(55.8764, -4.2918);
        v.map(style, |map| {
            for (name, point) in [("Elm", elm), ("Ash", ash)] {
                map.marker(name, point, |v| {
                    v.label(name).color(Color::Background);
                })
                .background(Color::Primary)
                .padding(10.0)
                .radius(16.0);
            }
        })
        .camera(MapCamera::Fit {
            points: vec![elm, ash],
            insets: Insets {
                top: 144.0,
                bottom: 88.0,
                start: 48.0,
                end: 48.0,
            },
            revision: self.revision,
        })
        .key("trees")
        .ignore_safe_area();
    }
}

fn controls(v: &mut View<AppMsg>) {
    let style = platform! {
        ios => ButtonStyle::Glass,
        android => ButtonStyle::Tonal,
    };
    v.row(|v| {
        v.button("", AppMsg::Back)
            .icon(platform! {
                ios => Icon::Symbol("chevron.backward"),
                android => Icon::Drawable("rnp_arrow_back"),
            })
            .style(style)
            .accessibility("Back")
            .width(48.0)
            .height(48.0);
        v.image("line-four.png")
            .width(32.0)
            .height(32.0)
            .tint(Color::Primary)
            .accessibility("Grove four");
    })
    .padding(12.0)
    .spacing(8.0)
    .key("leading")
    .layer(Align::Start, Align::Start);
    v.row(|v| {
        v.button("", AppMsg::MapControls(Msg::Fit))
            .icon(Icon::Location)
            .style(style)
            .accessibility("Fit markers")
            .width(48.0)
            .height(48.0);
        v.menu_button(
            "",
            [("Show navigation bar", AppMsg::MapControls(Msg::ToggleBar))],
        )
        .icon(Icon::More)
        .style(style)
        .accessibility("Map options")
        .width(48.0)
        .height(48.0);
    })
    .spacing(8.0)
    .padding(12.0)
    .key("trailing")
    .layer(Align::End, Align::Start);
}

#[cfg(test)]
mod tests {
    use rust_native_phone::{App, Tester};

    use super::*;

    #[test]
    fn controls_update_the_same_map_and_both_back_paths_return_to_gallery() {
        let mut app = Tester::new(App::new(
            crate::state::State::default(),
            crate::pages::app,
            crate::state::update,
        ));
        let title = Page::MapControls.title();
        app.tap(title);
        assert_eq!(app.navigation_bar_hidden(title), Some(true));
        assert!(app.layer("trees").unwrap().ignore_safe_area);
        for (key, side) in [("leading", Align::Start), ("trailing", Align::End)] {
            let layer = app.layer(key).unwrap();
            assert_eq!((layer.horizontal, layer.vertical), (side, Align::Start));
            assert!(!layer.ignore_safe_area);
        }
        app.tap("Fit markers");
        let camera = app.map("trees").unwrap().camera;
        assert!(matches!(camera, Some(MapCamera::Fit { revision: 1, .. })));
        app.choose_menu("Map options", "Show navigation bar");
        assert_eq!(app.navigation_bar_hidden(title), Some(false));
        assert!(app.layer("leading").is_none());
        app.tap("Hide bar");
        assert_eq!(app.map("trees").unwrap().camera, camera);
        app.go_back();
        assert_eq!(app.navigation_bar_hidden(title), None);
        assert_eq!(app.navigation_bar_hidden("Gallery"), Some(false));
        app.tap(title);
        app.tap("Back");
        assert_eq!(app.state().open, None);
    }
}
