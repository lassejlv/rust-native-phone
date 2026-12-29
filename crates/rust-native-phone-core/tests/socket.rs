//! Secure URLs, reply routing and connection teardown.

use rust_native_phone_core::{
    App, EffectKind, Reply, SocketError, SocketEvent, SocketMessage, SocketOperation, Tester,
};

#[test]
fn rejects_insecure_or_ambiguous_urls_and_redacts_payloads() {
    for input in [
        "ws://example.org",
        "https://example.org",
        "wss://",
        "wss://u:p@example.org",
        "wss://host/#bad",
        "wss://host\\path",
        "wss://a\nb",
    ] {
        assert_eq!(
            SocketOperation::secure_url(input),
            Err(SocketError::InvalidUrl),
            "{input}"
        );
    }
    let address = "wss://example.org/data?private";
    assert_eq!(SocketOperation::secure_url(address).unwrap(), address);
    assert!(!format!("{:?}", SocketOperation::Open(address.into())).contains("private"));
    assert!(
        !format!(
            "{:?}",
            SocketEvent::Message(SocketMessage::Text("private".into()))
        )
        .contains("private")
    );
}

#[test]
fn a_live_socket_does_not_consume_unrelated_replies() {
    let mut app = Tester::new(
        App::new(
            Vec::new(),
            |_, _| {},
            |events, msg, commands| match msg {
                "start" => {
                    commands.web_socket("wss://example.org", |event| match event {
                        SocketEvent::Opened => "open",
                        SocketEvent::Failed(_) => "failed",
                        _ => unreachable!(),
                    });
                    commands.after(std::time::Duration::ZERO, "timer");
                }
                other => events.push(other),
            },
        )
        .on_start("start"),
    );
    app.reply(Reply::WebSocket(SocketEvent::Opened));
    app.reply(Reply::Done);
    app.reply(Reply::WebSocket(SocketEvent::Failed(
        SocketError::Connection,
    )));
    assert_eq!(&*app.state(), &["open", "timer", "failed"]);
}

#[test]
fn cancelling_before_dispatch_does_not_even_open_the_socket() {
    let mut app = Tester::new(
        App::new(
            (),
            |_, _| {},
            |_, (), commands| {
                let id = commands.web_socket("wss://example.org", |_| ());
                commands.send_socket(id, SocketMessage::Text("unsent".into()));
                commands.cancel_socket(id);
                commands.close_socket(id);
            },
        )
        .on_start(()),
    );
    assert!(app.take_effects().is_empty());
}

#[test]
fn cancellation_and_close_only_end_their_own_stream() {
    enum Msg {
        Start,
        Socket(u8, SocketEvent),
        Cancel,
    }
    let mut app = Tester::new(
        App::new(
            (None, Vec::new()),
            |_, v| {
                v.button("Cancel", Msg::Cancel);
            },
            |(first, events), msg, commands| match msg {
                Msg::Start => {
                    *first = Some(commands.web_socket("wss://one.example", |e| Msg::Socket(1, e)));
                    commands.web_socket("wss://two.example", |e| Msg::Socket(2, e));
                }
                Msg::Socket(id, event) => events.push((id, event)),
                Msg::Cancel => commands.cancel_socket(first.take().unwrap()),
            },
        )
        .on_start(Msg::Start),
    );
    let connections = app.take_sockets();
    let opened = Reply::WebSocket(SocketEvent::Opened);
    app.answer(&connections[1], opened.clone());
    app.answer(&connections[0], opened);
    app.tap("Cancel");
    let late = Reply::WebSocket(SocketEvent::Failed(SocketError::Connection));
    app.answer(&connections[0], late.clone());
    let binary = SocketEvent::Message(SocketMessage::Binary(vec![0, 255]));
    app.answer(&connections[1], Reply::WebSocket(binary.clone()));
    let closed = SocketEvent::Closed {
        code: 1000,
        reason: String::new(),
    };
    app.answer(&connections[1], Reply::WebSocket(closed.clone()));
    app.answer(&connections[1], late);
    assert!(
        matches!(app.take_effects().as_slice(), [EffectKind::WebSocket(SocketOperation::Cancel(id))] if id.token() == connections[0].token)
    );
    assert_eq!(
        app.state().1,
        [
            (2, SocketEvent::Opened),
            (1, SocketEvent::Opened),
            (2, binary),
            (2, closed)
        ]
    );
}
