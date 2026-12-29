use std::{collections::HashMap, sync::LazyLock, time::Duration};

use tokio::{
    runtime::{Builder, Runtime},
    task::AbortHandle,
};

use crate::{Commands, Token, commands::Delivery, effect::next_token};

/// A future started with [`Commands::spawn`]. Dropping the id does not cancel it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskId(Token);

pub(crate) type Tasks = HashMap<TaskId, Task>;

#[derive(Debug)]
pub(crate) struct Task(AbortHandle);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Wait without blocking a worker thread. Call inside a spawned future or background job.
pub async fn sleep(duration: Duration) {
    tokio::time::sleep(duration).await;
}

pub(crate) fn start<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
    finished: impl FnOnce(Option<T>) + Send + 'static,
) -> Task {
    static POOL: LazyLock<Runtime> = LazyLock::new(|| {
        Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("could not start async workers")
    });
    let join = POOL.spawn(work);
    let task = Task(join.abort_handle());
    POOL.spawn(async move {
        match join.await {
            Ok(value) => finished(Some(value)),
            Err(error) if error.is_panic() => finished(None),
            Err(_) => {}
        }
    });
    task
}

impl<M: Send + 'static> Commands<M> {
    /// Run a future on the process's Tokio workers. Its output returns to `update`.
    /// The app owns the task, not the current screen. Never block a worker in `poll`.
    pub fn spawn(&mut self, work: impl Future<Output = M> + Send + 'static) -> TaskId {
        let id = TaskId(next_token());
        let sender = self.sender();
        let task = start(work, move |result| {
            sender.deliver(Delivery::Task(id, result))
        });
        self.tasks.insert(id, task);
        id
    }

    /// Suppress even a queued result and drop the future when it next yields.
    /// Has no effect on a task that has already delivered its message.
    pub fn cancel_task(&mut self, id: TaskId) {
        self.tasks.remove(&id);
    }
}
