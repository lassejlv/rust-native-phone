use rust_native_phone::{ButtonStyle, Color, Commands, TextStyle, View, platform};

use crate::state::Msg;

#[derive(Debug, Default)]
pub struct State {
    id: Option<String>,
    percent: u8,
    error: Option<String>,
    busy: bool,
}

#[derive(Debug)]
pub enum Action {
    Set(u8),
    End,
    Saved(Result<Option<(String, u8)>, String>),
}

const TITLE: &str = "Photo transfer";

pub fn view(s: &State, v: &mut View<Msg>) {
    v.label(TITLE).style(TextStyle::Headline);
    v.label(format!("{} of 100 photos", s.percent))
        .color(Color::Secondary);
    v.progress(f32::from(s.percent) / 100.0);
    if s.id.is_none() {
        v.button("Start", Msg::Activities(Action::Set(25)))
            .enabled(!s.busy);
    } else {
        if s.percent < 100 {
            v.button(
                "Add 25 photos",
                Msg::Activities(Action::Set(s.percent.saturating_add(25).min(100))),
            )
            .enabled(!s.busy);
        }
        v.button("End", Msg::Activities(Action::End))
            .style(ButtonStyle::Tonal)
            .enabled(!s.busy);
    }
    if let Some(error) = &s.error {
        v.label(error).color(Color::Secondary);
    }
    v.label("This sample updates your lock screen without sending any photos.")
        .style(TextStyle::Callout)
        .color(Color::Secondary);
}

fn saved(result: Result<Option<(String, u8)>, String>) -> Msg {
    Msg::Activities(Action::Saved(result))
}

pub fn refresh(s: &mut State, commands: &mut Commands<Msg>) {
    if s.busy {
        return;
    }
    s.busy = true;
    platform! {
        ios => commands.list_activities(|result| saved(result.map(|items| {
            items.into_iter().next().map(|item| {
                let state: serde_json::Value = serde_json::from_str(&item.content.state).unwrap_or_default();
                (item.id, state["percent"].as_u64().unwrap_or_default().min(100) as u8)
            })
        }))),
        android => commands.ongoing_progress(TITLE, |value| saved(Ok(value.map(|percent| (TITLE.into(), percent))))),
    }
}

pub fn update(s: &mut State, action: Action, commands: &mut Commands<Msg>) {
    match action {
        Action::Set(percent) => {
            s.busy = true;
            platform! {
                ios => {
                    let content = rust_native_phone::ActivityContent::new(serde_json::json!({"percent":percent}).to_string());
                    let done = move |result: Result<String, String>| saved(result.map(|id| Some((id, percent))));
                    if let Some(id) = &s.id {
                        commands.update_activity(id, content, done);
                    } else {
                        commands.start_activity(r#"{"title":"Photo transfer"}"#, content, false, done);
                    }
                },
                android => {
                    let item = rust_native_phone::Notification::new(TITLE, TITLE)
                        .body(format!("{percent} of 100 photos")).ongoing(percent);
                    commands.notify(item, move |allowed| saved(if allowed {
                        Ok(Some((TITLE.into(), percent)))
                    } else {
                        Err("Notifications are off".into())
                    }));
                },
            }
        }
        Action::End => {
            let Some(id) = &s.id else {
                return;
            };
            s.busy = true;
            platform! {
                ios => commands.end_activity(id, |result| saved(result.map(|_| None))),
                android => {
                    commands.cancel_notification(id);
                    *s = State::default();
                },
            }
        }
        Action::Saved(result) => {
            s.busy = false;
            s.error = None;
            match result {
                Ok(Some((id, percent))) => {
                    s.id = Some(id);
                    s.percent = percent;
                }
                Ok(None) => *s = State::default(),
                Err(error) => s.error = Some(error),
            }
        }
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use crate::{pages, state};
    use rust_native_phone::{App, Reply, Tester};

    #[test]
    fn the_lock_screen_only_advances_after_a_successful_update() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Live Activities");
        app.reply(Reply::Activities(Ok(vec![])));
        app.tap("Start");
        app.reply(Reply::Activity(Ok("sample".into())));
        app.tap("Add 25 photos");
        app.reply(Reply::Activity(Err("Not allowed".into())));
        assert!(app.shows("Not allowed"));
        assert!(app.shows("25 of 100 photos"));
        app.tap("Add 25 photos");
        app.reply(Reply::Activity(Ok("sample".into())));
        assert!(app.shows("50 of 100 photos"));
        app.tap("End");
        app.reply(Reply::Activity(Ok("sample".into())));
        assert!(app.shows("Start"));
    }
}
