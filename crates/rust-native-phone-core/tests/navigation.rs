//! Per-screen bars and their native controls.

use rust_native_phone_core::{App, Icon, Tester, View};

enum Msg {
    Toggle,
    Search(String),
    Clear,
}

fn view((hidden, query): &(bool, String), v: &mut View<Msg>) {
    v.navigation(Msg::Clear, |nav| {
        nav.screen("Catalog", |v| {
            v.button("Toggle bar", Msg::Toggle);
        })
        .key("catalog")
        .action("Clear", Msg::Clear)
        .navigation_bar_hidden(*hidden)
        .search("Find", query, Msg::Search);
    });
}

#[test]
fn hiding_a_bar_suppresses_its_controls_until_it_returns() {
    let mut app = Tester::new(App::new(
        (false, String::new()),
        view,
        |(hidden, query), msg, _| match msg {
            Msg::Toggle => *hidden = !*hidden,
            Msg::Search(text) => *query = text,
            Msg::Clear => query.clear(),
        },
    ));
    app.type_text("Find", "Ink");
    app.tap("Toggle bar");
    assert_eq!(app.navigation_bar_hidden("catalog"), Some(true));
    for text in ["Catalog", "Find", "Clear", "Ink"] {
        assert!(!app.shows(text), "{text} belongs to the hidden bar");
    }
    app.tap("Toggle bar");
    assert_eq!(app.navigation_bar_hidden("Catalog"), Some(false));
    assert!(app.shows("Ink"));
    app.tap("Clear");
    assert!(!app.shows("Ink"));
}

#[test]
fn back_targets_the_selected_tab_even_when_its_top_bar_is_hidden() {
    let mut app = Tester::new(App::new(
        [true, true],
        |open, v| {
            v.tabs(
                0,
                |index| index,
                |tabs| {
                    for (index, title) in ["Prints", "Books"].into_iter().enumerate() {
                        tabs.tab(title, Icon::Folder, |v| {
                            v.navigation(index, |nav| {
                                nav.screen(title, |_| {});
                                if open[index] {
                                    nav.screen(format!("{title} detail"), |_| {})
                                        .navigation_bar_hidden(index == 0);
                                }
                            });
                        });
                    }
                },
            );
        },
        |open, index, _| open[index] = false,
    ));
    assert_eq!(app.navigation_bar_hidden("Prints detail"), Some(true));
    app.go_back();
    assert_eq!(*app.state(), [false, true]);
    assert_eq!(app.navigation_bar_hidden("Prints detail"), None);
    assert_eq!(app.navigation_bar_hidden("Prints"), Some(false));
}
