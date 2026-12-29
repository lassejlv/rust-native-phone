use std::{
    cell::{OnceCell, RefCell},
    ptr::NonNull,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_background_tasks::{
    BGAppRefreshTaskRequest, BGTask, BGTaskScheduler, BGTaskSchedulerErrorCode,
};
use objc2_foundation::{NSBundle, NSDate, NSString, ns_string};
use objc2_ui_kit::{UIApplication, UIBackgroundRefreshStatus};
use rust_native_phone_core::{
    Event, JobError,
    background::{JobRun, worker},
};

use crate::{application::send_when_ready, effects::folder};

struct Active {
    generation: u64,
    task: Retained<BGTask>,
    run: JobRun,
}

thread_local! {
    static IDENTIFIER: OnceCell<Retained<NSString>> = const { OnceCell::new() };
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

pub(crate) fn register() {
    let Some(id) = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("RNPBackgroundJobIdentifier"))
        .and_then(|id| id.downcast::<NSString>().ok())
    else {
        return;
    };
    let launch = RcBlock::new(|task: NonNull<BGTask>| {
        // SAFETY: The scheduler passes a live task on the requested main queue.
        launch(unsafe { Retained::retain(task.as_ptr()).expect("the task is non-null") });
    });
    // SAFETY: The app delegate registers this identifier once before launch finishes.
    let accepted = unsafe {
        BGTaskScheduler::sharedScheduler().registerForTaskWithIdentifier_usingQueue_launchHandler(
            &id,
            Some(DispatchQueue::main()),
            &launch,
        )
    };
    if accepted {
        IDENTIFIER.with(|slot| _ = slot.set(id));
    }
}

fn identifier() -> Result<Retained<NSString>, JobError> {
    IDENTIFIER
        .with(|slot| slot.get().cloned())
        .ok_or(JobError::Unavailable)
}

pub(crate) fn schedule(delay: Duration, mtm: MainThreadMarker) -> Result<(), JobError> {
    let id = identifier()?;
    worker().ok_or(JobError::Unavailable)?;
    if UIApplication::sharedApplication(mtm).backgroundRefreshStatus()
        != UIBackgroundRefreshStatus::Available
    {
        return Err(JobError::Denied);
    }
    let earliest = NSDate::dateWithTimeIntervalSinceNow(delay.as_secs_f64());
    // SAFETY: The request uses the exact identifier registered at launch and a valid date.
    unsafe {
        let request =
            BGAppRefreshTaskRequest::initWithIdentifier(BGAppRefreshTaskRequest::alloc(), &id);
        request.setEarliestBeginDate(Some(&earliest));
        BGTaskScheduler::sharedScheduler().submitTaskRequest_error(&request)
    }
    .map_err(|error| match BGTaskSchedulerErrorCode(error.code()) {
        BGTaskSchedulerErrorCode::Unavailable => JobError::Unavailable,
        BGTaskSchedulerErrorCode::NotPermitted => JobError::Denied,
        _ => JobError::Rejected,
    })
}

pub(crate) fn cancel() -> Result<(), JobError> {
    let id = identifier()?;
    // SAFETY: Only the framework's registered request is addressed.
    unsafe { BGTaskScheduler::sharedScheduler().cancelTaskRequestWithIdentifier(&id) };
    if let Some(active) = ACTIVE.take() {
        complete(active, Err(JobError::Cancelled));
    }
    Ok(())
}

fn launch(task: Retained<BGTask>) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let Some(worker) = worker().filter(|_| ACTIVE.with_borrow(Option::is_none)) else {
        // SAFETY: This invocation will never start, so nobody else can complete it.
        unsafe { task.setTaskCompletedWithSuccess(false) };
        send_when_ready(Event::BackgroundJob(Err(JobError::Unavailable)));
        return;
    };
    let generation = NEXT.fetch_add(1, Ordering::Relaxed);
    let expired = RcBlock::new(move || {
        if MainThreadMarker::new().is_some() {
            finish(generation, Err(JobError::Expired));
        } else {
            DispatchQueue::main().exec_async(move || finish(generation, Err(JobError::Expired)));
        }
    });
    // SAFETY: The copied block captures only a generation, never the task itself.
    unsafe { task.setExpirationHandler(Some(&expired)) };
    let run = worker.start(folder(), move |result| {
        DispatchQueue::main().exec_async(move || finish(generation, result));
    });
    ACTIVE.replace(Some(Active {
        generation,
        task,
        run,
    }));
}

fn finish(generation: u64, result: Result<(), JobError>) {
    if let Some(active) =
        ACTIVE.with_borrow_mut(|slot| slot.take_if(|job| job.generation == generation))
    {
        complete(active, result);
    }
}

fn complete(active: Active, result: Result<(), JobError>) {
    drop(active.run);
    // SAFETY: Removal on the main queue gives this call sole ownership of completion.
    unsafe {
        active.task.setExpirationHandler(None);
        active.task.setTaskCompletedWithSuccess(result.is_ok());
    }
    send_when_ready(Event::BackgroundJob(result));
}
