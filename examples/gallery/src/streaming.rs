use rust_native_phone::{
    ButtonStyle, Color, Commands, FetchError, Request, RequestId, Response, StreamEvent, TextStyle,
    View,
};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct State {
    request: Option<RequestId>,
    status: String,
    headers: String,
    lines: Vec<String>,
}

#[derive(Debug)]
pub enum Msg {
    FetchHeaders,
    Headers(Result<Response, FetchError>),
    StartStream,
    Stream(StreamEvent),
    CancelRequest,
}

impl State {
    pub fn view(&self, v: &mut View<AppMsg>) {
        v.label("httpbingo.org").style(TextStyle::Headline);
        if self.request.is_some() {
            v.button("Cancel request", AppMsg::Streaming(Msg::CancelRequest))
                .style(ButtonStyle::Tonal);
        } else {
            v.button("Stream events", AppMsg::Streaming(Msg::StartStream));
            v.button("Fetch headers", AppMsg::Streaming(Msg::FetchHeaders))
                .style(ButtonStyle::Tonal);
        }
        if !self.status.is_empty() {
            v.label(&self.status);
        }
        if !self.headers.is_empty() {
            v.label(&self.headers).color(Color::Secondary);
        }
        for line in &self.lines {
            if line.is_empty() {
                v.divider();
            } else {
                v.label(line).style(TextStyle::Callout);
            }
        }
    }

    pub fn cancel(&mut self, commands: &mut Commands<AppMsg>) {
        if let Some(id) = self.request.take() {
            commands.cancel_request(id);
            self.status = "Cancelled".into();
        }
    }

    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        match msg {
            Msg::FetchHeaders | Msg::StartStream => {
                self.status = "Connecting…".into();
                self.headers.clear();
                self.lines.clear();
                self.request = Some(if matches!(msg, Msg::StartStream) {
                    commands.stream_lines(
                        Request::get("https://httpbingo.org/sse?count=5&duration=10s")
                            .header("Accept", "text/event-stream"),
                        |event| AppMsg::Streaming(Msg::Stream(event)),
                    )
                } else {
                    commands.fetch(Request::get("https://httpbingo.org/delay/3"), |answer| {
                        AppMsg::Streaming(Msg::Headers(answer))
                    })
                });
            }
            Msg::Headers(Ok(response)) => {
                self.request = None;
                self.status = "Finished".into();
                self.headers = describe(&response);
            }
            Msg::Stream(StreamEvent::Opened(response)) => {
                self.status = "Streaming…".into();
                self.headers = describe(&response);
                if !response.is_success() {
                    self.cancel(commands);
                    self.status = "Couldn’t start the stream".into();
                }
            }
            Msg::Stream(StreamEvent::Line(line)) => {
                if self.lines.len() == 15 {
                    self.lines.remove(0);
                }
                self.lines.push(line.chars().take(120).collect());
            }
            Msg::Stream(StreamEvent::Finished) => {
                self.request = None;
                self.status = "Finished".into();
            }
            Msg::Headers(Err(error)) | Msg::Stream(StreamEvent::Failed(error)) => {
                self.request = None;
                self.status = format!("Failed: {error}");
            }
            Msg::CancelRequest => self.cancel(commands),
        }
    }
}

fn describe(response: &Response) -> String {
    let content = response.header("Content-Type").unwrap_or("No content type");
    format!(
        "HTTP {} · {content} · {} headers",
        response.status,
        response.headers.len()
    )
}
