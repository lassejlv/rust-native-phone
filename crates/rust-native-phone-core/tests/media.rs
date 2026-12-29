//! Playback commands and events without a device.
#![cfg(feature = "media")]

use std::time::Duration;

use rust_native_phone_core::{
    App, Commands, EffectKind, MediaCommand, MediaEvent, MediaSource, MediaState, Tester, View,
};

#[derive(Default)]
struct State {
    event: Option<MediaEvent>,
    audio: bool,
}

enum Msg {
    Play,
    Pause,
    Seek,
    Change,
    Update(MediaEvent),
}

fn view(s: &State, v: &mut View<Msg>) {
    if s.audio {
        v.audio("sample", MediaSource::file("/tmp/sample.wav"), Msg::Update);
    } else {
        v.video(
            "sample",
            MediaSource::asset("samples/clip.mp4"),
            Msg::Update,
        )
        .accessibility("A sunrise");
    }
    v.button("Play", Msg::Play);
    v.button("Pause", Msg::Pause);
    v.button("Seek", Msg::Seek);
    v.button("Change", Msg::Change);
}

fn update(s: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Play => commands.play("sample"),
        Msg::Pause => commands.pause("sample"),
        Msg::Seek => commands.seek("sample", Duration::from_millis(1250)),
        Msg::Change => s.audio = true,
        Msg::Update(event) => s.event = Some(event),
    }
}

#[test]
fn rendering_is_silent_and_events_come_from_the_player() {
    let mut app = Tester::new(App::new(State::default(), view, update));
    assert!(app.media("sample").unwrap().video);
    assert!(app.take_effects().is_empty());
    app.tap("Play");
    assert!(app.state().event.is_none());
    for state in [
        MediaState::Playing,
        MediaState::Paused,
        MediaState::Completed,
    ] {
        let event = MediaEvent {
            state,
            position: Duration::from_secs(2),
            duration: Some(Duration::from_secs(4)),
        };
        app.media_event("sample", event);
        assert_eq!(app.state().event, Some(event));
    }
    app.tap("Pause");
    app.tap("Seek");
    assert_eq!(
        app.take_effects(),
        [
            EffectKind::Media("sample".into(), MediaCommand::Play),
            EffectKind::Media("sample".into(), MediaCommand::Pause),
            EffectKind::Media(
                "sample".into(),
                MediaCommand::Seek(Duration::from_millis(1250))
            ),
        ]
    );
    app.tap("Change");
    let media = app.media("sample").unwrap();
    assert!(!media.video);
    assert_eq!(media.source, MediaSource::file("/tmp/sample.wav"));
}
