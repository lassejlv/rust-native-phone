use rust_native_phone::{App, EffectKind, FetchError, Photo, PhotoError, Reply, Response, Tester};

use crate::{
    pages,
    state::{Msg, Page, State, update},
};

fn launch() -> Tester<State, Msg> {
    Tester::new(App::new(State::default(), pages::app, update))
}

#[test]
fn every_page_opens_and_closes() {
    let mut app = launch();
    for page in Page::ALL {
        app.tap(page.title());
        assert_eq!(app.state().open, Some(page));
        app.go_back();
        assert_eq!(app.state().open, None);
    }
}

#[test]
fn the_amount_refuses_letters_and_long_numbers() {
    let mut app = launch();
    app.tap(Page::Inputs.title());
    app.type_text("Up to five digits", "123");
    app.type_text("Up to five digits", "123a");
    app.type_text("Up to five digits", "123456");
    assert_eq!(app.state().amount, "123");
}

#[test]
fn closing_the_first_sheet_closes_both() {
    let mut app = launch();
    app.tap(Page::Dialogs.title());
    app.tap("Sheet");
    app.tap("Open another");
    app.tap("Close both");
    assert!(!app.shows("A sheet"));
    assert!(!app.shows("On top of the first"));
}

#[test]
fn a_failed_request_says_why() {
    let mut app = launch();
    app.tap(Page::Network.title());
    app.tap("Fetch");
    app.reply(Reply::Response(Err(FetchError::new("offline"))));
    assert!(app.shows("Failed: offline"));
}

#[test]
fn streaming_shows_headers_and_lines_until_cancelled() {
    let mut app = launch();
    app.tap(Page::Streaming.title());
    app.tap("Stream events");
    app.reply(Reply::Response(Ok(Response {
        status: 200,
        headers: vec![
            ("content-type".into(), "text/event-stream".into()),
            ("date".into(), "today".into()),
        ],
        body: vec![],
    })));
    assert!(app.shows("HTTP 200 · text/event-stream · 2 headers"));
    app.reply(Reply::Chunk(b"data: ready\r\n\r\n".to_vec()));
    assert!(app.shows("data: ready"));
    app.tap("Cancel request");
    assert!(app.shows("Cancelled"));
    app.tap("Fetch headers");
    app.go_back();
    assert_eq!(
        app.take_effects()
            .iter()
            .filter(|kind| matches!(kind, EffectKind::CancelRequest(_)))
            .count(),
        2
    );
}

#[test]
fn leaving_search_stops_the_query() {
    let mut app = launch();
    app.tap(Page::Search.title());
    let request = app.take_requests().remove(0);
    app.go_back();
    assert_eq!(
        app.take_effects(),
        [EffectKind::CancelRequest(request.token)]
    );
    assert!(!app.state().found.is_loading());
}

#[test]
fn copying_puts_text_on_the_clipboard() {
    let mut app = launch();
    app.tap(Page::Phone.title());
    app.tap("Copy");
    assert_eq!(
        app.take_effects(),
        [EffectKind::Copy("Copied from Rust".into())]
    );
}

#[test]
fn a_secret_can_be_kept_read_and_forgotten() {
    let mut app = launch();
    app.tap(Page::Phone.title());
    app.tap("Keep a secret");
    app.tap("Read");
    assert!(app.shows("The secret is s3cr3t"));
    app.tap("Forget");
    app.tap("Read");
    assert!(app.shows("There is no secret"));
}

#[test]
fn bundle_page_explains_apple_resources() {
    let mut app = launch();
    app.tap(Page::Bundle.title());
    assert!(app.shows("Privacy manifest"));
}

#[test]
fn search_shows_what_the_server_found() {
    let mut app = launch();
    app.tap(Page::Search.title());
    app.reply(Reply::Response(Err(FetchError::new("offline"))));
    app.tap("Try again");
    app.reply(Reply::Response(Ok(Response {
        status: 200,
        headers: Vec::new(),
        body: r#"{"crates": [{"name": "serde", "description": null, "downloads": 5, "id": "x"}]}"#
            .into(),
    })));
    assert!(app.shows("No description"));
}

#[test]
fn a_chosen_photo_shows_and_a_change_of_mind_keeps_it() {
    let mut app = launch();
    app.tap(Page::Camera.title());
    app.tap("Choose a photo");
    app.reply(Reply::Photo(Ok(Photo::new("photo.jpg"))));
    assert!(app.state().photo.is_some());
    app.tap("Take a photo");
    app.reply(Reply::Photo(Err(PhotoError::Cancelled)));
    assert!(app.state().photo.is_some());
    assert!(app.shows("You changed your mind"));
}
