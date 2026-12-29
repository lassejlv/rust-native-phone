//! Every control and phone API on its own screen.

mod account;
mod activities;
mod controls;
mod layers;
mod links;
mod maps;
mod motion;
mod native;
mod pages;
mod push;
mod state;
mod streaming;
mod styling;
#[cfg(test)]
mod tests;
mod translations;

use rust_native_phone::App;

fn main() {
    rust_native_phone::run(
        App::new(state::State::default(), pages::app, state::update)
            .on_link(state::Msg::Link)
            .on_push(push::event)
            .translations(translations::FILES)
            .expect("Gallery ships valid translations")
            .on_lifecycle(state::Msg::Lifecycle),
    );
}
