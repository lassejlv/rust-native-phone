//! Check UIKit page placement policy against the Rust view tree without a simulator.
#![cfg(not(target_os = "android"))]

#[path = "../src/page/edge.rs"]
mod edge;

use edge::Edge;
use rust_native_phone_core::{
    App, Element, Insets, Size, SizeClass, SplitPane, Tester, View, WindowMetrics,
};

#[test]
fn scroll_content_uses_the_panes_safe_sides_but_containers_keep_their_full_width() {
    let view = |_: &(), v: &mut View<()>| {
        v.split_view(
            SplitPane::Detail,
            |_| (),
            |nav| {
                nav.screen("Library", |v| {
                    v.list(|_| {}).key("list");
                });
            },
            |nav| {
                nav.screen("Item", |v| {
                    v.scroll(|v| {
                        v.label("Value");
                    })
                    .key("detail");
                });
            },
        );
        v.layers(|_| {}).key("layers");
    };
    let mut app = Tester::new(App::new((), view, |_, _, _| {}));
    for (window, width_class, split) in [
        (Size::new(466.0, 678.0), SizeClass::Compact, false),
        (Size::new(951.0, 669.0), SizeClass::Regular, true),
    ] {
        app.resize(WindowMetrics {
            window,
            screen: window,
            width_class,
            height_class: SizeClass::Regular,
            safe_area: Insets {
                end: 84.0,
                bottom: 34.0,
                ..Insets::default()
            },
        });
        assert_eq!(app.is_split(), split);
        let edge = |key| Edge::of(&app.node(key).unwrap().element);
        assert!(edge("detail").safe_sides());
        assert_eq!(edge("detail"), Edge::Scrolls);
        assert!(!edge("layers").safe_sides());
        assert!(!edge("list").safe_sides());
    }
    assert!(!Edge::of(&Element::Split).safe_sides());
}
