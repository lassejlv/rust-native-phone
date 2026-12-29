//! Accessibility semantics and message routing without a screen reader.

use rust_native_phone_core::{AccessibilityGroup, App, EffectKind, Icon, Role, Tester};

#[test]
fn groups_recompute_when_an_interactive_descendant_appears_or_leaves() {
    let mut app = Tester::new(App::new(
        false,
        |expanded, v| {
            v.row(|v| {
                v.icon(Icon::Star).key("star").accessibility_hidden(true);
                v.column(|v| {
                    v.label("Record");
                    if *expanded {
                        v.button("Close", false).key("close");
                    }
                })
                .key("details");
            })
            .key("group")
            .accessibility_group("Record details")
            .on_tap(true);
        },
        |expanded, open, commands| {
            *expanded = open;
            commands.accessibility_focus(if open { "close" } else { "group" });
        },
    ));
    assert_eq!(
        app.semantics("group").unwrap().group,
        Some(AccessibilityGroup::Combined)
    );
    assert!(app.semantics("details").unwrap().hidden);
    app.tap("Record details");
    assert_eq!(
        app.semantics("group").unwrap().group,
        Some(AccessibilityGroup::Container)
    );
    assert!(app.semantics("details").is_none());
    assert!(app.semantics("star").unwrap().hidden);
    assert_eq!(app.accessibility_focused().as_deref(), Some("close"));
    app.tap("Close");
    assert_eq!(app.accessibility_focused().as_deref(), Some("group"));
}

#[test]
fn grouped_links_and_custom_actions_remain_independent() {
    let mut app = Tester::new(App::new(
        0,
        |_, v| {
            v.column(|v| {
                v.rich_label(|text| {
                    text.link("Read more", 1);
                });
            })
            .key("links")
            .accessibility_group("Links");
            v.row(|v| {
                v.label("Rating").accessibility_actions([("Increase", 2)]);
            })
            .key("ratings")
            .accessibility_group("Ratings");
        },
        |s, value, _| *s += value,
    ));
    for key in ["links", "ratings"] {
        assert_eq!(
            app.semantics(key).unwrap().group,
            Some(AccessibilityGroup::Container)
        );
    }
    app.tap_link("Read more");
    app.accessibility_action("Rating", "Increase");
    assert_eq!(*app.state(), 3);
}

#[test]
fn row_actions_use_current_handlers_and_do_not_replace_tap_or_swipe() {
    let mut app = Tester::new(App::new(
        0,
        |count, v| {
            v.list(|list| {
                list.section("", |rows| {
                    rows.row("row", |v| {
                        v.label("Files");
                    })
                    .accessibility_group("File count")
                    .accessibility_value(count.to_string())
                    .accessibility_selected(*count > 0)
                    .accessibility_hint("Adds one")
                    .accessibility_actions([
                        ("Double", *count * 2),
                        ("Clear", -1),
                        ("Add ten", *count + 10),
                    ])
                    .on_tap(*count + 1)
                    .swipe("Clear", Role::Normal, 0);
                });
            });
        },
        |count: &mut i32, n, _| *count = n,
    ));
    app.tap("File count");
    app.accessibility_action("row", "Double");
    app.accessibility_action("File count", "Add ten");
    let s = app.semantics("File count").unwrap();
    assert_eq!(s.value.as_deref(), Some("12"));
    assert!(s.selected);
    assert_eq!(s.hint.as_deref(), Some("Adds one"));
    assert_eq!(s.actions, ["Double", "Add ten"]);
    app.swipe("File count", 0);
    assert_eq!(*app.state(), 0);
}

#[test]
fn focus_resolves_after_render_and_ignores_hidden_and_missing_targets() {
    let mut app = Tester::new(App::new(
        false,
        |open, v| {
            v.text_field("", |_| "missing").key("editor");
            v.button("Show", "heading");
            v.button("Hide", "hidden");
            v.button("Remove", "missing");
            v.column(|v| {
                v.label("Hidden").key("hidden");
            })
            .accessibility_hidden(true);
            if *open {
                v.label("Results").key("heading").accessibility_header(true);
            }
        },
        |open, key, commands| {
            *open = key != "missing";
            commands.focus("editor");
            commands.accessibility_focus(key);
            commands.announce("  ");
            commands.announce("Updated");
        },
    ));
    app.tap("Show");
    assert!(app.semantics("heading").unwrap().header);
    assert_eq!(app.accessibility_focused().as_deref(), Some("heading"));
    assert_eq!(app.focused().as_deref(), Some("editor"));
    assert_eq!(app.take_effects(), [EffectKind::Announce("Updated".into())]);
    app.tap("Hide");
    assert_eq!(app.accessibility_focused().as_deref(), Some("heading"));
    app.tap("Remove");
    assert_eq!(app.accessibility_focused(), None);
}

#[test]
fn unavailable_actions_are_not_advertised() {
    let app = Tester::new(App::new(
        (),
        |_, v| {
            v.button("Send", ())
                .key("native")
                .accessibility_actions([("Send later", ())])
                .enabled(false);
            v.label("Archive")
                .key("status")
                .accessibility_disabled(true)
                .accessibility_actions([("Load", ())]);
            v.label("Mark")
                .key("mark")
                .accessibility_hidden(true)
                .accessibility_actions([("Show", ())]);
        },
        |_, (), _| {},
    ));
    for key in ["native", "status", "mark"] {
        assert!(app.semantics(key).unwrap().actions.is_empty());
    }
}

#[test]
fn overrides_drop_when_the_same_key_returns_to_native_defaults() {
    let mut app = Tester::new(App::new(
        true,
        |editing, v| {
            let button = v.button("Close", false).key("close");
            if *editing {
                button
                    .accessibility("Close editor")
                    .accessibility_actions([("Discard", false), ("Discard", true), (" ", true)])
                    .accessibility_hint("Loses unsaved edits");
            }
        },
        |editing, value, _| *editing = value,
    ));
    assert_eq!(app.semantics("close").unwrap().actions, ["Discard"]);
    app.accessibility_action("Close editor", "Discard");
    assert!(app.semantics("close").is_none());
    assert!(app.node("close").unwrap().common.accessibility.is_none());
    app.tap("Close");
}

#[cfg(all(feature = "json", feature = "serde"))]
#[test]
fn android_receives_a_separate_label_and_native_semantics() {
    let app = Tester::new(App::new(
        (),
        |_, v| {
            v.row(|v| {
                v.label("Sun");
            })
            .key("day")
            .accessibility_group("Sunday")
            .accessibility_actions([("Choose", ())])
            .accessibility_value("Tomorrow")
            .accessibility_header(true);
        },
        |_, (), _| {},
    ));
    let node = app.node("day").unwrap();
    let props = serde_json::to_value(&node.common).unwrap();
    assert_eq!(props["accessibility"], "Sunday");
    assert_eq!(
        props["semantics"],
        serde_json::json!({
            "group": "combined", "value": "Tomorrow", "header": true, "selected": false,
            "actions": ["Choose"], "hidden": false, "disabled": false, "hint": null
        })
    );
}

#[test]
#[should_panic(expected = "no accessibility action")]
fn tester_rejects_actions_in_a_hidden_subtree() {
    let mut app = Tester::new(App::new(
        (),
        |_, v| {
            v.column(|v| {
                v.label("Preview").accessibility_actions([("Load", ())]);
            })
            .accessibility_hidden(true);
        },
        |_, (), _| {},
    ));
    app.accessibility_action("Preview", "Load");
}
