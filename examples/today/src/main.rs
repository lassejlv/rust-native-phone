//! A small tasks app. The same code runs on iOS and Android.

mod state;
#[cfg(test)]
mod tests;
mod view;

use rust_native_phone::{App, Weight};

fn main() {
    rust_native_phone::run(
        App::new(state::State::load(), view::app, state::update)
            .on_link(state::Msg::Link)
            .title_weight(Weight::Medium),
    );
}
