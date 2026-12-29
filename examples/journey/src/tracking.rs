use rust_native_phone::{App, ButtonStyle, Color, Commands, TextStyle, View, Weight, platform};

use super::Msg;

#[cfg(not(target_os = "android"))]
use rust_native_phone::{ActivityContent, LiveActivity};

#[cfg(target_os = "android")]
const ID: &str = "line-4-harbour";

#[derive(Default)]
pub struct State {
    id: Option<String>,
    progress: u8,
    busy: bool,
    notice: String,
    #[cfg(not(target_os = "android"))]
    push: bool,
    #[cfg(not(target_os = "android"))]
    registered: Option<String>,
}

pub enum Action {
    Advance(u8),
    Stop,
    Changed(u8, Result<String, String>),
    Stopped(Result<String, String>),
    #[cfg(not(target_os = "android"))]
    Listed(Result<Vec<LiveActivity>, String>),
    #[cfg(not(target_os = "android"))]
    Push(bool),
    #[cfg(not(target_os = "android"))]
    Token(String),
    #[cfg(target_os = "android")]
    Restored(Option<u8>),
}

pub fn listen(app: App<super::State, Msg>) -> App<super::State, Msg> {
    platform! {
        ios => app.on_activity_token(|token| Msg::Tracking(Action::Token(token.id))),
        android => app,
    }
}

pub fn refresh(s: &mut State, commands: &mut Commands<Msg>) {
    if s.busy {
        return;
    }
    s.busy = true;
    platform! {
        ios => commands.list_activities(|items| Msg::Tracking(Action::Listed(items))),
        android => commands.ongoing_progress(ID, |value| Msg::Tracking(Action::Restored(value))),
    }
}

fn stop(progress: u8) -> &'static str {
    match progress {
        100 => "Harbour · 09:38",
        46 => "Museum Square · 09:24",
        _ => "Central Station · 09:12",
    }
}

pub fn view(s: &State, v: &mut View<Msg>) {
    v.scroll(|v| {
        v.label("Line 4 to Harbour")
            .style(TextStyle::Title)
            .weight(Weight::Medium);
        v.label(stop(s.progress)).color(Color::Secondary);
        v.progress(f32::from(s.progress) / 100.0);
        if s.id.is_none() {
            #[cfg(not(target_os = "android"))]
            v.toggle("Request push updates", s.push, |on| {
                Msg::Tracking(Action::Push(on))
            })
            .enabled(!s.busy);
            v.button("Start tracking", Msg::Tracking(Action::Advance(0)))
                .enabled(!s.busy);
        } else {
            #[cfg(not(target_os = "android"))]
            if s.registered == s.id {
                v.label("Push token received").style(TextStyle::Callout);
            }
            if s.progress < 100 {
                let (label, next) = if s.progress == 0 {
                    ("Reach Museum Square", 46)
                } else {
                    ("Arrive at Harbour", 100)
                };
                v.button(label, Msg::Tracking(Action::Advance(next)))
                    .enabled(!s.busy);
            }
            v.button("Stop tracking", Msg::Tracking(Action::Stop))
                .style(ButtonStyle::Tonal)
                .enabled(!s.busy);
        }
        if !s.notice.is_empty() {
            v.label(&s.notice).color(Color::Secondary);
        }
        v.label("Sample timetable. Advance the trip here to update your lock screen.")
            .style(TextStyle::Callout)
            .color(Color::Secondary);
    })
    .padding(16.0)
    .spacing(12.0);
}

#[cfg(not(target_os = "android"))]
fn advance(s: &State, progress: u8, commands: &mut Commands<Msg>) {
    use std::time::{Duration, SystemTime};
    let state = serde_json::json!({"stop": stop(progress), "progress": progress});
    let content = ActivityContent::new(state.to_string())
        .stale_at(SystemTime::now() + Duration::from_secs(15 * 60));
    let changed = move |result| Msg::Tracking(Action::Changed(progress, result));
    if let Some(id) = &s.id {
        commands.update_activity(id, content, changed);
    } else {
        commands.start_activity(
            r#"{"line":"4","destination":"Harbour"}"#,
            content,
            s.push,
            changed,
        );
    }
}

#[cfg(target_os = "android")]
fn advance(_: &State, progress: u8, commands: &mut Commands<Msg>) {
    let notification = rust_native_phone::Notification::new(ID, "Line 4 to Harbour")
        .body(stop(progress))
        .ongoing(progress);
    commands.notify(notification, move |allowed| {
        let result = if allowed {
            Ok(ID.into())
        } else {
            Err("Notifications are off".into())
        };
        Msg::Tracking(Action::Changed(progress, result))
    });
}

pub fn update(s: &mut State, action: Action, commands: &mut Commands<Msg>) {
    match action {
        Action::Advance(progress) => {
            s.busy = true;
            advance(s, progress, commands);
        }
        Action::Stop => {
            let Some(id) = &s.id else { return };
            s.busy = true;
            platform! {
                ios => commands.end_activity(id, |result| Msg::Tracking(Action::Stopped(result))),
                android => {
                    commands.cancel_notification(id);
                    update(s, Action::Stopped(Ok(id.clone())), commands);
                },
            }
        }
        Action::Changed(progress, Ok(id)) => {
            s.busy = false;
            s.notice.clear();
            s.progress = progress;
            s.id = Some(id);
        }
        Action::Stopped(Ok(_)) => *s = State::default(),
        Action::Changed(_, Err(error)) | Action::Stopped(Err(error)) => {
            s.busy = false;
            s.notice = error;
        }
        #[cfg(not(target_os = "android"))]
        Action::Listed(result) => {
            s.busy = false;
            match result {
                Ok(items) => {
                    s.notice.clear();
                    s.id = None;
                    s.progress = 0;
                    if let Some(item) = items.into_iter().next() {
                        s.id = Some(item.id);
                        if let Ok(state) =
                            serde_json::from_str::<serde_json::Value>(&item.content.state)
                        {
                            s.progress = state["progress"].as_u64().unwrap_or(0).min(100) as u8;
                        }
                        if item.stale {
                            s.notice = "The last update is out of date.".into();
                        }
                    }
                }
                Err(error) => s.notice = error,
            }
        }
        #[cfg(not(target_os = "android"))]
        Action::Push(on) => s.push = on,
        #[cfg(not(target_os = "android"))]
        Action::Token(id) => s.registered = Some(id),
        #[cfg(target_os = "android")]
        Action::Restored(progress) => {
            s.busy = false;
            s.progress = progress.unwrap_or(0);
            s.id = progress.map(|_| ID.into());
        }
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;
    use rust_native_phone::{ActivityOperation, ActivityToken, EffectKind, Reply, Tester};

    #[test]
    fn the_widget_gets_the_selected_push_option_and_a_stale_date() {
        let mut app = Tester::new(crate::app());
        assert_eq!(
            app.take_effects(),
            [EffectKind::RegisterPush { at_launch: true }]
        );
        app.tap("track");
        app.reply(Reply::Activities(Ok(vec![])));
        app.set_toggle("Request push updates", true);
        app.tap("Start tracking");
        let effects = app.take_effects();
        let [
            EffectKind::Activity(ActivityOperation::Start {
                attributes,
                content,
                push,
            }),
        ] = effects.as_slice()
        else {
            panic!("expected one start request")
        };
        assert!(*push);
        assert!(content.stale_at.is_some());
        assert_eq!(attributes, r#"{"line":"4","destination":"Harbour"}"#);
        let state: serde_json::Value = serde_json::from_str(&content.state).unwrap();
        assert_eq!(state["stop"], "Central Station · 09:12");
    }

    #[test]
    fn a_trip_lives_across_updates_and_token_delivery() {
        let mut app = Tester::new(crate::app());
        app.tap("track");
        app.reply(Reply::Activities(Ok(vec![])));
        app.set_toggle("Request push updates", true);
        app.tap("Start tracking");
        app.reply(Reply::Activity(Ok("line".into())));
        app.activity_token(ActivityToken {
            id: "line".into(),
            token: "fake".into(),
        });
        assert!(app.shows("Push token received"));
        app.tap("Reach Museum Square");
        app.reply(Reply::Activity(Ok("line".into())));
        assert!(app.shows("Museum Square · 09:24"));
        app.tap("Arrive at Harbour");
        app.reply(Reply::Activity(Ok("line".into())));
        app.tap("Stop tracking");
        app.reply(Reply::Activity(Ok("line".into())));
        assert!(app.shows("Start tracking"));
    }

    #[test]
    fn an_existing_trip_resumes_with_its_last_stop() {
        let mut app = Tester::new(crate::app());
        app.tap("track");
        app.reply(Reply::Activities(Ok(vec![LiveActivity {
            id: "line".into(),
            attributes: r#"{"line":"4","destination":"Harbour"}"#.into(),
            content: ActivityContent::new(r#"{"stop":"Museum Square · 09:24","progress":46}"#),
            stale: true,
        }])));
        assert!(app.shows("Arrive at Harbour"));
        assert!(app.shows("The last update is out of date."));
        app.tap("Stop tracking");
        app.reply(Reply::Activity(Err("Ended elsewhere".into())));
        assert!(app.shows("Ended elsewhere"));
    }
}
