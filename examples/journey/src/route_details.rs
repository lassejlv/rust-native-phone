use rust_native_phone::{
    Align, Bar, ButtonStyle, Color, Detent, Icon, NativeView, TextAlign, TextStyle, View, Weight,
    android, host, ios,
};

use super::Msg;

struct Stop {
    time: &'static str,
    name: &'static str,
    action: &'static str,
    note: &'static str,
}

const STOPS: [Stop; 3] = [
    Stop {
        time: "09:12",
        name: "Central Station",
        action: "Board line 4",
        note: "Use the east entrance for the lift to platform 2.",
    },
    Stop {
        time: "09:24",
        name: "Museum Square",
        action: "Stay on board",
        note: "The next stop is Harbour. No change is needed.",
    },
    Stop {
        time: "09:38",
        name: "Harbour",
        action: "Get off",
        note: "The waterfront exit leads to the ferry pier.",
    },
];

#[derive(Default)]
pub struct State {
    selected: usize,
    height: usize,
    saved: bool,
    stop_info: bool,
    travel_card: bool,
}

pub enum Message {
    SelectStop(usize),
    ResizeDetails(usize),
    ToggleSaved,
    ShowStopInfo(bool),
    ShowTravelCard(bool),
}

use Message::{ResizeDetails, SelectStop, ShowStopInfo, ShowTravelCard, ToggleSaved};
use Msg::RouteDetails;

impl State {
    pub fn update(&mut self, msg: Message) {
        match msg {
            SelectStop(index) => self.selected = index,
            ResizeDetails(index) => self.height = index,
            ToggleSaved => self.saved = !self.saved,
            ShowStopInfo(open) => self.stop_info = open,
            ShowTravelCard(open) => self.travel_card = open,
        }
    }
}

pub fn view(s: &State, v: &mut View<Msg>) {
    let stop = &STOPS[s.selected];
    v.layers(|v| {
        v.scroll(|v| {
            for (index, stop) in STOPS.iter().enumerate() {
                let selected = index == s.selected;
                v.row(|v| {
                    v.label(stop.time).weight(Weight::Medium);
                    v.icon(if selected {
                        Icon::CircleCheck
                    } else {
                        Icon::Circle
                    })
                    .color(if selected {
                        Color::Accent
                    } else {
                        Color::Tertiary
                    });
                    v.column(|v| {
                        v.label(stop.name).weight(Weight::Medium);
                        v.label(stop.action)
                            .style(TextStyle::Callout)
                            .color(Color::Secondary);
                    })
                    .spacing(4.0);
                })
                .spacing(14.0)
                .padding_xy(16.0, 18.0)
                .background(if selected {
                    Color::Surface
                } else {
                    Color::Clear
                })
                .radius(16.0)
                .key(stop.name)
                .on_tap(RouteDetails(SelectStop(index)));
            }
        })
        .padding(12.0)
        .spacing(4.0)
        .ignore_safe_area();
        v.row(|v| {
            v.label("Line 4 · Harbour").weight(Weight::Medium);
            v.spacer();
            v.label("26 min").color(Color::Secondary);
        })
        .padding_xy(20.0, 16.0)
        .background(Color::Background)
        .pin(Bar::Top);
        v.row(|v| {
            let title = if s.saved { "Saved" } else { "Save trip" };
            v.native(save_button(title))
                .key("save-trip")
                .accessibility(title)
                .width(116.0)
                .height(48.0)
                .on_event(|_| RouteDetails(ToggleSaved));
            v.spacer();
            v.button("Travel card", RouteDetails(ShowTravelCard(true)));
        })
        .padding_xy(16.0, 8.0)
        .background(Color::Background)
        .pin(Bar::Bottom);
        v.drag_sheet(
            [154, 266, 400],
            s.height,
            |i| RouteDetails(ResizeDetails(i)),
            |v| {
                v.column(|v| {
                    v.row(|v| {
                        v.label(stop.name)
                            .style(TextStyle::Headline)
                            .weight(Weight::Medium);
                        v.spacer();
                        v.label(stop.time);
                    });
                    v.button("Stop information", RouteDetails(ShowStopInfo(true)))
                        .style(ButtonStyle::Plain);
                    v.label(stop.note).color(Color::Secondary);
                    v.divider();
                    v.label("Next stops").weight(Weight::Medium);
                    for next in &STOPS[s.selected + 1..] {
                        v.row(|v| {
                            v.label(next.time).color(Color::Secondary);
                            v.label(next.name);
                        });
                    }
                    if s.selected + 1 == STOPS.len() {
                        v.label("End of the line").color(Color::Secondary);
                    }
                })
                .padding_xy(20.0, 8.0)
                .spacing(14.0);
            },
        )
        .key("stop-details");
    });
    if s.stop_info {
        v.sheet(RouteDetails(ShowStopInfo(false)), |v| {
            v.label(stop.name)
                .style(TextStyle::Title)
                .weight(Weight::Medium);
            v.label(stop.note);
            v.button("Close", RouteDetails(ShowStopInfo(false)));
        })
        .detent(Detent::Height(260));
    }
    if s.travel_card {
        v.full_screen_cover(|v| {
            v.layers(|v| {
                v.column(|v| {
                    v.label("Line 4 · 26 min")
                        .align(TextAlign::Center)
                        .color(Color::Secondary);
                    v.label("09:12")
                        .align(TextAlign::Center)
                        .style(TextStyle::Display);
                    v.label("Central Station").align(TextAlign::Center);
                    v.divider();
                    v.label("09:38")
                        .align(TextAlign::Center)
                        .style(TextStyle::Display);
                    v.label("Harbour").align(TextAlign::Center);
                })
                .padding(24.0)
                .spacing(16.0)
                .layer(Align::Fill, Align::Center)
                .key("travel-times");
                v.column(|v| {
                    v.button("Done", RouteDetails(ShowTravelCard(false)));
                })
                .padding(16.0)
                .pin(Bar::Bottom);
            });
        });
    }
}

ios! {
    fn save_button(title: &'static str) -> NativeView {
        use block2::RcBlock;
        use rust_native_phone::ios::{
            native_view_with_update,
            objc2::rc::Retained,
            objc2_foundation::NSString,
            objc2_ui_kit::{UIAction, UIButton, UIButtonType, UIControlEvents, UIControlState},
        };
        native_view_with_update(|mtm, events| {
            let button = UIButton::buttonWithType(UIButtonType::System, mtm);
            let click = RcBlock::new(move |_: std::ptr::NonNull<UIAction>| events.send("click"));
            // SAFETY: UIKit copies the block and invokes it on the main thread.
            let action = unsafe { UIAction::actionWithHandler(RcBlock::as_ptr(&click), mtm) };
            button.addAction_forControlEvents(&action, UIControlEvents::TouchUpInside);
            Retained::into_super(Retained::into_super(button))
        }, move |view| {
            if let Some(button) = view.downcast_ref::<UIButton>() {
                button.setTitle_forState(Some(&NSString::from_str(title)), UIControlState::Normal);
            }
        })
    }
}

android! {
    fn save_button(title: &'static str) -> NativeView {
        use jni::{JValue, jni_sig, jni_str};
        use rust_native_phone::android::native_view_with_update;

        native_view_with_update(|env, context, events| {
            let button = env.new_object(
                jni_str!("android/widget/Button"), jni_sig!("(Landroid/content/Context;)V"),
                &[JValue::Object(context)],
            )?;
            env.call_method(&button, jni_str!("setOnClickListener"),
                jni_sig!("(Landroid/view/View$OnClickListener;)V"), &[JValue::Object(events)])?;
            Ok(button)
        }, move |env, view| {
            let text = env.new_string(title)?;
            env.call_method(view, jni_str!("setText"), jni_sig!("(Ljava/lang/CharSequence;)V"),
                &[JValue::Object(&text)])?;
            Ok(())
        })
    }
}

host! {
    fn save_button(_: &'static str) -> NativeView {
        NativeView::placeholder()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::Tester;

    #[test]
    fn stop_selection_and_saved_state_survive_presentations() {
        let mut app = Tester::new(crate::app());
        app.tap("route-details");
        app.drag_sheet("stop-details", 1);
        app.tap("Museum Square");
        assert!(app.shows(STOPS[1].note));
        app.native_event("save-trip", "click");
        assert!(app.state().route_details.saved);
        app.tap("Stop information");
        assert_eq!(app.sheet_detent(), Some(Detent::Height(260)));
        app.dismiss_sheet();
        app.tap("Travel card");
        app.dismiss_sheet();
        assert_eq!(app.layer("travel-times").unwrap().vertical, Align::Center);
        app.tap("Done");
        assert!(app.layer("travel-times").is_none());
        assert_eq!(app.state().route_details.height, 1);
        app.native_event("Saved", "click");
        assert!(!app.state().route_details.saved);
    }
}
