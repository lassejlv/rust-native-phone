//! Preview, inspection and state transfer through the public debug API.
#![cfg(debug_assertions)]

use rust_native_phone_core::{App, Tester};

#[test]
fn phone_cache_requires_both_opt_ins_and_expires_between_watch_sessions() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let launch = |app: App<u8, Msg>, session| {
        Tester::new(app.development_launch(None, false, session, || Some(dir.path().to_owned())))
    };
    let mut first = launch(counter(4), Some(123));
    first.tap("Add");
    drop(first);
    assert!(launch(counter(0), None).shows("Count 0"));
    assert!(launch(counter(0), Some(123)).shows("Count 5"));
    assert!(launch(counter(0), Some(456)).shows("Count 0"));

    let oversized = counter(1).on_reload(|_| Some(vec![0; 4097]), |_| None);
    drop(launch(oversized, Some(456)));
    assert_eq!(std::fs::read_dir(dir.path())?.count(), 0);
    let app = App::new(
        (),
        |_, v| {
            v.label("plain");
        },
        |_, _: (), _| {},
    );
    let plain = app.development_launch(None, false, Some(123), || panic!("no opt-in"));
    assert!(Tester::new(plain).shows("plain"));
    Ok(())
}

#[test]
fn unknown_preview_does_not_fall_back_to_the_real_app() {
    let app = counter(0)
        .on_start(Msg::Start)
        .preview("three", || counter(3))
        .development_launch(Some("missing"), false, None, || None);
    let launched = Tester::new(app);
    assert!(launched.shows("Unknown preview: missing. Available: three"));
    assert_eq!(*launched.state(), 0);
}

enum Msg {
    Start,
    Tap,
    Restore(u8),
}

fn counter(count: u8) -> App<u8, Msg> {
    App::new(
        count,
        |n, v| {
            v.column(|v| {
                v.label(format!("Count {n}"));
                v.button("Add", Msg::Tap).width(80.0);
            });
        },
        |n, message, _| match message {
            Msg::Start => *n = 10,
            Msg::Tap => *n += 1,
            Msg::Restore(value) => *n = value,
        },
    )
    .on_reload(
        |n| Some(vec![1, *n]),
        |bytes| match bytes {
            [1, n] => Some(Msg::Restore(*n)),
            _ => None,
        },
    )
}

#[test]
fn previews_have_their_own_startup_and_updates() {
    let app = counter(0)
        .on_start(Msg::Start)
        .preview("three", || counter(3))
        .preview("four", || counter(4));
    let mut preview = Tester::preview(app, "three").unwrap();
    preview.tap("Add");
    assert!(preview.shows("Count 4"));
    assert!(Tester::preview(counter(0), "absent").is_none());
}

#[test]
fn reload_delivers_the_explicit_snapshot_after_start() {
    let mut before = Tester::new(counter(2));
    before.tap("Add");
    let after = before.reload(counter(0).on_start(Msg::Start));
    assert!(after.shows("Count 3"));
    let incompatible = counter(1).on_reload(|_| None, |_| None);
    let after = after.reload(incompatible);
    assert!(after.shows("Count 1"));
    assert!(after.reload(counter(7)).shows("Count 7"));
}

#[test]
fn inspector_shows_structure_not_values_or_keys() {
    let app = Tester::new(App::new(
        (),
        |_, v| {
            v.row(|v| {
                v.text_field("private value", |_| ())
                    .secure()
                    .placeholder("private hint")
                    .accessibility("private title")
                    .key("private key");
                v.button("private label", ()).width(80.0).enabled(false);
            });
        },
        |_, _, _| {},
    ));
    let tree = app.inspect();
    assert!(tree.contains("#1 Root children=1\n  #2 Row"));
    assert!(tree.contains("    #3 TextField keyed secure"));
    assert!(tree.contains("    #4 Button disabled width=80"));
    assert!(!tree.contains("private"));
}

#[test]
fn large_trees_are_bounded() {
    let app = Tester::new(App::new(
        (),
        |_, v| {
            for n in 0..5000 {
                v.label(n.to_string());
            }
        },
        |_, _: (), _| {},
    ));
    let tree = app.inspect();
    assert_eq!(tree.lines().count(), 201);
    assert!(tree.ends_with("remaining views omitted\n"));
}
