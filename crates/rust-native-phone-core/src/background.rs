use std::{
    fmt,
    path::PathBuf,
    pin::Pin,
    time::{Duration, Instant},
};

use crate::{App, Commands, EffectKind, Reply, tasks};

/// The resources available even when the OS starts the job without an open window.
#[derive(Debug)]
pub struct JobContext {
    /// The same private directory returned by the app's `files::folder()`.
    pub folder: PathBuf,
    /// Finish by this instant. The OS can still stop the job earlier.
    pub deadline: Instant,
}

/// Why a background job couldn't be scheduled or finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobError {
    /// The scheduler isn't configured or the app didn't register exactly one worker.
    Unavailable,
    /// Background refresh is restricted by policy or settings.
    Denied,
    /// The scheduler refused the request.
    Rejected,
    /// The system stopped the job or its time budget ran out.
    Expired,
    /// The app cancelled a running job.
    Cancelled,
    /// The worker failed.
    Failed,
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "Background refresh is unavailable",
            Self::Denied => "Background refresh is disabled",
            Self::Rejected => "The scheduler declined the request",
            Self::Expired => "Background time ran out",
            Self::Cancelled => "Refresh cancelled",
            Self::Failed => "Refresh failed",
        })
    }
}

impl std::error::Error for JobError {}

type Result = std::result::Result<(), JobError>;
pub(crate) type JobListener<M> = Box<dyn Fn(Result) -> M>;

impl<S, M> App<S, M> {
    /// Observe work that finishes in this process. Persist important results in the job itself.
    #[must_use]
    pub fn on_background_job(mut self, message: impl Fn(Result) -> M + 'static) -> Self {
        self.job = Some(Box::new(message));
        self
    }
}

impl<M: 'static> Commands<M> {
    /// Request one OS refresh, replacing any pending request. Success means accepted, not run.
    pub fn schedule_job(&mut self, delay: Duration, message: impl FnOnce(Result) -> M + 'static) {
        self.job_request(EffectKind::ScheduleJob(delay), message);
    }

    /// Withdraw the request and stop active work. Already idle is a success.
    pub fn cancel_job(&mut self, message: impl FnOnce(Result) -> M + 'static) {
        self.job_request(EffectKind::CancelJob, message);
    }

    fn job_request(&mut self, kind: EffectKind, message: impl FnOnce(Result) -> M + 'static) {
        self.ask(kind, |reply| match reply {
            Reply::Job(result) => Some(message(result)),
            _ => None,
        });
    }
}

pub use inventory;
type Work = Pin<Box<dyn Future<Output = Result> + Send>>;
#[derive(Debug)]
pub struct Worker(pub fn(JobContext) -> Work);
inventory::collect!(Worker);

/// Register one async background refresh function at module scope, including for cold launches.
/// It takes a [`JobContext`](crate::JobContext) and returns `Result<(), JobError>`.
#[macro_export]
macro_rules! background_job {
    ($worker:path) => {
        $crate::background::inventory::submit! {
            $crate::background::Worker(|job| Box::pin($worker(job)))
        }
    };
}

pub fn worker() -> Option<&'static Worker> {
    let mut workers = inventory::iter::<Worker>.into_iter();
    let worker = workers.next()?;
    workers.next().is_none().then_some(worker)
}

#[derive(Debug)]
pub struct JobRun {
    _task: tasks::Task,
}

impl Worker {
    pub fn start(&self, folder: PathBuf, done: impl FnOnce(Result) + Send + 'static) -> JobRun {
        self.run_until(folder, Instant::now() + Duration::from_secs(20), done)
    }

    fn run_until(
        &self,
        folder: PathBuf,
        deadline: Instant,
        done: impl FnOnce(Result) + Send + 'static,
    ) -> JobRun {
        let work = self.0;
        let task = tasks::start(
            async move {
                if Instant::now() >= deadline {
                    return Err(JobError::Expired);
                }
                let result =
                    tokio::time::timeout_at(deadline.into(), work(JobContext { folder, deadline }))
                        .await
                        .unwrap_or(Err(JobError::Expired));
                if Instant::now() >= deadline {
                    Err(JobError::Expired)
                } else {
                    result
                }
            },
            |answer| done(answer.unwrap_or(Err(JobError::Failed))),
        );
        JobRun { _task: task }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    async fn refresh(job: JobContext) -> Result {
        assert_eq!(job.folder, PathBuf::from("app-data"));
        assert!(job.deadline > Instant::now());
        crate::sleep(Duration::from_millis(1)).await;
        Ok(())
    }

    crate::background_job!(refresh);

    #[test]
    fn a_registered_worker_runs_without_starting_the_ui() {
        let (tx, rx) = mpsc::channel();
        let _run = worker()
            .unwrap()
            .start("app-data".into(), move |result| tx.send(result).unwrap());
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), Ok(()));
    }

    #[test]
    fn a_headless_job_can_fail_or_expire_before_the_os_stops_it() {
        let worker = Worker(|job| {
            Box::pin(async move {
                if job.folder.ends_with("timeout") {
                    std::future::pending::<()>().await;
                }
                Err(JobError::Failed)
            })
        });
        for (folder, budget, expected) in [
            ("timeout", Duration::from_millis(20), JobError::Expired),
            ("error", Duration::from_secs(3), JobError::Failed),
        ] {
            let (tx, rx) = mpsc::channel();
            let _run = worker.run_until(folder.into(), Instant::now() + budget, move |result| {
                tx.send(result).unwrap()
            });
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(3)).unwrap(),
                Err(expected)
            );
        }
    }
}
