//! Window layout behavior through the public app and tester interfaces.

use rust_native_phone_core::{
    App, Element, Insets, Size, SizeClass, SplitPane, Tester, View, WindowMetrics,
};

#[cfg(not(target_os = "android"))]
const ROOMY: SizeClass = SizeClass::Regular;
#[cfg(target_os = "android")]
const ROOMY: SizeClass = SizeClass::Medium;

#[test]
fn resizing_changes_the_window_not_the_display_or_the_launch_state() {
    let view = |_: &Vec<WindowMetrics>, v: &mut View<WindowMetrics>| {
        if let Some(metrics) = v.window() {
            let size = metrics.available();
            v.label(format!("{} × {}", size.width, size.height));
        } else {
            v.label("Waiting for layout");
        }
    };
    let mut app = Tester::new(
        App::new(vec![], view, |changes, metrics, _| changes.push(metrics))
            .on_window(|metrics| metrics),
    );
    assert!(app.shows("Waiting for layout"));
    let full = WindowMetrics {
        screen: Size::new(1024.0, 768.0),
        window: Size::new(1024.0, 768.0),
        safe_area: Insets {
            top: 24.0,
            bottom: 20.0,
            ..Insets::default()
        },
        width_class: ROOMY,
        height_class: ROOMY,
    };
    app.resize(full);
    assert!(app.shows("1024 × 724"));
    let narrow = WindowMetrics {
        window: Size::new(375.5, 768.0),
        width_class: SizeClass::Compact,
        ..full
    };
    app.resize(narrow);
    app.resize(narrow);
    assert!(app.shows("375.5 × 724"));
    assert_eq!(*app.state(), [full, narrow]);
}

#[test]
fn split_uses_window_classes_safe_width_and_the_selected_detail() {
    let view = |pane: &SplitPane, v: &mut View<SplitPane>| {
        v.split_view(
            *pane,
            |_| SplitPane::Primary,
            |nav| {
                nav.screen("Items", |v| {
                    v.button("Select", SplitPane::Detail);
                });
            },
            |nav| {
                nav.screen("Details", |v| {
                    v.adaptive_stack(700.0, |v| {
                        v.label("Title");
                        v.label("Subtitle");
                    })
                    .key("metadata");
                });
            },
        );
    };
    let mut app = Tester::new(App::new(SplitPane::Primary, view, |pane, next, _| {
        *pane = next
    }));
    assert!(!app.shows("Details"));
    let wide = WindowMetrics {
        screen: Size::new(1200.0, 900.0),
        window: Size::new(700.0, 800.0),
        safe_area: Insets::default(),
        width_class: ROOMY,
        height_class: ROOMY,
    };
    app.resize(wide);
    assert!(app.is_split());
    assert!(matches!(
        app.node("metadata").unwrap().element,
        Element::Row(_)
    ));
    app.tap("Select");
    app.resize(WindowMetrics {
        safe_area: Insets {
            start: 101.0,
            ..Insets::default()
        },
        ..wide
    });
    assert!(!app.is_split());
    assert!(matches!(
        app.node("metadata").unwrap().element,
        Element::Column(_)
    ));
    app.resize(wide);
    app.resize(WindowMetrics {
        height_class: SizeClass::Compact,
        ..wide
    });
    assert!(!app.is_split());
    assert_eq!(*app.state(), SplitPane::Detail);
    app.go_back();
    assert_eq!(*app.state(), SplitPane::Primary);
    assert!(!app.shows("Details"));
}

#[cfg(not(target_os = "ios"))]
#[test]
fn android_breakpoints_follow_the_window_even_on_a_large_display() {
    let screen = Size::new(1800.0, 1200.0);
    for (width, height, horizontal, vertical, split) in [
        (599.5, 900.0, SizeClass::Compact, SizeClass::Expanded, false),
        (600.0, 480.0, SizeClass::Medium, SizeClass::Medium, true),
        (839.5, 479.5, SizeClass::Medium, SizeClass::Compact, false),
        (840.0, 899.5, SizeClass::Expanded, SizeClass::Medium, true),
        (1200.0, 900.0, SizeClass::Large, SizeClass::Expanded, true),
        (
            1600.0,
            960.0,
            SizeClass::ExtraLarge,
            SizeClass::Expanded,
            true,
        ),
    ] {
        let size = Size::new(width, height);
        let m = WindowMetrics::android(screen, size, Insets::default());
        assert_eq!(
            (m.width_class, m.height_class),
            (horizontal, vertical),
            "{size:?}"
        );
        assert_eq!(m.is_split(), split, "{size:?}");
    }
}
