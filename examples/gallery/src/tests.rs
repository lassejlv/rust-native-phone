use rust_native_phone::{App, EffectKind, FetchError, Reply, Tester};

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
fn copying_puts_text_on_the_clipboard() {
    let mut app = launch();
    app.tap(Page::Phone.title());
    app.tap("Copy");
    assert_eq!(
        app.take_effects(),
        [EffectKind::Copy("Copied from Rust".into())]
    );
}
