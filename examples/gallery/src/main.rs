//! Every control and phone API on its own screen.

mod accessibility;
mod account;
mod activities;
mod adaptive;
mod background_location;
mod biometrics;
mod controls;
#[cfg(debug_assertions)]
mod devtools;
mod documents;
mod floating_map;
mod gestures;
mod layers;
mod links;
mod map_controls;
mod maps;
mod media;
mod motion;
mod native;
mod pages;
mod purchases;
mod push;
mod radios;
mod sheet;
mod state;
mod streaming;
mod styling;
mod surface;
#[cfg(test)]
mod tests;
mod translations;
mod typography;
mod web_socket;
mod work;

use rust_native_phone::App;

fn main() {
    let app = App::new(state::State::default(), pages::app, state::update)
        .on_link(state::Msg::Link)
        .on_push(push::event)
        .on_background_job(work::finished)
        .translations(translations::FILES)
        .expect("Gallery ships valid translations")
        .on_lifecycle(state::Msg::Lifecycle);
    #[cfg(debug_assertions)]
    let app = devtools::register(app);
    rust_native_phone::run(app);
}
