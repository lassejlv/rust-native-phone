//! Exercise the multipliers UIKit installs on a row of native children.

#[path = "../src/row_widths.rs"]
mod row_widths;

use std::{cell::RefCell, sync::Arc};

use rust_native_phone_core::{
    App, Backend, Config, Effect, Element, Event, Node, NodeId, Runtime, Slot, Tree, Value, View,
};

#[derive(Default)]
struct Rows(RefCell<Vec<Vec<(String, f64)>>>);

impl Backend for Rows {
    fn create(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn update(&self, _: NodeId, _: &Node, _: &Tree) {}
    fn remove(&self, _: NodeId) {}
    fn commit(&self, _: &Tree) {}
    fn focus(&self, _: NodeId) {}
    fn scroll_to(&self, _: NodeId, _: NodeId) {}
    fn perform(&self, _: Effect) {}
    fn configure(&self, _: Config) {}
    fn watch_location(&self, _: bool) {}
    fn language(&self) -> String {
        "en".into()
    }

    fn set_children(&self, _: NodeId, row: &Node, tree: &Tree) {
        let Element::Row(stack) = &row.element else {
            return;
        };
        let mut available = row.common.width.unwrap()
            - stack.padding.start
            - stack.padding.end
            - stack.spacing * (row.children.len() - 1) as f32;
        let mut ratios = row_widths::relative(row.children.iter().filter_map(|id| {
            let node = tree.get(*id).unwrap();
            available -= node.common.width.unwrap_or_default();
            node.common
                .width_weight
                .map(|weight| (node.key.clone(), weight))
        }));
        let anchor = f64::from(available) / ratios.iter().map(|(_, ratio)| ratio).sum::<f64>();
        for (_, width) in &mut ratios {
            *width *= anchor;
        }
        self.0.borrow_mut().push(ratios);
    }
}

#[test]
fn remaining_width_after_fixed_siblings_padding_and_gaps_follows_the_current_weights() {
    let app = App::new(
        false,
        |flip, v: &mut View<()>| {
            v.row(|v| {
                v.label("A")
                    .key("left")
                    .width_weight(if *flip { 2.0 } else { 1.0 });
                v.spacer().key("fixed").width_weight(10.0).width(30.0);
                v.label("B")
                    .key("right")
                    .width(42.0)
                    .width_weight(if *flip { 1.0 } else { 2.0 });
            })
            .key("row")
            .width(360.0)
            .spacing(5.0)
            .padding(10.0);
            v.button("Flip", ()).key("flip");
        },
        |flip, (), _| *flip = !*flip,
    );
    let runtime = Runtime::new(Rows::default(), app.into_program(Arc::new(|| {})));
    runtime.start();
    let button = runtime.renderer().tree().find_key("flip").unwrap();
    runtime.send(Event::input(button, Slot::Press, Value::None));
    assert_eq!(
        *runtime.backend().0.borrow(),
        [
            [("right".into(), 200.0), ("left".into(), 100.0)],
            [("left".into(), 200.0), ("right".into(), 100.0)],
        ]
    );
}
