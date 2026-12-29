//! Worker lifetime and UI delivery.
#![cfg(feature = "async")]

use std::{
    future::pending,
    sync::{Arc, mpsc},
    time::Duration,
};

use rust_native_phone_core::{App, Commands, Event, TaskId, Tester, sleep};

const WAIT: Duration = Duration::from_secs(3);

#[derive(Debug)]
enum Msg {
    Start,
    Stop,
    Done(Result<u32, &'static str>),
}

#[test]
fn awaits_a_timer_and_delivers_the_result_once() {
    let mut app = Tester::new(
        App::new(
            Vec::new(),
            |_, _| {},
            |answers, msg, commands| match msg {
                Msg::Start => {
                    commands.spawn(async {
                        sleep(Duration::from_millis(1)).await;
                        Msg::Done(Err("offline"))
                    });
                }
                Msg::Done(result) => answers.push(result),
                Msg::Stop => unreachable!(),
            },
        )
        .on_start(Msg::Start),
    );
    assert!(app.wait_for_wake(WAIT));
    app.receive();
    assert_eq!(&*app.state(), &[Err("offline")]);
}

#[test]
fn cancellation_beats_a_result_already_in_the_same_wake_batch() {
    let (signal, wakes) = mpsc::channel();
    let app = App::new(
        None::<TaskId>,
        |_, _| {},
        |task, msg, commands: &mut Commands<Msg>| match msg {
            Msg::Start => {
                commands.sender().send(Msg::Stop);
                *task = Some(commands.spawn(async { Msg::Done(Ok(42)) }));
            }
            Msg::Stop => commands.cancel_task(task.take().unwrap()),
            Msg::Done(_) => panic!("a cancelled result reached update"),
        },
    )
    .on_start(Msg::Start);
    let mut program = app.into_program(Arc::new(move || signal.send(()).unwrap()));
    program.start("en");
    wakes.recv_timeout(WAIT).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    assert!(program.handle(Event::Wake).is_some());
    assert!(program.handle(Event::Wake).is_none());
}

struct OnDrop(mpsc::Sender<()>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

#[test]
fn cancelling_or_dropping_the_app_releases_pending_futures() {
    for cancel in [true, false] {
        let (started, ready) = mpsc::channel();
        let (signal, dropped) = mpsc::channel();
        let mut app = Tester::new(
            App::new(
                None,
                |_, v| {
                    v.button("Stop", Msg::Stop);
                },
                move |task, msg, commands| match msg {
                    Msg::Start => {
                        let guard = OnDrop(signal.clone());
                        let started = started.clone();
                        *task = Some(commands.spawn(async move {
                            let _guard = guard;
                            started.send(()).unwrap();
                            pending::<Msg>().await
                        }));
                    }
                    Msg::Stop => commands.cancel_task(task.take().unwrap()),
                    Msg::Done(_) => unreachable!(),
                },
            )
            .on_start(Msg::Start),
        );
        ready.recv_timeout(WAIT).unwrap();
        if cancel {
            app.tap("Stop");
        } else {
            drop(app);
        }
        dropped.recv_timeout(WAIT).unwrap();
    }
}
