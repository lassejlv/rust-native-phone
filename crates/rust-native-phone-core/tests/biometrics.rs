//! Local authentication through the public command and reply interface.

use rust_native_phone_core::{
    App, AuthenticationError, AuthenticationId, AuthenticationPolicy, Commands, EffectKind, Reply,
    Tester, View,
};

#[derive(Default)]
struct State {
    prompt: Option<AuthenticationId>,
    replies: Vec<Result<(), AuthenticationError>>,
}

enum Msg {
    Start,
    Cancel,
    StartAndCancel,
    Finished(Result<(), AuthenticationError>),
}

fn app() -> Tester<State, Msg> {
    let view = |_: &State, v: &mut View<Msg>| {
        v.button("Start", Msg::Start);
        v.button("Cancel", Msg::Cancel);
        v.button("Start and cancel", Msg::StartAndCancel);
    };
    let update = |s: &mut State, msg: Msg, commands: &mut Commands<Msg>| match msg {
        Msg::Start | Msg::StartAndCancel => {
            let id = commands.authenticate(
                AuthenticationPolicy::BiometricsOnly,
                "View the sample",
                Msg::Finished,
            );
            if matches!(msg, Msg::StartAndCancel) {
                commands.cancel_authentication(id);
            } else {
                s.prompt = Some(id);
            }
        }
        Msg::Cancel => commands.cancel_authentication(s.prompt.unwrap()),
        Msg::Finished(result) => s.replies.push(result),
    };
    Tester::new(App::new(State::default(), view, update))
}

#[test]
fn cancellation_suppresses_late_success_and_leaves_a_new_prompt_alone() {
    let mut app = app();
    app.tap("Start and cancel");
    assert!(app.take_effects().is_empty());
    app.tap("Start");
    let first = app.take_authentications().remove(0);
    app.tap("Cancel");
    app.tap("Cancel");
    assert_eq!(
        app.take_effects(),
        [EffectKind::CancelAuthentication(first.token)]
    );
    app.tap("Start");
    app.answer(&first, Reply::Authentication(Ok(())));
    app.reply(Reply::Authentication(Err(AuthenticationError::Cancelled)));
    assert_eq!(app.state().replies, [Err(AuthenticationError::Cancelled)]);
    app.tap("Cancel");
    assert!(app.take_effects().is_empty());
}

#[test]
fn a_busy_second_prompt_does_not_steal_the_first_result() {
    let mut app = app();
    app.tap("Start");
    app.tap("Start");
    let requests = app.take_authentications();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[0].kind,
        EffectKind::Authenticate {
            policy: AuthenticationPolicy::BiometricsOnly,
            reason: "View the sample".into(),
        }
    );
    app.answer(
        &requests[1],
        Reply::Authentication(Err(AuthenticationError::Busy)),
    );
    app.answer(&requests[0], Reply::Authentication(Ok(())));
    app.answer(
        &requests[0],
        Reply::Authentication(Err(AuthenticationError::Denied)),
    );
    assert_eq!(
        app.state().replies,
        [Err(AuthenticationError::Busy), Ok(())]
    );
}
