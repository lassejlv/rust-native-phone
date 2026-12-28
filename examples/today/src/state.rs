use rust_native_phone::{Commands, Confirm, Haptic, Role, android, storage};
use serde::{Deserialize, Serialize};

const STORAGE_KEY: &str = "state";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    pub const ALL: [Self; 3] = [Self::Low, Self::Normal, Self::High];

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
        }
    }

    pub fn position(self) -> usize {
        self as usize
    }

    fn at(position: usize) -> Self {
        Self::ALL.get(position).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub notes: String,
    pub priority: Priority,
    pub done: bool,
}

/// A task that is being written in the sheet.
#[derive(Debug, Default)]
pub struct Draft {
    pub title: String,
    pub priority: Priority,
}

impl Draft {
    pub fn is_ready(&self) -> bool {
        !self.title.trim().is_empty()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    pub tasks: Vec<Task>,
    pub show_done: bool,
    pub haptics: bool,
    next_id: u64,
    #[serde(skip)]
    pub tab: usize,
    #[serde(skip)]
    pub open: Option<u64>,
    #[serde(skip)]
    pub draft: Option<Draft>,
}

impl Default for State {
    fn default() -> Self {
        let task = |id, title: &str, priority, done| Task {
            id,
            title: title.to_owned(),
            notes: String::new(),
            priority,
            done,
        };
        Self {
            tasks: vec![
                task(1, "Water the plants", Priority::Normal, false),
                task(2, "Book train tickets to Aarhus", Priority::High, false),
                task(3, "Reply to Freja", Priority::Normal, true),
            ],
            show_done: true,
            haptics: true,
            next_id: 4,
            tab: 0,
            open: None,
            draft: None,
        }
    }
}

impl State {
    pub fn load() -> Self {
        storage::get(STORAGE_KEY)
            .and_then(|saved| serde_json::from_str(&saved).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            storage::set(STORAGE_KEY, &json);
        }
    }

    pub fn opened(&self) -> Option<&Task> {
        self.tasks.iter().find(|task| Some(task.id) == self.open)
    }

    pub fn with_status(&self, done: bool) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(move |task| task.done == done)
    }

    fn task(&mut self, id: u64) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|task| task.id == id)
    }

    fn opened_mut(&mut self) -> Option<&mut Task> {
        self.open.and_then(|id| self.task(id))
    }
}

#[derive(Debug)]
pub enum Msg {
    Tab(usize),
    StartDraft,
    DraftTitle(String),
    DraftPriority(usize),
    CancelDraft,
    SaveDraft,
    Open(u64),
    Close,
    SetDone(u64, bool),
    Rename(String),
    Notes(String),
    SetPriority(usize),
    Share,
    Copy(u64),
    AskRemove(u64),
    Remove(u64),
    ShowDone(bool),
    Haptics(bool),
    AskClearDone,
    ClearDone,
}

pub fn update(s: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Tab(tab) => s.tab = tab,
        Msg::StartDraft => {
            s.draft = Some(Draft::default());
            commands.focus("draft");
        }
        Msg::DraftTitle(title) => {
            if let Some(draft) = &mut s.draft {
                draft.title = title;
            }
        }
        Msg::DraftPriority(position) => {
            if let Some(draft) = &mut s.draft {
                draft.priority = Priority::at(position);
            }
        }
        Msg::CancelDraft => s.draft = None,
        Msg::SaveDraft => {
            let Some(draft) = s.draft.take_if(|draft| draft.is_ready()) else {
                return;
            };
            s.tasks.push(Task {
                id: s.next_id,
                title: draft.title.trim().to_owned(),
                notes: String::new(),
                priority: draft.priority,
                done: false,
            });
            s.next_id += 1;
            if s.haptics {
                commands.haptic(Haptic::Success);
            }
        }
        Msg::Open(id) => s.open = Some(id),
        Msg::Close => s.open = None,
        Msg::SetDone(id, done) => {
            if let Some(task) = s.task(id) {
                task.done = done;
            }
            if s.haptics {
                commands.haptic(Haptic::Light);
            }
        }
        Msg::Rename(title) => {
            if let Some(task) = s.opened_mut() {
                task.title = title;
            }
        }
        Msg::Notes(notes) => {
            if let Some(task) = s.opened_mut() {
                task.notes = notes;
            }
        }
        Msg::SetPriority(position) => {
            if let Some(task) = s.opened_mut() {
                task.priority = Priority::at(position);
            }
        }
        Msg::Share => {
            if let Some(task) = s.opened() {
                commands.share(format!("{}\n{}", task.title, task.notes));
            }
        }
        Msg::Copy(id) => {
            if let Some(task) = s.task(id) {
                commands.copy(&task.title);
            }
            if s.haptics {
                commands.haptic(Haptic::Success);
            }
        }
        Msg::AskRemove(id) => commands.confirm(
            Confirm::new("Delete this task?")
                .message("You can't undo this.")
                .choice("Delete", Role::Destructive, Msg::Remove(id)),
        ),
        Msg::Remove(id) => {
            s.tasks.retain(|task| task.id != id);
            s.open = s.open.filter(|open| *open != id);
            android! {
                commands.toast("Task deleted");
            }
        }
        Msg::ShowDone(on) => s.show_done = on,
        Msg::Haptics(on) => s.haptics = on,
        Msg::AskClearDone => commands.confirm(
            Confirm::new("Delete all completed tasks?")
                .message("You can't undo this.")
                .choice("Delete", Role::Destructive, Msg::ClearDone),
        ),
        Msg::ClearDone => s.tasks.retain(|task| !task.done),
    }
    s.save();
}
