use rust_native_phone::{
    Answer, Color, Commands, FetchError, Icon, Query, Request, RequestId, Response, StreamEvent,
    TextStyle, View, Weight,
};
use serde::Deserialize;

use crate::Msg as AppMsg;

const STOPS: [&str; 3] = ["Central Station", "Museum Square", "Harbour"];
const TIMES: &str = "https://httpbingo.org/response-headers?Departure=09%3A12&Arrival=09%3A38";
const PLATFORM: &str = "https://httpbingo.org/response-headers?X-Platform=2";
const FEED: &str = "https://httpbingo.org/sse?count=3&duration=8s&delay=1s";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Times {
    departure: [String; 1],
    arrival: [String; 1],
}

#[derive(Deserialize)]
struct Ping {
    id: usize,
}

#[derive(Default)]
pub struct State {
    times: Query<Times>,
    platform_request: Option<RequestId>,
    platform: Option<u16>,
    stream: Option<RequestId>,
    pending_stop: Option<usize>,
    current_stop: Option<usize>,
    status: String,
}

pub enum Msg {
    StartUpdates,
    StopUpdates,
    TimesLoaded(Answer<Times>),
    PlatformLoaded(Result<Response, FetchError>),
    FeedEvent(StreamEvent),
}

impl State {
    pub fn view(&self, v: &mut View<AppMsg>) {
        let (departure, arrival) = self.times.data().map_or(("09:12", "09:38"), |times| {
            (times.departure[0].as_str(), times.arrival[0].as_str())
        });
        v.list(|list| {
            list.section("Line 4 · Harbour", |rows| {
                for (index, time) in [departure, "09:24", arrival].into_iter().enumerate() {
                    rows.row(STOPS[index], |v| {
                        v.label(time).weight(Weight::Medium);
                        v.column(|v| {
                            v.label(STOPS[index]);
                            if index == 0
                                && let Some(number) = self.platform
                            {
                                v.label(format!("Platform {number}"))
                                    .style(TextStyle::Callout)
                                    .color(Color::Secondary);
                            }
                        })
                        .spacing(4.0);
                        if self.current_stop == Some(index) {
                            v.spacer();
                            v.icon(Icon::Location).accessibility("Current stop");
                        }
                    });
                }
            });
            list.section("Sample trip", |rows| {
                if !self.status.is_empty() {
                    rows.row("feed-status", |v| {
                        v.label(&self.status);
                    });
                }
                if self.times.error().is_some() {
                    rows.row("offline-times", |v| {
                        v.label("Showing the offline timetable")
                            .color(Color::Secondary);
                    });
                }
                let (title, action) = if self.stream.is_some() {
                    ("Stop updates", Msg::StopUpdates)
                } else {
                    ("Start updates", Msg::StartUpdates)
                };
                rows.row("toggle-updates", |v| {
                    v.label(title).color(Color::Accent);
                })
                .on_tap(AppMsg::LiveUpdates(action));
            })
            .footer("Follow a sample train through three stops. Updates come from httpbingo.org.");
        });
    }

    pub fn stop(&mut self, commands: &mut Commands<AppMsg>) {
        self.times.cancel(commands);
        if let Some(id) = self.platform_request.take() {
            commands.cancel_request(id);
        }
        if let Some(id) = self.stream.take() {
            commands.cancel_request(id);
            self.status = "Updates stopped".into();
        }
        self.pending_stop = None;
    }

    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        match msg {
            Msg::StartUpdates => {
                self.stop(commands);
                self.current_stop = None;
                self.platform = None;
                self.status = "Connecting…".into();
                self.times.fetch(Request::get(TIMES), commands, |answer| {
                    AppMsg::LiveUpdates(Msg::TimesLoaded(answer))
                });
                self.platform_request = Some(commands.fetch(Request::get(PLATFORM), |answer| {
                    AppMsg::LiveUpdates(Msg::PlatformLoaded(answer))
                }));
                self.stream = Some(commands.stream_lines(
                    Request::get(FEED).header("Accept", "text/event-stream"),
                    |event| AppMsg::LiveUpdates(Msg::FeedEvent(event)),
                ));
            }
            Msg::StopUpdates => self.stop(commands),
            Msg::TimesLoaded(answer) => {
                self.times.receive(answer);
            }
            Msg::PlatformLoaded(answer) => {
                self.platform_request = None;
                self.platform = answer
                    .and_then(Response::ok)
                    .ok()
                    .and_then(|response| response.header("X-Platform")?.parse().ok());
            }
            Msg::FeedEvent(StreamEvent::Opened(response)) => {
                if response.is_success()
                    && response
                        .header("Content-Type")
                        .is_some_and(|value| value.starts_with("text/event-stream"))
                {
                    self.status = "Waiting for the train…".into();
                } else {
                    self.stop(commands);
                    self.status = "The feed is unavailable".into();
                }
            }
            Msg::FeedEvent(StreamEvent::Line(line)) => {
                if let Some(data) = line.strip_prefix("data:") {
                    self.pending_stop = serde_json::from_str::<Ping>(data)
                        .ok()
                        .map(|ping| ping.id)
                        .filter(|index| *index < STOPS.len());
                } else if line.is_empty()
                    && let Some(index) = self.pending_stop.take()
                {
                    self.current_stop = Some(index);
                    self.status = format!("Now at {}", STOPS[index]);
                }
            }
            Msg::FeedEvent(StreamEvent::Finished) => {
                self.stream = None;
                self.status = if self.current_stop == Some(STOPS.len() - 1) {
                    "Arrived at Harbour"
                } else {
                    "The feed ended early"
                }
                .into();
            }
            Msg::FeedEvent(StreamEvent::Failed(error)) => {
                self.stop(commands);
                self.status = format!("Couldn’t get updates: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{EffectKind, Reply, Tester};

    fn response(header: (&str, &str), body: &str) -> Reply {
        Reply::Response(Ok(Response {
            status: 200,
            headers: vec![(header.0.into(), header.1.into())],
            body: body.into(),
        }))
    }

    #[test]
    fn live_times_platform_and_train_follow_the_feed() {
        let mut app = Tester::new(crate::app());
        app.tap("live-updates");
        app.tap("Start updates");
        app.reply(response(
            ("Content-Type", "application/json"),
            r#"{"Departure":["09:13"],"Arrival":["09:39"]}"#,
        ));
        app.reply(response(("x-platform", "3"), ""));
        assert!(app.shows("09:13"));
        assert!(app.shows("09:39"));
        assert!(app.shows("Platform 3"));
        app.reply(response(
            ("Content-Type", "text/event-stream; charset=utf-8"),
            "",
        ));
        app.reply(Reply::Chunk(b"event: ping\ndata: {\"id\":1}\n".to_vec()));
        assert!(!app.shows("Now at Museum Square"));
        app.reply(Reply::Chunk(b"\n".to_vec()));
        assert!(app.shows("Now at Museum Square"));
        app.reply(Reply::Chunk(b"data: {\"id\":2}\r\n\r\n".to_vec()));
        app.reply(Reply::Done);
        assert!(app.shows("Arrived at Harbour"));
    }

    #[test]
    fn stop_and_back_cancel_all_outstanding_work() {
        let mut app = Tester::new(crate::app());
        app.tap("live-updates");
        for back in [false, true] {
            app.tap("Start updates");
            let requests = app.take_requests();
            assert_eq!(requests.len(), 3);
            if back {
                app.go_back();
            } else {
                app.tap("Stop updates");
                assert!(app.shows("Updates stopped"));
            }
            let cancelled = app.take_effects();
            for request in requests {
                assert!(cancelled.contains(&EffectKind::CancelRequest(request.token)));
                app.answer(&request, Reply::Response(Err(FetchError::new("offline"))));
            }
            assert!(!app.state().live_updates.times.is_loading());
            assert_eq!(app.state().live_updates.status, "Updates stopped");
        }
    }
}
