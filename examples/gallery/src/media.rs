use std::time::Duration;

use rust_native_phone::{
    ButtonStyle, Color, Commands, MediaEvent, MediaSource, MediaState, TextStyle, View,
};

use crate::state::Msg as AppMsg;

const PLAYER: &str = "preview";

#[derive(Debug, Default)]
pub struct State {
    sample: usize,
    playback: Option<MediaEvent>,
}

#[derive(Debug)]
pub enum Msg {
    Sample(usize),
    Play,
    Pause,
    Seek(Duration),
    Playback(MediaEvent),
}

fn playback(event: MediaEvent) -> AppMsg {
    AppMsg::Media(Msg::Playback(event))
}

fn clock(time: Duration) -> String {
    format!("{}:{:02}", time.as_secs() / 60, time.as_secs() % 60)
}

impl State {
    pub fn view(&self, v: &mut View<AppMsg>) {
        v.picker(
            "Sample",
            ["Video", "Audio", "Error"],
            self.sample,
            |index| AppMsg::Media(Msg::Sample(index)),
        )
        .segmented();

        match self.sample {
            0 => {
                v.layers(|v| {
                    v.video(PLAYER, MediaSource::asset("sunrise.mp4"), playback)
                        .accessibility("Sunrise over rolling hills");
                    if self.playback.is_none() {
                        v.image("sunrise.jpg").height(200.0);
                    }
                })
                .height(200.0);
                v.label("Sunrise · Silent video").style(TextStyle::Headline);
            }
            1 => {
                v.audio(PLAYER, MediaSource::asset("test-noise.m4a"), playback);
                v.label("Pink noise · Low volume")
                    .style(TextStyle::Headline);
            }
            _ => {
                v.audio(PLAYER, MediaSource::asset("missing.m4a"), playback);
                v.label("This file is missing. Press Play to see the player error.");
            }
        }
        let state = self.playback.map(|event| event.state);
        let (label, action) = match state {
            Some(MediaState::Playing | MediaState::Loading) => ("Pause", Msg::Pause),
            Some(MediaState::Completed) => ("Replay", Msg::Play),
            Some(MediaState::Failed(_)) => ("Try again", Msg::Play),
            _ => ("Play", Msg::Play),
        };
        if let Some(MediaEvent {
            position,
            duration: Some(total),
            ..
        }) = self.playback
            && !total.is_zero()
        {
            let times = format!("{} / {}", clock(position), clock(total));
            v.progress((position.as_secs_f32() / total.as_secs_f32()).min(1.0));
            v.label(times).color(Color::Secondary);
        }
        match state {
            Some(MediaState::Failed(error)) => {
                v.label(error.to_string());
            }
            Some(MediaState::Loading) => {
                v.label("Loading…");
            }
            _ => {}
        }
        v.button(label, AppMsg::Media(action));
        if matches!(state, Some(MediaState::Playing | MediaState::Paused)) {
            v.button(
                "Go to 3 seconds",
                AppMsg::Media(Msg::Seek(Duration::from_secs(3))),
            )
            .style(ButtonStyle::Tonal);
        }
    }

    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        match msg {
            Msg::Sample(index) if index != self.sample => {
                self.sample = index;
                self.playback = None;
            }
            Msg::Sample(_) => {}
            Msg::Play => commands.play(PLAYER),
            Msg::Pause => commands.pause(PLAYER),
            Msg::Seek(position) => commands.seek(PLAYER, position),
            Msg::Playback(event) => self.playback = Some(event),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, EffectKind, MediaCommand, MediaError, Tester};

    #[test]
    fn player_controls_follow_native_messages_and_reset_on_exit() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Audio and video");
        app.tap("Play");
        let mut event = MediaEvent {
            state: MediaState::Playing,
            position: Duration::from_secs(2),
            duration: Some(Duration::from_secs(8)),
        };
        app.media_event(PLAYER, event);
        assert!(app.shows("0:02 / 0:08"));
        app.tap("Pause");
        app.tap("Go to 3 seconds");
        assert_eq!(
            app.take_effects(),
            [
                EffectKind::Media(PLAYER.into(), MediaCommand::Play),
                EffectKind::Media(PLAYER.into(), MediaCommand::Pause),
                EffectKind::Media(PLAYER.into(), MediaCommand::Seek(Duration::from_secs(3))),
            ]
        );
        event.state = MediaState::Completed;
        app.media_event(PLAYER, event);
        assert!(app.shows("Replay"));
        app.pick("Sample", 1);
        assert!(!app.media(PLAYER).unwrap().video);
        assert!(app.shows("Play"));
        app.pick("Sample", 2);
        event.state = MediaState::Failed(MediaError::Playback);
        app.media_event(PLAYER, event);
        assert!(app.shows("Couldn't play this media"));
        app.go_back();
        assert!(app.media(PLAYER).is_none());
        app.tap("Audio and video");
        assert!(app.media(PLAYER).unwrap().video);
        assert!(app.shows("Play"));
    }
}
