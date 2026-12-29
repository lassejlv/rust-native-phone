//! Exercise screen updates on the Rust side of the Kotlin bridge.
#![cfg(not(target_os = "ios"))]

#[path = "../src/props.rs"]
mod props;

use std::{cell::RefCell, sync::Arc};

use rust_native_phone_core::{
    App, Backend, Config, Effect, Element, Event, Node, NodeId, Runtime, Slot, Tree, Value,
};

#[derive(Default)]
struct Bridge {
    screens: RefCell<Vec<(NodeId, bool)>>,
    created: RefCell<Vec<NodeId>>,
}

impl Backend for Bridge {
    fn create(&self, id: NodeId, node: &Node, tree: &Tree) {
        self.created.borrow_mut().push(id);
        self.update(id, node, tree);
    }

    fn update(&self, id: NodeId, node: &Node, tree: &Tree) {
        let wire: serde_json::Value = serde_json::from_str(&props::props(id, node, tree)).unwrap();
        if matches!(node.element, Element::Screen(_)) {
            assert_eq!(wire["element"]["kind"], "screen");
            let hidden = wire["navigation_bar_hidden"].as_bool().unwrap();
            self.screens.borrow_mut().push((id, hidden));
        } else {
            assert!(wire.get("navigation_bar_hidden").is_none());
        }
    }

    fn language(&self) -> String {
        "en".into()
    }
    fn set_children(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn watch_location(&self, _: bool) {}
    fn scroll_to(&self, _: NodeId, _: NodeId) {}
    fn remove(&self, _: NodeId) {}
    fn commit(&self, _: &Tree) {}
    fn focus(&self, _: NodeId) {}
    fn perform(&self, _: Effect) {}
    fn configure(&self, _: Config) {}
}

#[test]
fn bar_only_changes_reach_kotlin_without_replacing_content() {
    let app = App::new(
        false,
        |&hidden, v| {
            v.navigation((), |nav| {
                nav.screen("Library", |_| {});
                nav.screen("Print", |v| {
                    v.button("Toggle", ()).key("toggle");
                })
                .navigation_bar_hidden(hidden)
                .key("print");
            });
        },
        |hidden, (), _| *hidden = !*hidden,
    );
    let runtime = Runtime::new(Bridge::default(), app.into_program(Arc::new(|| {})));
    runtime.start();
    let key = |key| runtime.renderer().tree().find_key(key).unwrap();
    let button = key("toggle");
    let screen = key("print");
    let bridge = runtime.backend();
    let created = bridge.created.take();
    assert!(created.contains(&button));
    for _ in 0..2 {
        runtime.send(Event::input(button, Slot::Press, Value::None));
    }
    assert!(bridge.created.borrow().is_empty());
    assert_eq!(
        bridge.screens.borrow()[1..],
        [(screen, false), (screen, true), (screen, false)]
    );
}
