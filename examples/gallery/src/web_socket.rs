use rust_native_phone::{
    ButtonStyle, Color, Commands, Keyboard, SocketEvent, SocketId, SocketMessage, View,
};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct State {
    url: String,
    socket: Option<SocketId>,
    open: bool,
    status: String,
}

#[derive(Debug)]
pub enum Msg {
    Url(String),
    Connect,
    Send,
    Close,
    Cancel,
    Event(SocketEvent),
}

impl State {
    pub fn view(&self, v: &mut View<AppMsg>) {
        if self.socket.is_none() {
            v.label("Use your own secure echo server.")
                .color(Color::Secondary);
            v.text_field(&self.url, |url| AppMsg::WebSocket(Msg::Url(url)))
                .placeholder("wss://")
                .keyboard(Keyboard::Url);
            v.button("Connect", AppMsg::WebSocket(Msg::Connect));
        } else if self.open {
            v.button("Send hello", AppMsg::WebSocket(Msg::Send));
            v.button("Close connection", AppMsg::WebSocket(Msg::Close))
                .style(ButtonStyle::Tonal);
        } else {
            v.button("Cancel connection", AppMsg::WebSocket(Msg::Cancel))
                .style(ButtonStyle::Tonal);
        }
        if !self.status.is_empty() {
            v.label(&self.status);
        }
    }

    pub fn cancel(&mut self, commands: &mut Commands<AppMsg>) {
        if let Some(id) = self.socket.take() {
            commands.cancel_socket(id);
            self.open = false;
            self.status = "Cancelled".into();
        }
    }

    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        match msg {
            Msg::Url(url) => self.url = url,
            Msg::Connect => {
                commands.hide_keyboard();
                self.status = "Connecting…".into();
                self.socket = Some(commands.web_socket(self.url.trim(), |event| {
                    AppMsg::WebSocket(Msg::Event(event))
                }));
            }
            Msg::Send => {
                if let Some(id) = self.socket {
                    commands.send_socket(id, SocketMessage::Text("Hello".into()));
                    self.status = "Waiting for a reply…".into();
                }
            }
            Msg::Close => {
                if let Some(id) = self.socket {
                    self.open = false;
                    self.status = "Closing…".into();
                    commands.close_socket(id);
                }
            }
            Msg::Cancel => self.cancel(commands),
            Msg::Event(SocketEvent::Opened) => {
                self.open = true;
                self.status = "Connected".into();
            }
            Msg::Event(SocketEvent::Message(message)) => {
                self.status = match message {
                    SocketMessage::Text(text) => {
                        format!("Received: {}", text.chars().take(120).collect::<String>())
                    }
                    SocketMessage::Binary(bytes) => format!("Received {} bytes", bytes.len()),
                };
            }
            Msg::Event(SocketEvent::Closed { code, .. }) => {
                self.socket = None;
                self.open = false;
                self.status = format!("Closed ({code})");
            }
            Msg::Event(SocketEvent::Failed(error)) => {
                self.socket = None;
                self.open = false;
                self.status = error.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{App, EffectKind, Reply, SocketError, SocketOperation, Tester};

    #[test]
    fn connects_sends_and_allows_retry_after_failure() {
        let mut app = Tester::new(App::new(
            State::default(),
            State::view,
            |state, msg, commands| {
                if let AppMsg::WebSocket(msg) = msg {
                    state.update(msg, commands);
                }
            },
        ));
        app.type_text("wss://", "wss://echo.example");
        app.tap("Connect");
        app.reply(Reply::WebSocket(SocketEvent::Failed(
            SocketError::Connection,
        )));
        assert!(app.shows("Connection failed"));
        app.tap("Connect");
        app.reply(Reply::WebSocket(SocketEvent::Opened));
        app.tap("Send hello");
        let hello = SocketMessage::Text("Hello".into());
        app.reply(Reply::WebSocket(SocketEvent::Message(hello.clone())));
        assert!(app.shows("Received: Hello"));
        app.tap("Close connection");
        app.reply(Reply::WebSocket(SocketEvent::Closed {
            code: 1000,
            reason: String::new(),
        }));
        assert!(app.shows("Closed (1000)"));
        let effects = app.take_effects();
        assert!(matches!(&effects[2..], [
            EffectKind::WebSocket(SocketOperation::Send(sent, message)),
            EffectKind::WebSocket(SocketOperation::Close(closed))
        ] if sent == closed && *message == hello));
    }
}
