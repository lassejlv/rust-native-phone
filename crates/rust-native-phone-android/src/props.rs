use rust_native_phone_core::{Common, Element, Node, NodeId, Tree};
use serde::Serialize;

#[derive(Serialize)]
struct Props<'node> {
    element: &'node Element,
    common: &'node Common,
    #[serde(skip_serializing_if = "Option::is_none")]
    navigation_bar_hidden: Option<bool>,
}

pub(crate) fn props(id: NodeId, node: &Node, tree: &Tree) -> String {
    serde_json::to_string(&Props {
        element: &node.element,
        common: &node.common,
        navigation_bar_hidden: matches!(node.element, Element::Screen(_))
            .then(|| tree.navigation_bar_hidden(id)),
    })
    .expect("elements only hold plain values")
}
