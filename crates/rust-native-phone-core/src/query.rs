use std::fmt;

use crate::{
    Commands, FetchError, Request, RequestId, Response, Token, effect::next_token as next_request,
};

/// Data from a server, and how the latest request for it is going.
///
/// Keep it in the app's state. Start a request with [`fetch`](Self::fetch), give the answer to
/// [`receive`](Self::receive) and show it with [`ListBuilder::query`](crate::ListBuilder::query)
/// or [`View::query`](crate::View::query).
///
/// The last good data stays while newer data loads, and an answer to anything but the latest
/// request is ignored. So a slow answer for "a" can't replace the one for "ab".
#[derive(Clone, PartialEq, Eq)]
pub struct Query<T> {
    data: Option<T>,
    error: Option<FetchError>,
    waiting_for: Option<Token>,
}

impl<T> fmt::Debug for Query<T> {
    /// Leaves the data out, because it often belongs to the user.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Query")
            .field("has_data", &self.data.is_some())
            .field("error", &self.error)
            .field("is_loading", &self.is_loading())
            .finish()
    }
}

impl<T> Default for Query<T> {
    fn default() -> Self {
        Self {
            data: None,
            error: None,
            waiting_for: None,
        }
    }
}

/// What came back for a [`Query`]. Pass it to [`Query::receive`].
pub struct Answer<T> {
    request: Token,
    result: Result<T, FetchError>,
}

impl<T> fmt::Debug for Answer<T> {
    /// Leaves the data out, because it often belongs to the user.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answer")
            .field("error", &self.result.as_ref().err())
            .finish_non_exhaustive()
    }
}

impl<T> Query<T> {
    /// Start without data.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Start with data from somewhere else, such as what the app saved at the last launch.
    #[must_use]
    pub fn with_data(data: T) -> Self {
        Self {
            data: Some(data),
            ..Self::default()
        }
    }

    /// The last good data, even while newer data loads or after a refresh has failed.
    pub fn data(&self) -> Option<&T> {
        self.data.as_ref()
    }

    /// Change the data before the server confirms it, for example to remove a row right away.
    pub fn data_mut(&mut self) -> Option<&mut T> {
        self.data.as_mut()
    }

    /// Why the latest request failed, until the next one starts.
    pub fn error(&self) -> Option<&FetchError> {
        self.error.as_ref()
    }

    /// Whether a request is on its way.
    pub fn is_loading(&self) -> bool {
        self.waiting_for.is_some()
    }

    /// Take in an answer. Returns whether it was for the latest request.
    pub fn receive(&mut self, answer: Answer<T>) -> bool {
        if self.waiting_for != Some(answer.request) {
            return false;
        }
        self.waiting_for = None;
        match answer.result {
            Ok(data) => self.data = Some(data),
            Err(error) => self.error = Some(error),
        }
        true
    }

    /// Cancel the network request and keep the last good data.
    pub fn cancel<M: 'static>(&mut self, commands: &mut Commands<M>) {
        if let Some(token) = self.waiting_for.take() {
            commands.cancel_request(RequestId(token));
        }
    }
}

impl<T: 'static> Query<T> {
    /// Request data and read the answer yourself, for formats other than JSON.
    ///
    /// `read` runs on the UI thread and only gets answers with a status in the 200s.
    pub fn fetch_with<M: 'static>(
        &mut self,
        request: Request,
        read: impl FnOnce(Response) -> Result<T, FetchError> + 'static,
        commands: &mut Commands<M>,
        message: impl FnOnce(Answer<T>) -> M + 'static,
    ) {
        self.cancel(commands);
        let number = next_request();
        self.waiting_for = Some(number);
        self.error = None;
        commands.fetch_request(RequestId(number), request, move |response| {
            message(Answer {
                request: number,
                result: response.and_then(Response::ok).and_then(read),
            })
        });
    }
}

#[cfg(feature = "json")]
impl<T: serde::de::DeserializeOwned + 'static> Query<T> {
    /// Request data as JSON.
    pub fn fetch<M: 'static>(
        &mut self,
        request: Request,
        commands: &mut Commands<M>,
        message: impl FnOnce(Answer<T>) -> M + 'static,
    ) {
        let request = request.header("Accept", "application/json");
        self.fetch_with(request, |response| response.json(), commands, message);
    }
}

#[cfg(all(test, feature = "json"))]
mod tests {
    use super::*;
    use crate::{App, EffectKind, Reply, Tester, View};

    #[derive(Default)]
    struct State {
        numbers: Query<Vec<u32>>,
    }

    enum Msg {
        Load(&'static str),
        Loaded(Answer<Vec<u32>>),
    }

    fn view(s: &State, v: &mut View<Msg>) {
        v.button("Load", Msg::Load("/first"));
        v.button("Load more", Msg::Load("/second"));
        v.query(&s.numbers, Msg::Load("/first"), |numbers, v| {
            v.label(format!("{numbers:?}"));
        });
    }

    fn update(s: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
        match msg {
            Msg::Load(url) => s.numbers.fetch(Request::get(url), commands, Msg::Loaded),
            Msg::Loaded(answer) => {
                s.numbers.receive(answer);
            }
        }
    }

    fn launch() -> Tester<State, Msg> {
        Tester::new(App::new(State::default(), view, update))
    }

    fn answer(status: u16, body: &str) -> Reply {
        Reply::Response(Ok(Response {
            status,
            headers: Vec::new(),
            body: body.into(),
        }))
    }

    #[test]
    fn shows_the_decoded_answer() {
        let mut app = launch();
        app.tap("Load");
        assert!(app.state().numbers.is_loading());
        app.reply(answer(200, "[1, 2]"));
        assert!(!app.state().numbers.is_loading());
        assert!(app.shows("[1, 2]"));
    }

    #[test]
    fn an_older_answer_never_replaces_a_newer_one() {
        let mut app = launch();
        app.tap("Load");
        app.tap("Load more");
        let requests = app.take_requests();
        app.answer(&requests[1], answer(200, "[2]"));
        app.answer(&requests[0], answer(200, "[1]"));
        assert!(app.shows("[2]"));
    }

    #[test]
    fn an_older_answer_does_not_end_the_wait() {
        let mut app = launch();
        app.tap("Load");
        app.tap("Load more");
        let requests = app.take_requests();
        app.answer(&requests[0], answer(200, "[1]"));
        assert!(app.state().numbers.is_loading());
        assert!(app.state().numbers.data().is_none());
    }

    #[test]
    fn cancel_stops_the_native_refresh_and_keeps_the_last_answer() {
        let mut app = Tester::new(
            App::new(
                Query::with_data(4_u32),
                |_, v| {
                    v.button("Stop", None);
                },
                |query, msg, commands| match msg {
                    Some(()) => {
                        query.fetch(Request::get("/refresh"), commands, |_| panic!("cancelled"))
                    }
                    None => query.cancel(commands),
                },
            )
            .on_start(Some(())),
        );
        let request = app.take_requests().remove(0);
        app.tap("Stop");
        app.answer(&request, answer(200, "8"));
        assert_eq!(
            app.take_effects(),
            [EffectKind::CancelRequest(request.token)]
        );
        assert_eq!(app.state().data(), Some(&4));
        assert!(!app.state().is_loading());
        assert!(app.state().error().is_none());
    }

    #[test]
    fn a_new_query_ignores_answers_to_the_one_it_replaced() {
        let mut first = Query::<u32>::new();
        first.waiting_for = Some(next_request());
        let late = Answer {
            request: first.waiting_for.unwrap_or_default(),
            result: Ok(1),
        };
        let mut second = Query::<u32>::new();
        second.waiting_for = Some(next_request());
        assert!(!second.receive(late));
        assert_eq!(second.data(), None);
    }

    #[test]
    fn failures_offer_another_try_and_keep_old_data() {
        let mut app = launch();
        app.tap("Load");
        app.reply(answer(500, "[9]"));
        assert_eq!(
            app.state().numbers.error().and_then(FetchError::status),
            Some(500)
        );
        app.tap("Try again");
        app.reply(answer(200, "[1]"));
        app.tap("Load");
        app.reply(answer(200, "not json"));
        assert!(app.state().numbers.error().is_some());
        assert!(app.shows("[1]"), "the old data stays");
    }

    #[test]
    fn a_list_offers_another_try_in_a_row() {
        fn view(s: &State, v: &mut View<Msg>) {
            v.list(|list| {
                list.query(&s.numbers, Msg::Load("/first"), |numbers, list| {
                    list.section(format!("{numbers:?}"), |_| {});
                });
            });
        }
        let mut app =
            Tester::new(App::new(State::default(), view, update).on_start(Msg::Load("/first")));
        app.reply(answer(500, ""));
        app.tap("Try again");
        app.reply(answer(200, "[1]"));
        assert!(app.shows("[1]"));
    }

    #[test]
    fn asks_the_server_for_json() {
        let mut app = launch();
        app.tap("Load");
        let effects = app.take_effects();
        let [EffectKind::Fetch(request)] = effects.as_slice() else {
            panic!("expected one request, got {effects:?}");
        };
        assert!(
            request
                .headers
                .contains(&("Accept".into(), "application/json".into()))
        );
    }
}
