use rust_native_phone::{Color, HttpsLink, Keyboard, Router, TextStyle, View, routes};

use crate::state::Msg;

const PATTERN: &str = "https://gallery.example/items/*";

routes! {
    enum Place {
        Home => "/",
        Item { id: u32 } => "/items/{id}",
    }
}

#[derive(Debug)]
pub struct State {
    pub preview: String,
    pub received: Option<u32>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            preview: "https://gallery.example/items/42".into(),
            received: None,
        }
    }
}

pub fn item(url: &str) -> Option<u32> {
    if !url.starts_with("gallery://") && !HttpsLink::parse(PATTERN)?.matches(url) {
        return None;
    }
    let mut router = Router::new(Place::Home);
    router.open(url);
    match router.current() {
        Place::Item { id } => Some(*id),
        Place::Home => None,
    }
}

pub fn view(s: &State, v: &mut View<Msg>) {
    v.label("Preview a route").style(TextStyle::Headline);
    v.text_field(&s.preview, Msg::PreviewLink)
        .placeholder("Link to an item")
        .keyboard(Keyboard::Url);
    if let Some(id) = item(&s.preview) {
        v.label(format!("Would open item {id}"));
    } else {
        v.label("No matching item");
    }
    v.label("Try another number or change the host. This preview stays on the phone.")
        .color(Color::Secondary);
    v.divider();
    v.label("Last link received").style(TextStyle::Headline);
    if let Some(id) = s.received {
        v.label(format!("Opened item {id}"));
    } else {
        v.label("No link received yet");
    }
    v.label("Open gallery://items/7 from another app. The example website isn’t associated with Gallery.")
        .color(Color::Secondary);
}

#[cfg(test)]
mod tests {
    use rust_native_phone::{App, Tester};

    use super::*;
    use crate::{pages, state};

    #[test]
    fn previews_are_local_and_delivered_links_open_the_page() {
        let mut app = Tester::new(
            App::new(state::State::default(), pages::app, state::update).on_link(Msg::Link),
        );
        app.tap("App links");
        assert!(app.shows("Would open item 42"));
        app.type_text("Link to an item", "https://other.example/items/7");
        assert!(app.shows("No matching item"));
        assert!(app.shows("No link received yet"));
        assert!(app.take_effects().is_empty());
        app.go_back();
        let rules = [HttpsLink::parse(PATTERN).unwrap()];
        assert!(app.open_https_link("https://gallery.example/items/8?ref=mail", &rules));
        assert!(app.shows("Opened item 8"));
        app.open_link("gallery://items/7");
        assert!(app.shows("Opened item 7"));
        app.open_link("gallery://login?code=ignored");
        assert!(app.shows("Opened item 7"));
    }
}
