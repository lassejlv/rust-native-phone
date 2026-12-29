use rust_native_phone::{App, EffectKind, Haptic, Reply, Tester};

use crate::{
    state::{Msg, Route, State, update},
    view,
};

fn launch() -> Tester<State, Msg> {
    Tester::new(App::new(State::load(), view::app, update).on_link(Msg::Link))
}

#[test]
fn adds_a_task_and_keeps_it_for_the_next_launch() {
    let mut app = launch();
    app.tap("New task");
    assert_eq!(app.focused().as_deref(), Some("draft"));
    app.type_text("What needs doing?", "  Buy rye bread ");
    app.pick("Priority", 2);
    app.tap("Add task");
    assert!(app.shows("Buy rye bread"));
    assert_eq!(app.take_effects(), [EffectKind::Haptic(Haptic::Success)]);
    assert!(launch().shows("Buy rye bread"), "the task was saved");
}

#[test]
fn an_empty_draft_cannot_be_added() {
    let mut app = launch();
    let before = app.state().tasks.len();
    app.tap("New task");
    app.submit("What needs doing?");
    assert_eq!(app.state().tasks.len(), before);
    assert!(app.shows("Add task"), "the sheet stays open");
}

#[test]
fn deleting_asks_first_and_closes_the_open_task() {
    let mut app = launch();
    app.tap("Water the plants");
    app.tap("Delete task");
    app.reply(Reply::Cancelled);
    assert!(app.shows("Delete task"));
    app.tap("Delete task");
    app.reply(Reply::Index(0));
    assert!(!app.shows("Water the plants"));
    assert!(!app.shows("Delete task"));
}

#[test]
fn completed_tasks_can_be_hidden() {
    let mut app = launch();
    assert!(app.shows("Reply to Freja"));
    app.select_tab(1);
    app.set_toggle("Show completed tasks", false);
    assert!(!app.shows("Reply to Freja"));
}

#[test]
fn holding_a_task_copies_its_title() {
    let mut app = launch();
    app.long_press("Water the plants");
    assert_eq!(
        app.take_effects(),
        [
            EffectKind::Copy("Water the plants".into()),
            EffectKind::Haptic(Haptic::Success)
        ]
    );
}

#[test]
fn a_link_opens_a_task_from_any_tab() {
    let mut app = launch();
    app.select_tab(1);
    app.tap("Water the plants");
    app.open_link("today://tasks/2");
    assert_eq!(app.state().tab, 0);
    assert_eq!(app.state().router.current(), &Route::Task { id: 2 });
    app.go_back();
    assert_eq!(app.state().router.current(), &Route::Tasks);
}

#[test]
fn a_link_to_a_missing_task_shows_the_list() {
    let mut app = launch();
    app.open_link("today://tasks/999");
    assert_eq!(app.state().router.current(), &Route::Tasks);
    app.open_link("today://delete/everything");
    assert_eq!(app.state().tasks.len(), 3);
}

#[test]
fn a_reminder_opens_its_task_and_goes_away_when_it_is_done() {
    let mut app = launch();
    app.tap("Water the plants");
    app.tap("Remind me in an hour");
    let effects = app.take_effects();
    let [EffectKind::Notify(reminder)] = effects.as_slice() else {
        panic!("expected one notification, got {effects:?}");
    };
    assert_eq!(reminder.title, "Water the plants");
    let link = reminder.link.clone().expect("a tap opens the task");
    app.go_back();
    app.open_link(&link);
    assert!(app.shows("Delete task"));
    app.set_toggle("Done", true);
    let cancelled = EffectKind::CancelNotification(reminder.id.clone());
    assert!(app.take_effects().contains(&cancelled));
}
