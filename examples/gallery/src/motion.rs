use rust_native_phone::{Align, Animation, Color, Icon, Pressed, TextStyle, View, Weight};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct Demo {
    expanded: bool,
    loading: bool,
}

#[derive(Debug)]
pub enum Msg {
    ToggleValue,
    SetLoading(bool),
}

impl Demo {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::ToggleValue => self.expanded = !self.expanded,
            Msg::SetLoading(on) => self.loading = on,
        }
    }

    pub fn view(&self, v: &mut View<AppMsg>) {
        let value = if self.expanded { 80 } else { 20 };
        v.row(|v| {
            v.label("Capacity").style(TextStyle::Headline);
            v.spacer();
            v.number(value)
                .key("capacity")
                .style(TextStyle::Title)
                .weight(Weight::Semibold)
                .animate(Animation::Spring)
                .accessibility(format!("{value} percent"));
            v.label("%");
        });
        v.column(|v| {
            v.column(|_| {})
                .key("capacity-bar")
                .width(value as f32 * 2.5)
                .height(10.0)
                .radius(5.0)
                .background(Color::Accent)
                .opacity(if self.expanded { 1.0 } else { 0.6 })
                .animate(Animation::Spring);
        })
        .align(Align::Start);
        v.row(|v| {
            v.icon(Icon::Refresh).color(Color::Accent);
            v.label("Change capacity").weight(Weight::Medium);
        })
        .accessibility("Change capacity")
        .padding_xy(0.0, 12.0)
        .on_tap(AppMsg::Motion(Msg::ToggleValue))
        .pressed(Pressed::Scale);
        if self.expanded {
            v.label("Almost full")
                .key("capacity-warning")
                .transition(Animation::EaseOut);
        }
        v.column(|v| {
            v.divider();
            v.toggle("Loading", self.loading, |on| {
                AppMsg::Motion(Msg::SetLoading(on))
            });
            if self.loading {
                v.placeholder()
                    .key("loading-bar")
                    .transition(Animation::EaseOut);
            }
        })
        .key("loading-controls")
        .spacing(16.0)
        .animate(Animation::Spring);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, Tester};

    #[test]
    fn motion_and_transitions_follow_the_new_state_immediately() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Motion");
        assert_eq!(app.motion("capacity-bar").unwrap().opacity, 0.6);
        app.tap("Change capacity");
        assert_eq!(app.motion("capacity").unwrap().number, Some(80));
        assert_eq!(
            app.motion("capacity-warning").unwrap().transition,
            Some(Animation::EaseOut)
        );
        app.tap("Change capacity");
        assert!(app.motion("capacity-warning").is_none());
        app.set_toggle("Loading", true);
        let loading = app.motion("loading-bar").unwrap();
        assert!(loading.pulse);
        assert!(!loading.reduced().pulse);
        app.set_toggle("Loading", false);
        assert!(app.motion("loading-bar").is_none());
    }
}
