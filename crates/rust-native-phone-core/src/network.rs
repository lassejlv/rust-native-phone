use std::fmt;

use crate::{FetchError, Reply, Response, Token};

/// Identifies one in-flight request for [`Commands::cancel_request`](crate::Commands::cancel_request).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub(crate) Token);

/// Messages from [`Commands::stream_lines`](crate::Commands::stream_lines), in wire order.
/// Cancellation stops delivery without a final message.
#[derive(Clone, PartialEq, Eq)]
pub enum StreamEvent {
    /// Status and headers, including error statuses. The body is empty.
    Opened(Response),
    /// A UTF-8 line without its CR, LF or CRLF. Empty lines are significant.
    Line(String),
    /// End of input, after any final unterminated line.
    Finished,
    /// A connection or decoding error. Any partial line is discarded.
    Failed(FetchError),
}

impl fmt::Debug for StreamEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opened(response) => f.debug_tuple("Opened").field(response).finish(),
            Self::Line(line) => f.debug_struct("Line").field("length", &line.len()).finish(),
            Self::Finished => f.write_str("Finished"),
            Self::Failed(error) => f.debug_tuple("Failed").field(error).finish(),
        }
    }
}

pub(crate) struct Stream<M> {
    pub message: Box<dyn FnMut(StreamEvent) -> M>,
    partial: Vec<u8>,
    after_cr: bool,
    first: bool,
}

impl<M> Stream<M> {
    pub fn new(message: impl FnMut(StreamEvent) -> M + 'static) -> Self {
        Self {
            message: Box::new(message),
            partial: Vec::new(),
            after_cr: false,
            first: true,
        }
    }

    pub fn receive(&mut self, reply: Reply) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        match reply {
            Reply::Response(Ok(response)) => events.push(StreamEvent::Opened(response)),
            Reply::Response(Err(error)) => events.push(StreamEvent::Failed(error)),
            Reply::Chunk(bytes) => {
                for byte in bytes {
                    if std::mem::take(&mut self.after_cr) && byte == b'\n' {
                        continue;
                    }
                    if matches!(byte, b'\r' | b'\n') {
                        self.after_cr = byte == b'\r';
                        events.push(StreamEvent::Line(self.line()));
                    } else if self.partial.len() == 1024 * 1024 {
                        events.push(StreamEvent::Failed(FetchError::content(
                            "a line exceeded 1 MiB",
                        )));
                        break;
                    } else {
                        self.partial.push(byte);
                    }
                }
            }
            Reply::Done => {
                if !self.partial.is_empty() {
                    let line = self.line();
                    if !line.is_empty() {
                        events.push(StreamEvent::Line(line));
                    }
                }
                events.push(StreamEvent::Finished);
            }
            _ => {}
        }
        events
    }

    fn line(&mut self) -> String {
        let mut bytes = self.partial.as_slice();
        if std::mem::take(&mut self.first) {
            bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        }
        let line = String::from_utf8_lossy(bytes).into_owned();
        self.partial.clear();
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Commands, EffectKind, Request, Tester, View};

    #[test]
    fn headers_ignore_case_without_losing_duplicates_or_exposing_values() {
        let response = Response {
            status: 429,
            headers: vec![
                ("Retry-After".into(), "123".into()),
                ("X-Route".into(), "first".into()),
                ("x-route".into(), "second".into()),
            ],
            body: b"private".to_vec(),
        };
        assert_eq!(response.header("retry-after"), Some("123"));
        assert_eq!(response.header("X-ROUTE"), Some("first"));
        assert_eq!(response.headers[2].1, "second");
        assert_eq!(response.header("date"), None);
        let logged = format!("{response:?}");
        assert!(!logged.contains("123"));
        assert!(!logged.contains("second"));
        assert!(!logged.contains("private"));
        assert!(!logged.contains("112, 114"));
    }

    #[test]
    fn all_chunk_boundaries_keep_utf8_cr_lf_crlf_and_empty_lines() {
        let feed = "\u{feff}data: 🚆\r\n\r\ndata: Malmö\r:ping\n\nlast".as_bytes();
        for size in 1..=feed.len() {
            let mut stream = Stream::new(|event| event);
            let mut events = Vec::new();
            for bytes in feed.chunks(size) {
                events.extend(stream.receive(Reply::Chunk(bytes.to_vec())));
            }
            events.extend(stream.receive(Reply::Done));
            let mut expected = ["data: 🚆", "", "data: Malmö", ":ping", "", "last"]
                .map(|line| StreamEvent::Line(line.into()))
                .to_vec();
            expected.push(StreamEvent::Finished);
            assert_eq!(events, expected, "chunk size: {size}");
        }
    }

    #[test]
    fn a_carriage_return_delivers_immediately_and_eof_adds_no_empty_line() {
        let mut stream = Stream::new(|event| event);
        assert_eq!(
            stream.receive(Reply::Chunk(b"\xff\r".to_vec())),
            [StreamEvent::Line("\u{fffd}".into())]
        );
        assert!(stream.receive(Reply::Chunk(vec![b'\n'])).is_empty());
        assert_eq!(stream.receive(Reply::Done), [StreamEvent::Finished]);
    }

    #[derive(Default)]
    struct State {
        events: Vec<StreamEvent>,
        current: Option<RequestId>,
    }

    enum Msg {
        StartStream,
        Event(StreamEvent),
    }

    fn stream_app() -> Tester<State, Msg> {
        fn update(state: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
            match msg {
                Msg::StartStream => {
                    state.current = Some(
                        commands.stream_lines(Request::get("https://example.com/feed"), Msg::Event),
                    );
                }
                Msg::Event(event) => {
                    if matches!(&event, StreamEvent::Line(line) if line == "stop") {
                        commands.cancel_request(state.current.take().expect("stream started"));
                    }
                    state.events.push(event);
                }
            }
        }
        Tester::new(App::new(State::default(), |_, _| {}, update).on_start(Msg::StartStream))
    }

    #[test]
    fn cancellation_suppresses_later_lines_in_the_same_chunk_and_queued_replies() {
        let mut app = stream_app();
        let request = app.take_requests().remove(0);
        app.answer(&request, Reply::Chunk(b"stop\nmore\n".to_vec()));
        app.answer(&request, Reply::Chunk(b"late\n".to_vec()));
        app.answer(&request, Reply::Done);
        assert_eq!(app.state().events, [StreamEvent::Line("stop".into())]);
        assert_eq!(
            app.take_effects(),
            [EffectKind::CancelRequest(request.token)]
        );
    }

    #[test]
    fn stream_failure_drops_partial_input_and_ends_delivery() {
        let mut app = stream_app();
        let request = app.take_requests().remove(0);
        app.answer(&request, Reply::Chunk(b"half".to_vec()));
        let failure = FetchError::new("offline");
        app.answer(&request, Reply::Response(Err(failure.clone())));
        app.answer(&request, Reply::Done);
        assert_eq!(app.state().events, [StreamEvent::Failed(failure)]);
        assert!(app.take_effects().is_empty());
    }

    #[test]
    fn huge_lines_fail_and_stop_the_transport() {
        let mut app = stream_app();
        let request = app.take_requests().remove(0);
        app.answer(&request, Reply::Chunk(vec![b'a'; 1024 * 1024]));
        assert!(app.state().events.is_empty());
        app.answer(&request, Reply::Chunk(b"b\n".to_vec()));
        assert!(matches!(
            app.state().events.as_slice(),
            [StreamEvent::Failed(_)]
        ));
        assert_eq!(
            app.take_effects(),
            [EffectKind::CancelRequest(request.token)]
        );
    }

    #[test]
    fn cancelling_a_fetch_leaves_others_alone_and_releases_its_callback() {
        enum Fetch {
            Start,
            Cancel,
            Answer,
        }
        fn view(_: &Option<RequestId>, v: &mut View<Fetch>) {
            v.button("Cancel", Fetch::Cancel);
        }
        let app = App::new(None, view, |id, msg, commands| match msg {
            Fetch::Start => {
                let request = Request::get("https://example.com");
                *id = Some(commands.fetch(request.clone(), |_| panic!("cancelled")));
                commands.fetch(request, |_| Fetch::Answer);
            }
            Fetch::Cancel => commands.cancel_request(id.expect("request started")),
            Fetch::Answer => *id = None,
        });
        let mut app = Tester::new(app.on_start(Fetch::Start));
        app.tap("Cancel");
        app.tap("Cancel");
        app.reply(Reply::Response(Err(FetchError::new("offline"))));
        assert!(app.state().is_none());
        assert!(matches!(
            app.take_effects().as_slice(),
            [EffectKind::Fetch(_), EffectKind::CancelRequest(_)]
        ));
    }

    #[cfg(feature = "json")]
    #[test]
    fn cancelling_before_dispatch_never_starts_the_json_request() {
        let mut app = Tester::new(
            App::new(
                (),
                |_, _| {},
                |_, (), commands| {
                    let id = commands
                        .fetch_json::<u32>(Request::post("https://example.com"), |_| {
                            panic!("cancelled")
                        });
                    commands.cancel_request(id);
                },
            )
            .on_start(()),
        );
        assert!(app.take_effects().is_empty());
    }
}
