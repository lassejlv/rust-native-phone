use rust_native_phone::{
    Action, ButtonStyle, Color, Detent, Icon, Insets, Role, Rows, TextAlign, TextStyle, View,
    device, platform,
};

use crate::state::{Draft, Msg, Priority, Route, State, Task};

/// Makes the circle easier to hit without moving it.
const TOUCH_TARGET: Insets = Insets {
    top: 10.0,
    start: 0.0,
    bottom: 10.0,
    end: 4.0,
};

pub fn app(s: &State, v: &mut View<Msg>) {
    v.tabs(s.tab, Msg::Tab, |tabs| {
        tabs.tab("Tasks", Icon::Checklist, |v| tasks(s, v));
        tabs.tab("Settings", Icon::Sliders, |v| settings(s, v));
    });
    if let Some(draft) = &s.draft {
        v.sheet(Msg::CancelDraft, |v| new_task(draft, v))
            .detent(Detent::Medium);
    }
}

fn tasks(s: &State, v: &mut View<Msg>) {
    v.router(&s.router, Msg::Back, |route, nav| match route {
        Route::Tasks => {
            nav.screen("Today", |v| task_list(s, v))
                .large_title()
                .action(Action::new("New task").icon(Icon::Add), Msg::StartDraft);
        }
        Route::Task { id } => {
            nav.screen("Task", |v| {
                if let Some(task) = s.find(*id) {
                    details(task, v);
                }
            })
            .action(Action::new("Share").icon(Icon::Share), Msg::Share(*id));
        }
    });
}

fn task_list(s: &State, v: &mut View<Msg>) {
    if s.tasks.is_empty() {
        nothing_to_do(v);
        return;
    }
    v.list(|list| {
        list.section("To do", |rows| {
            for task in s.with_status(false) {
                row(task, rows);
            }
        });
        if s.show_done && s.with_status(true).next().is_some() {
            list.section("Done", |rows| {
                for task in s.with_status(true) {
                    row(task, rows);
                }
            });
        }
    });
}

fn nothing_to_do(v: &mut View<Msg>) {
    v.spacer();
    v.label("Nothing left to do")
        .align(TextAlign::Center)
        .color(Color::Secondary);
    v.spacer();
}

fn row(task: &Task, rows: &mut Rows<'_, Msg>) {
    rows.row(task.id, |v| {
        let (icon, action, color) = if task.done {
            (Icon::CircleCheck, "Mark as not done", Color::Secondary)
        } else {
            (Icon::Circle, "Mark as done", Color::Tertiary)
        };
        v.row(|v| {
            v.icon(icon).color(color);
        })
        .insets(TOUCH_TARGET)
        .on_tap(Msg::SetDone(task.id, !task.done))
        .accessibility(action);
        v.label(&task.title)
            .strikethrough(task.done)
            .color(if task.done {
                Color::Secondary
            } else {
                Color::Primary
            });
        if task.priority == Priority::High && !task.done {
            v.label("High")
                .style(TextStyle::Callout)
                .color(Color::Secondary);
        }
    })
    .chevron()
    .on_tap(Msg::Open(task.id))
    .on_long_press(Msg::Copy(task.id))
    .swipe("Delete", Role::Destructive, Msg::AskRemove(task.id));
}

fn details(task: &Task, v: &mut View<Msg>) {
    let id = task.id;
    v.scroll(|v| {
        v.text_field(&task.title, move |title| Msg::Rename(id, title))
            .placeholder("Title");
        v.text_area(&task.notes, move |notes| Msg::Notes(id, notes))
            .placeholder("Notes");
        v.picker(
            "Priority",
            Priority::ALL.map(Priority::name),
            task.priority.position(),
            move |position| Msg::SetPriority(id, position),
        )
        .segmented();
        v.toggle("Done", task.done, move |done| Msg::SetDone(id, done));
        v.button("Remind me in an hour", Msg::Remind(id))
            .icon(Icon::Bell)
            .style(ButtonStyle::Tonal)
            .enabled(!task.done);
        v.button("Delete task", Msg::AskRemove(id))
            .style(ButtonStyle::Plain)
            .destructive();
    })
    .padding(16.0)
    .spacing(16.0);
}

fn new_task(draft: &Draft, v: &mut View<Msg>) {
    v.label("New task").style(TextStyle::Title);
    v.text_field(&draft.title, Msg::DraftTitle)
        .placeholder("What needs doing?")
        .on_submit(Msg::SaveDraft)
        .key("draft");
    v.picker(
        "Priority",
        Priority::ALL.map(Priority::name),
        draft.priority.position(),
        Msg::DraftPriority,
    )
    .segmented();
    v.spacer();
    v.button("Add task", Msg::SaveDraft)
        .enabled(draft.is_ready());
}

fn settings(s: &State, v: &mut View<Msg>) {
    let phone = device();
    v.navigation(Msg::Back, |nav| {
        nav.screen("Settings", |v| {
            v.list(|list| {
                list.section("", |rows| {
                    rows.row("done", |v| {
                        v.toggle("Show completed tasks", s.show_done, Msg::ShowDone);
                    });
                    if phone.has_haptics {
                        rows.row("haptics", |v| {
                            v.toggle("Vibrate on changes", s.haptics, Msg::Haptics);
                        });
                    }
                });
                list.section("", |rows| {
                    rows.row("clear", |v| {
                        v.label("Delete completed tasks").color(Color::Destructive);
                    })
                    .on_tap(Msg::AskClearDone);
                });
                list.section("About", |rows| {
                    fact(rows, "Phone", &phone.model);
                    fact(rows, &phone.system, &phone.version);
                    fact(
                        rows,
                        "Drawn by",
                        platform! { ios => "UIKit", android => "Material views" },
                    );
                });
            });
        })
        .large_title();
    });
}

fn fact(rows: &mut Rows<'_, Msg>, name: &str, value: &str) {
    rows.row(name, |v| {
        v.label(name);
        v.spacer();
        v.label(value).color(Color::Secondary);
    });
}
