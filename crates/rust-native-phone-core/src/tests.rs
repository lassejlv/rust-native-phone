use crate::{Action, App, Commands, Confirm, EffectKind, Reply, Role, Tester, View};

#[derive(Default)]
struct State {
    tasks: Vec<(u32, String)>,
    draft: String,
    adding: bool,
    open: Option<u32>,
    loud: bool,
}

enum Msg {
    Add,
    Draft(String),
    Save,
    Close,
    Open(u32),
    Back,
    AskRemove(u32),
    Remove(u32),
    Loud(bool),
    Loaded(String),
}

fn view(s: &State, v: &mut View<Msg>) {
    v.navigation(Msg::Back, |nav| {
        nav.screen("Tasks", |v| {
            v.toggle("Loud", s.loud, Msg::Loud);
            v.list(|list| {
                list.section("Open", |rows| {
                    for (id, title) in &s.tasks {
                        rows.row(id, |v| {
                            v.label(title);
                        })
                        .on_tap(Msg::Open(*id))
                        .on_long_press(Msg::AskRemove(*id))
                        .swipe(
                            "Remove",
                            Role::Destructive,
                            Msg::AskRemove(*id),
                        );
                    }
                });
            });
        })
        .action("Add", Msg::Add);
        if let Some(id) = s.open {
            nav.screen(format!("Task {id}"), |_| {});
        }
    });
    if s.adding {
        v.sheet(Msg::Close, |v| {
            v.text_field(&s.draft, Msg::Draft)
                .placeholder("Title")
                .key("title")
                .on_submit(Msg::Save);
            v.button("Save", Msg::Save).enabled(!s.draft.is_empty());
        });
    }
}

fn update(s: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Add => {
            s.adding = true;
            commands.focus("title");
        }
        Msg::Draft(text) if text.len() > 10 => {}
        Msg::Draft(text) => s.draft = text,
        Msg::Save => {
            let id = u32::try_from(s.tasks.len()).unwrap_or(u32::MAX);
            s.tasks.push((id, std::mem::take(&mut s.draft)));
            s.adding = false;
        }
        Msg::Close => s.adding = false,
        Msg::Open(id) => s.open = Some(id),
        Msg::Back => s.open = None,
        Msg::AskRemove(id) => commands.confirm(Confirm::new("Remove it?").choice(
            "Remove",
            Role::Destructive,
            Msg::Remove(id),
        )),
        Msg::Remove(id) => s.tasks.retain(|task| task.0 != id),
        Msg::Loud(on) => s.loud = on,
        Msg::Loaded(title) => s.tasks.push((99, title)),
    }
}

fn app() -> Tester<State, Msg> {
    Tester::new(App::new(State::default(), view, update))
}

#[test]
fn adds_a_task_through_a_sheet() {
    let mut app = app();
    app.tap("Add");
    assert_eq!(app.focused().as_deref(), Some("title"));
    app.type_text("Title", "Buy milk");
    app.submit("Title");
    assert!(app.shows("Buy milk"));
    assert!(!app.shows("Save"), "the sheet closed");
}

#[test]
fn finds_fields_by_key_and_lets_update_refuse_an_edit() {
    let mut app = app();
    app.tap("Add");
    app.type_text("title", "short");
    app.type_text("title", "far too long to keep");
    assert_eq!(app.state().draft, "short");
}

#[test]
#[should_panic(expected = "nothing called \"Save\" accepts Press")]
fn a_disabled_button_cannot_be_pressed() {
    let mut app = app();
    app.tap("Add");
    app.tap("Save");
}

#[test]
fn opens_a_row_and_goes_back() {
    let mut app = app();
    app.tap("Add");
    app.type_text("Title", "Read");
    app.tap("Save");
    app.tap("Read");
    assert!(app.shows("Task 0"));
    app.go_back();
    assert!(!app.shows("Task 0"));
}

#[test]
fn a_dialog_reply_becomes_a_message() {
    let mut app = app();
    app.tap("Add");
    app.type_text("Title", "Read");
    app.tap("Save");
    app.swipe("Read", 0);
    app.reply(Reply::Cancelled);
    assert!(app.shows("Read"));
    app.swipe("Read", 0);
    app.reply(Reply::Index(0));
    assert!(!app.shows("Read"));
}

#[test]
fn holding_a_row_down_is_not_a_tap() {
    let mut app = app();
    app.tap("Add");
    app.type_text("Title", "Read");
    app.tap("Save");
    app.long_press("Read");
    assert!(!app.shows("Task 0"), "the row didn't open");
    app.reply(Reply::Index(0));
    assert!(!app.shows("Read"));
}

#[test]
fn work_on_another_thread_reports_back() {
    let start = |commands: &mut Commands<Msg>| commands.run(|| Msg::Loaded("From a thread".into()));
    let mut app = Tester::new(App::new(State::default(), view, update).on_start(start));
    for _ in 0..200 {
        app.receive();
        if app.shows("From a thread") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the message never arrived");
}

#[test]
fn disabled_bar_actions_and_effects_are_visible_to_tests() {
    let mut app = Tester::new(App::new(
        false,
        |saved: &bool, v: &mut View<()>| {
            v.navigation((), |nav| {
                nav.screen("Edit", |_| {})
                    .action(Action::new("Save").enabled(!saved), ());
            });
        },
        |saved: &mut bool, (), commands| {
            *saved = true;
            commands.copy("saved");
        },
    ));
    app.tap("Save");
    assert_eq!(app.take_effects(), [EffectKind::Copy("saved".into())]);
    assert!(*app.state());
}
