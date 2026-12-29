use rust_native_phone::{
    Align, Bar, ButtonStyle, Color, Detent, Icon, NativeView, TextStyle, View, Weight, android,
    host, ios,
};

use crate::state::Msg;

#[derive(Debug, Default)]
pub struct State {
    height: usize,
    item: u32,
    pinned: bool,
    modal: bool,
    cover: bool,
}

#[derive(Debug)]
pub enum Message {
    ResizeSheet(usize),
    SelectItem(u32),
    TogglePin,
    ShowSheet(bool),
    ShowCover(bool),
}

impl State {
    pub fn update(&mut self, msg: Message) {
        match msg {
            Message::ResizeSheet(index) => self.height = index,
            Message::SelectItem(item) => self.item = item,
            Message::TogglePin => self.pinned = !self.pinned,
            Message::ShowSheet(open) => self.modal = open,
            Message::ShowCover(open) => self.cover = open,
        }
    }
}

pub fn view(s: &State, v: &mut View<Msg>) {
    use Message::{ResizeSheet, SelectItem, ShowCover, ShowSheet, TogglePin};
    v.layers(|v| {
        v.scroll(|v| {
            for item in 1..=24 {
                v.row(|v| {
                    v.icon(if item == s.item {
                        Icon::CircleCheck
                    } else {
                        Icon::Circle
                    });
                    v.label(format!("Item {item}"));
                })
                .padding_xy(20.0, 12.0)
                .on_tap(Msg::Layers(SelectItem(item)));
            }
        })
        .spacing(2.0)
        .ignore_safe_area()
        .key("items");
        v.row(|v| {
            v.label(if s.pinned { "Pinned" } else { "Not pinned" });
            v.spacer();
            v.native(pin_switch(s.pinned))
                .key("pin-switch")
                .accessibility("Pin selection")
                .width(64.0)
                .height(44.0)
                .on_event(|_| Msg::Layers(TogglePin));
        })
        .padding_xy(20.0, 4.0)
        .background(Color::Surface)
        .pin(Bar::Top)
        .key("pin-bar");
        if s.pinned {
            v.column(|v| {
                v.icon(Icon::Bookmark);
            })
            .padding(12.0)
            .radius(16.0)
            .background(Color::Surface)
            .layer(Align::End, Align::Center)
            .key("bookmark");
        }
        v.row(|v| {
            v.button("Custom height", Msg::Layers(ShowSheet(true)))
                .style(ButtonStyle::Plain);
            v.spacer();
            v.button("Full screen", Msg::Layers(ShowCover(true)))
                .style(ButtonStyle::Plain);
        })
        .padding_xy(16.0, 6.0)
        .background(Color::Background)
        .pin(Bar::Bottom)
        .key("present-bar");
        v.drag_sheet(
            [124, 240, 380],
            s.height,
            |i| Msg::Layers(ResizeSheet(i)),
            |v| {
                v.column(|v| {
                    let selection = if s.item == 0 {
                        "Select an item".to_owned()
                    } else {
                        format!("Selected item {}", s.item)
                    };
                    v.label(selection)
                        .style(TextStyle::Headline)
                        .weight(Weight::Medium);
                    v.label(format!("Height {} of 3", s.height + 1))
                        .color(Color::Secondary);
                    v.label(
                        "Drag the handle, then try scrolling and selecting items behind the sheet.",
                    );
                    v.button("Toggle pin", Msg::Layers(TogglePin))
                        .style(ButtonStyle::Tonal);
                })
                .padding_xy(20.0, 4.0)
                .spacing(12.0);
            },
        )
        .key("inspector");
    });
    if s.modal {
        v.sheet(Msg::Layers(ShowSheet(false)), |v| {
            v.label("240 points").style(TextStyle::Title);
            v.button("Close", Msg::Layers(ShowSheet(false)));
        })
        .detent(Detent::Height(240));
    }
    if s.cover {
        v.full_screen_cover(|v| {
            v.label("Full-screen cover").style(TextStyle::Title);
            v.label("Only the Done button closes this page.");
            v.spacer();
            v.button("Done", Msg::Layers(ShowCover(false)));
        });
    }
}

ios! {
    fn pin_switch(on: bool) -> NativeView {
        use block2::RcBlock;
        use rust_native_phone::ios::{
            native_view_with_update, objc2::rc::Retained,
            objc2_ui_kit::{UIAction, UIControlEvents, UISwitch},
        };
        native_view_with_update(|mtm, events| {
            let switch = UISwitch::new(mtm);
            let change = RcBlock::new(move |_: std::ptr::NonNull<UIAction>| events.send("click"));
            // SAFETY: UIKit copies the block and invokes it on the main thread.
            let action = unsafe { UIAction::actionWithHandler(RcBlock::as_ptr(&change), mtm) };
            switch.addAction_forControlEvents(&action, UIControlEvents::ValueChanged);
            Retained::into_super(Retained::into_super(switch))
        }, move |view| {
            if let Some(switch) = view.downcast_ref::<UISwitch>() {
                switch.setOn(on);
            }
        })
    }
}

android! {
    fn pin_switch(on: bool) -> NativeView {
        use jni::{JValue, jni_sig, jni_str};
        use rust_native_phone::android::native_view_with_update;

        native_view_with_update(|env, context, events| {
            let switch = env.new_object(
                jni_str!("android/widget/Switch"), jni_sig!("(Landroid/content/Context;)V"),
                &[JValue::Object(context)],
            )?;
            env.call_method(&switch, jni_str!("setOnClickListener"),
                jni_sig!("(Landroid/view/View$OnClickListener;)V"), &[JValue::Object(events)])?;
            Ok(switch)
        }, move |env, view| {
            env.call_method(view, jni_str!("setChecked"), jni_sig!("(Z)V"), &[JValue::Bool(on)])?;
            Ok(())
        })
    }
}

host! {
    fn pin_switch(_: bool) -> NativeView {
        NativeView::placeholder()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, Tester};

    #[test]
    fn sheet_keeps_its_selection_and_the_background_accepts_taps() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap(state::Page::Layers.title());
        assert!(app.layer("items").unwrap().ignore_safe_area);
        assert_eq!(app.layer("pin-bar").unwrap().bar, Some(Bar::Top));
        assert_eq!(app.layer("present-bar").unwrap().bar, Some(Bar::Bottom));
        app.drag_sheet("inspector", 1);
        app.tap("Item 3");
        assert!(app.shows("Selected item 3"));
        assert!(app.shows("Height 2 of 3"));
        app.native_event("pin-switch", "click");
        assert!(app.shows("Pinned"));
        assert_eq!(app.layer("bookmark").unwrap().horizontal, Align::End);
        app.tap("Toggle pin");
        assert!(app.layer("bookmark").is_none());
        app.tap("Custom height");
        assert_eq!(app.sheet_detent(), Some(Detent::Height(240)));
        app.dismiss_sheet();
        assert!(!app.shows("240 points"));
        app.tap("Full screen");
        app.dismiss_sheet();
        app.go_back();
        assert!(!app.shows("Selected item 3"));
        assert!(app.shows("Full-screen cover"));
        app.tap("Done");
        assert!(!app.shows("Full-screen cover"));
    }
}
