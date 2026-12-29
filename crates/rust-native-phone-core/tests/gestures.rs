//! Touch events and ordering through the same app loop as the two backends.

use rust_native_phone_core::{App, DragItem, Gesture, Reorder, Role, SwipeDirection, Tester};

#[derive(Debug, PartialEq)]
enum Msg {
    Tap,
    Double,
    Hold,
    Menu,
    Swipe(SwipeDirection),
    Pinch(Gesture),
    Rotate(Gesture),
    Drop(DragItem),
}

#[test]
fn distinct_recognizers_do_not_echo_taps_or_turn_cancel_into_end() {
    let mut app = Tester::new(App::new(
        Vec::new(),
        |_, v| {
            v.scroll(|v| {
                v.column(|_| {})
                    .key("pad")
                    .on_tap(Msg::Tap)
                    .on_double_tap(Msg::Double)
                    .on_long_press(Msg::Hold)
                    .on_pinch(Msg::Pinch)
                    .on_rotation(Msg::Rotate)
                    .on_swipe(Msg::Swipe);
            })
            .key("scroll")
            .dismiss_keyboard_on_drag();
        },
        |events, msg, _| events.push(msg),
    ));
    app.tap("pad");
    app.double_tap("pad");
    app.long_press("pad");
    app.pinch("pad", Gesture::Began(1.02));
    app.rotate("pad", Gesture::Began(-0.1));
    app.pinch("pad", Gesture::Changed(1.3));
    app.rotate("pad", Gesture::Cancelled);
    app.pinch("pad", Gesture::Ended(1.5));
    app.drag("scroll");
    app.swipe_direction("pad", SwipeDirection::Down);
    assert_eq!(
        *app.state(),
        [
            Msg::Tap,
            Msg::Double,
            Msg::Hold,
            Msg::Pinch(Gesture::Began(1.02)),
            Msg::Rotate(Gesture::Began(-0.1)),
            Msg::Pinch(Gesture::Changed(1.3)),
            Msg::Rotate(Gesture::Cancelled),
            Msg::Pinch(Gesture::Ended(1.5)),
            Msg::Swipe(SwipeDirection::Down),
        ]
    );
}

#[test]
fn only_matching_drops_run_and_holds_keep_their_priority() {
    let mut app = Tester::new(App::new(
        Vec::new(),
        |events, v| {
            v.row(|_| {})
                .key("ink")
                .draggable(DragItem::new("ink", "a:b/色"));
            v.row(|_| {})
                .key("tooltip")
                .draggable(DragItem::new("ink", 2))
                .on_long_press(Msg::Hold);
            v.row(|_| {})
                .key("menu")
                .context_menu([("Open", Msg::Menu)])
                .draggable(DragItem::new("ink", 3));
            v.row(|_| {})
                .key("empty")
                .draggable(DragItem::new("ink", ""));
            v.row(|_| {}).key("other").on_drop("paper", Msg::Drop);
            if events.len() < 3 {
                v.row(|_| {}).key("print").on_drop("ink", Msg::Drop);
            }
        },
        |events, msg, _| events.push(msg),
    ));
    assert!(!app.drag_and_drop("tooltip", "print"));
    app.long_press("tooltip");
    assert!(!app.drag_and_drop("menu", "print"));
    app.choose_menu("menu", "Open");
    assert!(!app.drag_and_drop("ink", "other"));
    assert!(!app.drag_and_drop("empty", "print"));
    assert!(!app.drag_and_drop("ink", "outside"));
    assert!(app.drag_and_drop("ink", "print"));
    assert!(!app.drag_and_drop("ink", "print"));
    assert_eq!(
        *app.state(),
        [
            Msg::Hold,
            Msg::Menu,
            Msg::Drop(DragItem::new("ink", "a:b/色"))
        ]
    );
}

#[test]
fn reorder_uses_current_indices_and_keeps_keys_without_notifying_on_render() {
    enum Action {
        Move(Reorder),
        Reverse,
    }
    let mut app = Tester::new(App::new(
        (vec!["a", "b", "c"], Vec::new()),
        |(order, _), v| {
            v.button("Reverse", Action::Reverse);
            v.list(|list| {
                list.section("First", |rows| {
                    for key in order {
                        rows.row(key, |v| {
                            v.label(*key);
                        })
                        .swipe("Reverse", Role::Normal, Action::Reverse);
                    }
                })
                .key("section")
                .on_reorder(Action::Move);
                list.section("Second", |rows| {
                    rows.row("x", |_| {}).on_long_press(Action::Reverse);
                    rows.row("y", |_| {})
                        .context_menu([("Reverse", Action::Reverse)]);
                    rows.row("z", |_| {});
                })
                .on_reorder(Action::Move);
            });
        },
        |(order, moves), action, _| match action {
            Action::Move(change) => {
                let row = order.remove(change.from);
                order.insert(change.to, row);
                moves.push(change);
            }
            Action::Reverse => order.reverse(),
        },
    ));
    let original = app.node("section").unwrap().children.clone();
    app.tap("Reverse");
    assert!(app.state().1.is_empty());
    assert!(!app.drag_and_drop("a", "a"));
    assert!(!app.drag_and_drop("a", "x"));
    assert!(!app.drag_and_drop("x", "z"));
    assert!(!app.drag_and_drop("y", "z"));
    assert!(app.drag_and_drop("a", "c"));
    assert_eq!(app.state().0, ["a", "c", "b"]);
    assert_eq!(
        app.node("section").unwrap().children,
        [original[0], original[2], original[1]]
    );
    assert_eq!(
        app.state().1,
        [Reorder {
            key: "a".into(),
            target: "c".into(),
            from: 2,
            to: 0
        }]
    );
    app.swipe("c", 0);
    assert_eq!(app.state().0, ["b", "c", "a"]);
    assert_eq!(app.state().1.len(), 1);
}

#[test]
fn invalid_keys_disable_reorder_and_the_app_can_decline_a_move() {
    for keys in [["x", "y", "x"], ["x", "y", ""], ["x", "y", "z"]] {
        let mut app = Tester::new(App::new(
            0,
            move |_, v| {
                v.list(|list| {
                    list.section("", |rows| {
                        for key in keys {
                            rows.row(key, |_| {});
                        }
                    })
                    .key("section")
                    .on_reorder(|_| ());
                });
            },
            |count, (), _| *count += 1,
        ));
        let previous = app.node("section").unwrap().children.clone();
        let valid = keys[2] == "z";
        assert_eq!(app.drag_and_drop("x", "y"), valid);
        assert_eq!(*app.state(), i32::from(valid));
        assert_eq!(app.node("section").unwrap().children, previous);
    }
}
