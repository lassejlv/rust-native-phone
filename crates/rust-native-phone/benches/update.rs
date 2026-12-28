//! How long one key press takes in an app with a long list: update, view and diff together.

use std::time::Instant;

use rust_native_phone::{App, Commands, Tester, View};

const ROUNDS: u32 = 200;

struct State {
    text: String,
    rows: u32,
}

fn view(s: &State, v: &mut View<String>) {
    v.text_field(&s.text, |text| text).key("field");
    v.list(|list| {
        list.section("Rows", |rows| {
            for number in 0..s.rows {
                rows.row(number, |v| {
                    v.label(format!("Row {number}"));
                    v.spacer();
                    v.label("Value");
                })
                .on_tap(String::new());
            }
        });
    });
}

fn update(s: &mut State, text: String, _: &mut Commands<String>) {
    s.text = text;
}

fn main() {
    for rows in [10, 100, 1_000, 5_000] {
        let text = String::new();
        let mut app = Tester::new(App::new(State { text, rows }, view, update));
        let start = Instant::now();
        for round in 0..ROUNDS {
            app.type_text("field", &round.to_string());
        }
        println!(
            "{rows:>5} rows: {:?} per key press",
            start.elapsed() / ROUNDS
        );
    }
}
