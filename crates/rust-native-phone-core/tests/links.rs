//! Website matching and delivery through the same callback as custom links.

use rust_native_phone_core::{App, HttpsLink, Tester};

#[test]
fn only_matching_web_links_reach_the_app_after_startup() {
    let links = [
        HttpsLink::parse("https://notes.example.org/tasks/*").unwrap(),
        HttpsLink::parse("https://help.example.org/about").unwrap(),
    ];
    let mut app = Tester::new(
        App::new(
            Vec::<String>::new(),
            |_, _| {},
            |received, message, _| received.push(message),
        )
        .on_start("started".into())
        .on_link(|link| link),
    );
    let first = "https://notes.example.org/tasks/5?from=mail#top";
    assert!(app.open_https_link(first, &links));
    assert!(!app.open_https_link(first, &[]));
    assert!(!app.open_https_link("https://help.example.org/tasks/5", &links));
    assert!(!app.open_https_link("https://notes.example.org/about", &links));
    let second = "https://help.example.org/about";
    assert!(app.open_https_link(second, &links));
    app.open_link("notes://tasks/6");
    app.open_link("/tasks/7");
    assert_eq!(
        app.state().as_slice(),
        ["started", first, second, "notes://tasks/6", "/tasks/7"]
    );
}

#[test]
fn exact_paths_and_subtrees_do_not_claim_lookalikes() {
    let exact = HttpsLink::parse("https://links.example.org/tasks").unwrap();
    let subtree = HttpsLink::parse("https://links.example.org/tasks/*").unwrap();
    assert!(exact.matches("https://links.example.org/tasks?q=5"));
    assert!(!exact.matches("https://links.example.org/tasks/"));
    assert!(!subtree.matches("https://links.example.org/tasks"));
    assert!(subtree.matches("https://LINKS.example.org/tasks/%C3%A6%20b#details"));
    for link in [
        "http://links.example.org/tasks/5",
        "notes://links.example.org/tasks/5",
        "//links.example.org/tasks/5",
        "https://links.example.org.evil.example/tasks/5",
        "https://sub.links.example.org/tasks/5",
        "https://links.example.org:8443/tasks/5",
        "https://links.example.org@other.example/tasks/5",
        "https://other.example@links.example.org/tasks/5",
        "https://links.example.org/tasks-new/5",
        "https://links.example.org/Tasks/5",
        "https://links.example.org/?path=/tasks/5",
        "https://links.example.org/tasks/../private",
        "https://links.example.org/tasks/%2e%2E/private",
        "https://links.example.org/tasks/a%2Fb",
        "https://links.example.org/tasks/a\\b",
        "https://links.example.org/tasks/%00",
        "https://links.example.org/tasks/%zz",
    ] {
        assert!(!subtree.matches(link), "unexpected match: {link}");
    }
}
