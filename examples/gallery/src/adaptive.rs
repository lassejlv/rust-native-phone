use rust_native_phone::{
    Color, Icon, NavigationBuilder, Size, SplitPane, TextStyle, View, WindowMetrics,
};

use crate::state::{Msg, Page};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Window,
    SafeArea,
    Screen,
}

impl Metric {
    fn title(self) -> &'static str {
        match self {
            Self::Window => "Window",
            Self::SafeArea => "Safe area",
            Self::Screen => "Screen",
        }
    }

    fn size(self, m: WindowMetrics) -> Size {
        match self {
            Self::Window => m.window,
            Self::SafeArea => m.available(),
            Self::Screen => m.screen,
        }
    }
}

pub fn view(
    selection: Option<Metric>,
    v: &mut View<Msg>,
    home: impl FnOnce(&mut NavigationBuilder<Msg>),
) {
    let metrics = v.window();
    let split = metrics.is_some_and(WindowMetrics::is_split);
    let selected = selection.unwrap_or(Metric::Window);
    let pane = if selection.is_some() {
        SplitPane::Detail
    } else {
        SplitPane::Primary
    };
    v.split_view(
        pane,
        |from| match from {
            SplitPane::Primary => Msg::Back,
            SplitPane::Detail => Msg::Metric(None),
        },
        |nav| {
            home(nav);
            nav.screen(Page::Adaptive.title(), |v| {
                v.list(|list| {
                    list.section(if split { "Two panes" } else { "One pane" }, |rows| {
                        for metric in [Metric::Window, Metric::SafeArea, Metric::Screen] {
                            let row = rows
                                .row(metric.title(), |v| {
                                    v.column(|v| {
                                        v.label(metric.title());
                                        if let Some(metrics) = metrics {
                                            v.label(dimensions(metric.size(metrics)))
                                                .style(TextStyle::Callout)
                                                .color(Color::Secondary);
                                        }
                                    })
                                    .spacing(2.0);
                                    if split && metric == selected {
                                        v.icon(Icon::Check)
                                            .color(Color::Accent)
                                            .accessibility("Selected");
                                    }
                                })
                                .on_tap(Msg::Metric(Some(metric)));
                            if !split {
                                row.chevron();
                            }
                        }
                    })
                    .footer(
                        "Rotate the device or resize the window to see the measurements change.",
                    );
                });
            });
        },
        |nav| {
            nav.screen(selected.title(), |v| {
                if let Some(metrics) = metrics {
                    v.scroll(|v| detail(v, selected, metrics))
                        .padding(20.0)
                        .spacing(20.0);
                }
            });
        },
    );
}

fn dimensions(size: Size) -> String {
    let unit = rust_native_phone::platform! { ios => "pt", android => "dp" };
    format!("{:.0} × {:.0} {unit}", size.width, size.height)
}

fn detail(v: &mut View<Msg>, metric: Metric, m: WindowMetrics) {
    v.label(dimensions(metric.size(m))).style(TextStyle::Title);
    match metric {
        Metric::Window => {
            v.adaptive_stack(900.0, |v| {
                for (axis, class) in [("Width", m.width_class), ("Height", m.height_class)] {
                    v.column(|v| {
                        v.label(axis).color(Color::Secondary);
                        v.label(format!("{class:?}")).style(TextStyle::Headline);
                    });
                }
            })
            .spacing(16.0);
        }
        Metric::SafeArea => {
            let area = m.safe_area;
            v.label("Space kept clear for system bars and cutouts")
                .color(Color::Secondary);
            for (edge, inset) in [
                ("Top", area.top),
                ("Start", area.start),
                ("Bottom", area.bottom),
                ("End", area.end),
            ] {
                v.row(|v| {
                    v.label(edge);
                    v.spacer();
                    v.label(format!("{inset:.1}"));
                });
            }
        }
        Metric::Screen => {
            v.label(format!(
                "This window uses {:.0}% of the screen width.",
                100.0 * m.window.width / m.screen.width
            ))
            .color(Color::Secondary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, Insets, SizeClass, Tester};

    #[test]
    fn the_selected_measurement_follows_multitasking_and_back() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        let tablet = WindowMetrics {
            screen: Size::new(1024.0, 768.0),
            window: Size::new(1024.0, 768.0),
            safe_area: Insets {
                top: 24.0,
                bottom: 20.0,
                ..Insets::default()
            },
            width_class: rust_native_phone::platform! {
                ios => SizeClass::Regular, android => SizeClass::Expanded,
            },
            height_class: rust_native_phone::platform! {
                ios => SizeClass::Regular, android => SizeClass::Medium,
            },
        };
        app.resize(tablet);
        app.tap("Adaptive layout");
        assert!(app.is_split());
        assert!(app.shows("Two panes"));
        app.tap("Safe area");
        assert!(app.shows(&dimensions(Size::new(1024.0, 724.0))));
        app.resize(WindowMetrics {
            window: Size::new(375.0, 768.0),
            width_class: SizeClass::Compact,
            ..tablet
        });
        assert!(!app.is_split());
        assert!(app.shows(&dimensions(Size::new(375.0, 724.0))));
        assert!(app.shows("Bottom"));
        app.go_back();
        assert!(app.shows("One pane"));
        assert!(!app.shows("Bottom"));
        app.tap("Screen");
        assert!(app.shows("This window uses 37% of the screen width."));
        app.resize(tablet);
        assert!(app.shows("This window uses 100% of the screen width."));
        app.go_back();
        assert_eq!(app.state().open, None);
    }
}
