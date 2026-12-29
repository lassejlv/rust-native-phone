use std::{
    fs,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rust_native_phone::{
    ButtonStyle, Color, Commands, JobContext, JobError, TaskId, TextStyle, View, background_job,
    files, sleep,
};

use crate::state::Msg as AppMsg;

const STAMP: &str = "last-refresh.txt";

background_job!(refresh);

async fn refresh(job: JobContext) -> Result<(), JobError> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| JobError::Failed)?;
    fs::write(job.folder.join(STAMP), time.as_secs().to_string()).map_err(|_| JobError::Failed)
}

#[derive(Debug, Default)]
pub struct State {
    task: Option<TaskId>,
    status: String,
    job: String,
}

#[derive(Debug)]
pub enum Msg {
    Start,
    Cancel,
    Ready,
    Schedule,
    Stop,
    Check,
    Job(Result<&'static str, JobError>),
}

pub fn finished(result: Result<(), JobError>) -> AppMsg {
    AppMsg::Work(Msg::Job(result.map(|()| "Refresh finished")))
}

impl State {
    pub fn view(&self, v: &mut View<AppMsg>) {
        v.label("In this app").style(TextStyle::Headline);
        if self.task.is_some() {
            v.button("Cancel task", AppMsg::Work(Msg::Cancel))
                .style(ButtonStyle::Tonal);
        } else {
            v.button("Wait three seconds", AppMsg::Work(Msg::Start));
        }
        if !self.status.is_empty() {
            v.label(&self.status);
        }
        v.divider();
        v.label("Background refresh").style(TextStyle::Headline);
        v.label("The phone chooses when to save a timestamp, no sooner than a minute from now.")
            .color(Color::Secondary);
        v.button("Schedule refresh", AppMsg::Work(Msg::Schedule))
            .style(ButtonStyle::Tonal);
        v.button("Cancel refresh", AppMsg::Work(Msg::Stop))
            .style(ButtonStyle::Tonal);
        v.button("Check last refresh", AppMsg::Work(Msg::Check))
            .style(ButtonStyle::Tonal);
        if !self.job.is_empty() {
            v.label(&self.job);
        }
    }

    pub fn cancel(&mut self, commands: &mut Commands<AppMsg>) {
        if let Some(id) = self.task.take() {
            commands.cancel_task(id);
            self.status = "Task cancelled".into();
        }
    }

    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        match msg {
            Msg::Start => {
                self.cancel(commands);
                self.status = "Waiting…".into();
                self.task = Some(commands.spawn(async {
                    sleep(Duration::from_secs(3)).await;
                    AppMsg::Work(Msg::Ready)
                }));
            }
            Msg::Cancel => self.cancel(commands),
            Msg::Ready => {
                self.task = None;
                self.status = "Three seconds passed".into();
            }
            Msg::Schedule => commands.schedule_job(Duration::from_secs(60), |r| {
                AppMsg::Work(Msg::Job(r.map(|()| "Refresh scheduled")))
            }),
            Msg::Stop => {
                commands.cancel_job(|r| AppMsg::Work(Msg::Job(r.map(|()| "No refresh scheduled"))))
            }
            Msg::Check => {
                self.job = fs::read_to_string(files::folder().join(STAMP))
                    .ok()
                    .and_then(|stamp| stamp.parse::<u64>().ok())
                    .and_then(|seconds| UNIX_EPOCH.checked_add(Duration::from_secs(seconds)))
                    .and_then(|time| time.elapsed().ok())
                    .map_or_else(
                        || "No refresh saved yet".into(),
                        |age| format!("Last saved {} min ago", age.as_secs() / 60),
                    );
            }
            Msg::Job(result) => self.job = result.map_or_else(|e| e.to_string(), str::to_owned),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{App, EffectKind, Reply, Tester};

    #[test]
    fn cancelling_a_future_does_not_cancel_an_os_job() {
        let mut app = Tester::new(
            App::new(State::default(), State::view, |state, msg, commands| {
                if let AppMsg::Work(msg) = msg {
                    state.update(msg, commands);
                }
            })
            .on_background_job(finished),
        );
        app.tap("Wait three seconds");
        app.tap("Schedule refresh");
        app.reply(Reply::Job(Err(JobError::Denied)));
        assert!(app.shows("Background refresh is disabled"));
        app.tap("Schedule refresh");
        app.reply(Reply::Job(Ok(())));
        app.tap("Cancel task");
        assert!(app.shows("Task cancelled"));
        assert!(app.shows("Refresh scheduled"));
        app.background_job(Err(JobError::Expired));
        assert!(app.shows("Background time ran out"));
        app.tap("Cancel refresh");
        assert_eq!(app.take_effects(), [EffectKind::CancelJob]);
    }
}
