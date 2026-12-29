use rust_native_phone::{
    App, BackgroundLocationError, BackgroundLocationEvent as Event, BackgroundLocationPermission,
    BackgroundLocationResult, BackgroundLocationStatus, ButtonStyle, Color, Commands, Coordinate,
    Geofence, Reply, Tester, TextStyle, View,
};

use crate::state::Msg;

const GARDEN: &str = "Garden";
const CENTER: Coordinate = Coordinate::new(51.5, -0.1);

#[derive(Debug, Default)]
pub struct Demo {
    sample: Option<Tester<Walk, Message>>,
}

#[derive(Debug)]
pub enum Step {
    Start,
    Enter,
    Exit,
    Deny,
    Stop,
}

#[derive(Default)]
struct Walk {
    inside: bool,
    position: Option<Coordinate>,
    status: String,
    running: bool,
}

enum Message {
    Start,
    Started(BackgroundLocationResult),
    Monitored(BackgroundLocationResult),
    Event(Event),
}

fn update(walk: &mut Walk, message: Message, commands: &mut Commands<Message>) {
    match message {
        Message::Start => commands.start_background_location(Message::Started),
        Message::Started(Ok(_)) => {
            let garden = Geofence::new(GARDEN, CENTER, 200.0).expect("valid sample circle");
            commands.monitor_geofence(garden, Message::Monitored);
        }
        Message::Monitored(Ok(status)) => {
            walk.running = status.updating;
            walk.status = format!("Watching {}", status.geofences.join(", "));
        }
        Message::Started(Err(error))
        | Message::Monitored(Err(error))
        | Message::Event(Event::Failed(error)) => {
            walk.status = error.to_string();
            walk.running = false;
        }
        Message::Event(Event::Entered(name)) => {
            walk.inside = true;
            walk.status = format!("Entered {name}");
        }
        Message::Event(Event::Exited(name)) => {
            walk.inside = false;
            walk.status = format!("Left {name}");
        }
        Message::Event(Event::Position(point)) => walk.position = Some(point),
        Message::Event(Event::Stopped) => {
            walk.running = false;
            walk.status = "Updates stopped".into();
        }
    }
}

impl Demo {
    pub fn advance(&mut self, step: Step) {
        let sample = match step {
            Step::Start | Step::Deny => {
                let mut sample = Tester::new(
                    App::new(Walk::default(), |_, _| {}, update)
                        .on_background_location(Message::Event)
                        .on_start(Message::Start),
                );
                if matches!(step, Step::Deny) {
                    sample.reply(Reply::BackgroundLocation(Err(
                        BackgroundLocationError::Denied,
                    )));
                } else {
                    let mut status = BackgroundLocationStatus {
                        permission: BackgroundLocationPermission::Always,
                        updating: true,
                        geofences: vec![],
                    };
                    sample.reply(Reply::BackgroundLocation(Ok(status.clone())));
                    status.geofences.push(GARDEN.into());
                    sample.reply(Reply::BackgroundLocation(Ok(status)));
                }
                self.sample = Some(sample);
                return;
            }
            Step::Enter => [Event::Position(CENTER), Event::Entered(GARDEN.into())],
            Step::Exit => [
                Event::Position(Coordinate::new(51.505, -0.1)),
                Event::Exited(GARDEN.into()),
            ],
            Step::Stop => {
                self.sample = None;
                return;
            }
        };
        if let Some(app) = &mut self.sample {
            for event in sample {
                app.background_location_event(event);
            }
        }
    }

    pub fn view(&self, v: &mut View<Msg>) {
        v.label("Garden walk").style(TextStyle::Headline);
        v.label("Try a 200 m geofence with sample positions. Gallery won’t use your location.")
            .color(Color::Secondary);
        if let Some(sample) = &self.sample {
            let walk = sample.state();
            v.label(&walk.status);
            if let Some(point) = walk.position {
                v.label(format!("{:.3}, {:.3}", point.latitude, point.longitude));
            }
            if walk.running {
                if walk.inside {
                    v.button("Leave the garden", Msg::BackgroundLocation(Step::Exit));
                } else {
                    v.button("Enter the garden", Msg::BackgroundLocation(Step::Enter));
                }
                v.button("Stop sample", Msg::BackgroundLocation(Step::Stop))
                    .style(ButtonStyle::Tonal);
                return;
            }
        }
        v.button("Start sample", Msg::BackgroundLocation(Step::Start));
        v.button("Try denied access", Msg::BackgroundLocation(Step::Deny))
            .style(ButtonStyle::Tonal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};

    #[test]
    fn sample_transitions_never_request_real_location() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Background location");
        app.tap("Try denied access");
        assert!(app.shows("Location access denied"));
        app.tap("Start sample");
        assert!(app.shows("Watching Garden"));
        app.tap("Enter the garden");
        assert!(app.shows("Entered Garden"));
        assert!(app.shows("51.500, -0.100"));
        app.tap("Leave the garden");
        assert!(app.shows("Left Garden"));
        app.tap("Stop sample");
        assert!(app.shows("Start sample"));
        assert!(app.take_effects().is_empty());
    }
}
