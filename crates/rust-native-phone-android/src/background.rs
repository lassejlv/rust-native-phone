use std::{cell::RefCell, time::Duration};

use jni::{
    Env, EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    jni_sig, jni_str,
    objects::{JClass, JObject, JString, JValue},
    sys::jboolean,
};
use rust_native_phone_core::{
    Event, JobError,
    background::{JobRun, worker},
};

use crate::exports::send;

thread_local! {
    static ACTIVE: RefCell<Option<JobRun>> = const { RefCell::new(None) };
}

type Outcome = std::result::Result<(), JobError>;

pub(crate) fn request(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    delay: Option<Duration>,
) -> Result<Outcome> {
    if delay.is_some() && worker().is_none() {
        return Ok(Err(JobError::Unavailable));
    }
    let millis = delay.map_or(-1, |delay| {
        i64::try_from(delay.as_millis()).unwrap_or(i64::MAX)
    });
    let status = env
        .call_method(
            host,
            jni_str!("refreshJob"),
            jni_sig!("(J)I"),
            &[JValue::Long(millis)],
        )?
        .i()?;
    Ok(outcome(status))
}

fn outcome(code: i32) -> Outcome {
    match code {
        0 => Ok(()),
        1 => Err(JobError::Unavailable),
        2 => Err(JobError::Denied),
        3 => Err(JobError::Rejected),
        4 => Err(JobError::Expired),
        5 => Err(JobError::Cancelled),
        _ => Err(JobError::Failed),
    }
}

fn status(result: Outcome) -> i32 {
    match result {
        Ok(()) => 0,
        Err(JobError::Unavailable) => 1,
        Err(JobError::Denied) => 2,
        Err(JobError::Rejected) => 3,
        Err(JobError::Expired) => 4,
        Err(JobError::Cancelled) => 5,
        Err(JobError::Failed) => 6,
    }
}

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_startJob<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    folder: JString<'local>,
    done: JObject<'local>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean> {
        let Some(worker) = worker().filter(|_| ACTIVE.with_borrow(Option::is_none)) else {
            return Ok(false);
        };
        let vm = env.get_java_vm()?;
        let done = env.new_global_ref(&done)?;
        let run = worker.start(folder.try_to_string(env)?.into(), move |result| {
            let posted = vm.attach_current_thread(|env| -> Result<()> {
                env.call_method(
                    &done,
                    jni_str!("accept"),
                    jni_sig!("(I)V"),
                    &[JValue::Int(status(result))],
                )?;
                Ok(())
            });
            if posted.is_err() {
                eprintln!("could not notify JobService of completion");
            }
        });
        ACTIVE.replace(Some(run));
        Ok(true)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_stopJob(
    _: EnvUnowned<'_>,
    _: JClass<'_>,
) {
    ACTIVE.take();
}

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_jobResult(
    _: EnvUnowned<'_>,
    _: JClass<'_>,
    result: i32,
) {
    send(Event::BackgroundJob(outcome(result)));
}
