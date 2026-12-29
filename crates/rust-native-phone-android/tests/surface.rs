//! Check Android's wire format and interruption handling without a JVM.

#[path = "../src/animation/players.rs"]
mod players;

use players::Players;
use rust_native_phone_core::{
    Animation, App, Color, GradientDirection, GradientStop, Node, Tester, View,
};
use serde_json::{json, to_value};

fn panel() -> Node {
    let app = Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.column(|_| {})
                .key("panel")
                .width_weight(3.0)
                .corners([0.0, 4.0, 8.0, 12.0])
                .clip()
                .linear_gradient(
                    GradientDirection::Horizontal,
                    [
                        GradientStop::new(0.0, Color::Clear, 1.0),
                        GradientStop::new(0.25, Color::adaptive(0xff8800, 0xffcc00), 0.5),
                        GradientStop::new(1.0, Color::Accent, 1.0),
                    ],
                )
                .translate(8.0, -4.0)
                .animate(Animation::Spring)
                .slide(0.0, 20.0, Animation::EaseOut);
        },
        |_, _, _| {},
    ));
    app.node("panel").unwrap().clone()
}

#[test]
fn android_receives_stops_and_clipping_without_changing_the_legacy_gradient() {
    let node = panel();
    let decoration = &to_value(&node.element).unwrap()["decoration"];
    assert_eq!(decoration["clip"], true);
    assert_eq!(decoration["corners"], json!([0.0, 4.0, 8.0, 12.0]));
    assert!(decoration["gradient"].is_null());
    let gradient = &decoration["linear_gradient"];
    assert_eq!(gradient[0], "horizontal");
    assert_eq!(
        gradient[1][1],
        json!({"position":0.25,"color":"#ff8800/#ffcc00","alpha":0.5})
    );
    let common = to_value(&node.common).unwrap();
    assert_eq!(common["width_weight"], 3.0);
    assert_eq!(common["motion"]["transition"], "ease_out");
}

#[test]
fn keyed_reinsertion_resumes_only_the_same_parents_exit() {
    let node = panel();
    let mut players = Players::default();
    players.set(2, &node, true);
    let start = players.frame(2, 0.0, false, false, None).unwrap();
    assert_eq!((start.x, start.y), (8.0, 16.0));
    players.frame(2, 0.2, false, false, None);
    assert!(players.exit(2));
    players.remove(2);
    let mid = players.frame(2, 0.1, false, false, None).unwrap();
    assert!(mid.running && mid.y > -4.0 && mid.y < 16.0);
    players.set(
        3,
        &Node {
            parent: 99,
            ..node.clone()
        },
        true,
    );
    assert_eq!(players.frame(3, 0.0, false, false, None), Some(start));
    players.set(4, &node, true);
    assert_eq!(players.frame(4, 0.0, false, false, None), Some(mid));
    assert!(players.frame(2, 0.0, false, false, None).is_none());
    assert!(players.exit(4));
    assert!(!players.frame(4, 0.0, false, true, None).unwrap().running);
    assert!(players.frame(4, 0.0, false, false, None).is_none());
}
