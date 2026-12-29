use std::fmt;

use crate::{
    Commands, Effect, EffectKind, Token,
    commands::{Callback, Pending},
    effect::next_token,
};

/// A connection owned by the app until it closes, fails or is cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SocketId(pub(crate) Token);

impl SocketId {
    #[doc(hidden)]
    #[must_use]
    pub fn token(self) -> Token {
        self.0
    }
}

/// One complete WebSocket message, up to 1 MiB.
#[derive(Clone, PartialEq, Eq)]
pub enum SocketMessage {
    /// UTF-8 text.
    Text(String),
    /// Arbitrary bytes.
    Binary(Vec<u8>),
}

impl SocketMessage {
    /// Maximum size in bytes in either direction.
    pub const LIMIT: usize = 1024 * 1024;

    /// Size of the payload, in bytes.
    #[must_use]
    pub fn size(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Binary(bytes) => bytes.len(),
        }
    }
}

impl fmt::Debug for SocketMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Text(_) => "Text",
            Self::Binary(_) => "Binary",
        };
        write!(f, "{kind}({} bytes)", self.size())
    }
}

/// A terminal failure, without the URL or the message contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketError {
    /// Expected a secure WebSocket URL without user information or a fragment.
    InvalidUrl,
    /// The platform has no configured WebSocket implementation.
    Unavailable,
    /// The handshake, connection or read failed.
    Connection,
    /// The socket wasn't open or couldn't accept the message.
    Send,
    /// A message exceeded the size limit.
    TooLarge,
}

impl fmt::Display for SocketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidUrl => "Enter a wss:// address without credentials or a fragment",
            Self::Unavailable => "WebSockets are unavailable",
            Self::Connection => "Connection failed",
            Self::Send => "Message could not be sent",
            Self::TooLarge => "Message exceeds 1 MiB",
        })
    }
}

impl std::error::Error for SocketError {}

/// A connection opens once, delivers messages, then closes or fails.
#[derive(Clone, PartialEq, Eq)]
pub enum SocketEvent {
    /// The handshake succeeded. You can now send messages.
    Opened,
    /// One incoming message.
    Message(SocketMessage),
    /// The connection closed.
    Closed {
        /// WebSocket status code.
        code: u16,
        /// Optional explanation from the peer, empty if absent.
        reason: String,
    },
    /// No further messages will arrive.
    Failed(SocketError),
}

impl SocketEvent {
    pub(crate) fn terminal(&self) -> bool {
        matches!(self, Self::Closed { .. } | Self::Failed(_))
    }
}

impl fmt::Debug for SocketEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opened => f.write_str("Opened"),
            Self::Message(message) => f.debug_tuple("Message").field(message).finish(),
            Self::Closed { code, .. } => f
                .debug_struct("Closed")
                .field("code", code)
                .finish_non_exhaustive(),
            Self::Failed(error) => f.debug_tuple("Failed").field(error).finish(),
        }
    }
}

/// WebSocket effects visible in [`Tester`](crate::Tester).
#[derive(Clone, PartialEq, Eq)]
pub enum SocketOperation {
    /// Start a handshake.
    Open(String),
    /// Write a complete message.
    Send(SocketId, SocketMessage),
    /// Request a normal close (1000).
    Close(SocketId),
    /// Abort the connection immediately.
    Cancel(SocketId),
}

impl SocketOperation {
    pub(crate) fn socket(&self) -> Option<SocketId> {
        match self {
            Self::Open(_) => None,
            Self::Send(id, _) | Self::Close(id) | Self::Cancel(id) => Some(*id),
        }
    }

    #[doc(hidden)]
    pub fn secure_url(address: &str) -> Result<String, SocketError> {
        let url = url::Url::parse(address).map_err(|_| SocketError::InvalidUrl)?;
        if !address
            .get(..6)
            .is_some_and(|s| s.eq_ignore_ascii_case("wss://"))
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || address.contains(['\\', '\r', '\n', '\t'])
        {
            return Err(SocketError::InvalidUrl);
        }
        Ok(url.into())
    }
}

impl fmt::Debug for SocketOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(_) => f.write_str("Open(..)"),
            Self::Send(id, message) => f.debug_tuple("Send").field(id).field(message).finish(),
            Self::Close(id) => f.debug_tuple("Close").field(id).finish(),
            Self::Cancel(id) => f.debug_tuple("Cancel").field(id).finish(),
        }
    }
}

impl<M: 'static> Commands<M> {
    /// Connect to a `wss://` server. Wait for [`SocketEvent::Opened`] before sending.
    pub fn web_socket(
        &mut self,
        address: impl Into<String>,
        message: impl FnMut(SocketEvent) -> M + 'static,
    ) -> SocketId {
        let token = next_token();
        self.pending.push(Pending {
            effect: Effect {
                token,
                kind: EffectKind::WebSocket(SocketOperation::Open(address.into())),
            },
            reply: Some(Callback::Socket(Box::new(message))),
        });
        SocketId(token)
    }

    /// Write a complete message. A failed write ends the socket with [`SocketEvent::Failed`].
    pub fn send_socket(&mut self, id: SocketId, message: SocketMessage) {
        self.push(EffectKind::WebSocket(SocketOperation::Send(id, message)));
    }

    /// Request a normal close. Keep listening for the final close or failure.
    pub fn close_socket(&mut self, id: SocketId) {
        self.push(EffectKind::WebSocket(SocketOperation::Close(id)));
    }

    /// Stop listening immediately, suppress queued replies and abort the socket.
    pub fn cancel_socket(&mut self, id: SocketId) {
        self.push(EffectKind::WebSocket(SocketOperation::Cancel(id)));
    }
}
