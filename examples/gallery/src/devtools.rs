use rust_native_phone::{App, View};

use crate::{
    pages,
    state::{self, Msg, Page, State},
};

pub(crate) fn register(app: App<State, Msg>) -> App<State, Msg> {
    reload_buttons(app)
        .preview("buttons", || {
            reload_buttons(sample(Page::Buttons, pages::buttons))
        })
        .preview("choices", || sample(Page::Choices, pages::choices))
}

fn sample(page: Page, component: fn(&State, &mut View<Msg>)) -> App<State, Msg> {
    App::new(
        State {
            open: Some(page),
            presses: 3,
            volume: 75.0,
            ..State::default()
        },
        move |state, v| {
            v.scroll(|v| component(state, v))
                .padding(16.0)
                .spacing(12.0);
        },
        state::update,
    )
}

fn reload_buttons(app: App<State, Msg>) -> App<State, Msg> {
    app.on_reload(
        |state| {
            (state.open == Some(Page::Buttons)).then(|| {
                let mut bytes = vec![1];
                bytes.extend(state.presses.to_le_bytes());
                bytes
            })
        },
        |bytes| {
            let [1, count @ ..] = bytes else { return None };
            let count = u32::from_le_bytes(count.try_into().ok()?);
            (count < u32::MAX).then_some(Msg::RestorePresses(count))
        },
    )
}

#[cfg(test)]
mod tests {
    use rust_native_phone::Tester;

    use super::*;

    fn gallery() -> App<State, Msg> {
        register(App::new(State::default(), pages::app, state::update))
    }

    #[test]
    fn isolate_the_real_controls() {
        let mut preview = Tester::preview(gallery(), "buttons").unwrap();
        assert!(!preview.shows("Gallery"));
        assert!(preview.take_effects().is_empty());
        preview.tap("Filled");
        assert!(preview.shows("Pressed 4 times"));
        let mut choices = Tester::preview(gallery(), "choices").unwrap();
        choices.set_toggle("Airplane mode", true);
        assert!(choices.state().airplane);
        assert!(choices.shows("Volume 75"));
    }

    #[test]
    fn only_restore_the_buttons_demo() {
        let mut app = Tester::new(gallery());
        app.tap(Page::Inputs.title());
        app.type_text("Password", "not part of a checkpoint");
        app.go_back();
        app.tap(Page::Buttons.title());
        app.tap("Plain");
        let mut app = app.reload(gallery());
        assert!(app.shows("Pressed 1 times"));
        assert!(app.state().password.is_empty());
        app.go_back();
        assert!(app.reload(gallery()).state().open.is_none());
    }
}
