//! Every control and phone API on its own screen.

mod native;
mod pages;
mod state;
#[cfg(test)]
mod tests;
mod translations;

use rust_native_phone::App;

fn main() {
    rust_native_phone::run(
        App::new(state::State::default(), pages::app, state::update)
            .translations(translations::FILES)
            .expect("Gallery ships valid translations")
            .on_lifecycle(state::Msg::Lifecycle),
    );
}
