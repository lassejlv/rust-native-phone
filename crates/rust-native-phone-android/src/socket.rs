use jni::{
    Env, EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    jni_sig, jni_str,
    objects::{JByteArray, JClass, JObject, JValue},
};
use rust_native_phone_core::{
    Event, Reply, SocketError, SocketEvent, SocketMessage, SocketOperation,
};

use crate::exports::send;

pub(crate) fn perform(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    token: i32,
    operation: &SocketOperation,
) -> Result<()> {
    match operation {
        SocketOperation::Open(address) => {
            let Ok(url) = SocketOperation::secure_url(address) else {
                send(Event::Reply {
                    token: token.cast_unsigned(),
                    reply: Reply::WebSocket(SocketEvent::Failed(SocketError::InvalidUrl)),
                });
                return Ok(());
            };
            let url = env.new_string(url)?;
            env.call_method(
                host,
                jni_str!("socketOpen"),
                jni_sig!("(ILjava/lang/String;)V"),
                &[JValue::Int(token), JValue::Object(&url)],
            )?;
        }
        SocketOperation::Send(id, message) => {
            if message.size() > SocketMessage::LIMIT {
                perform(env, host, token, &SocketOperation::Cancel(*id))?;
                send(Event::Reply {
                    token: id.token(),
                    reply: Reply::WebSocket(SocketEvent::Failed(SocketError::TooLarge)),
                });
                return Ok(());
            }
            let (text, bytes) = match message {
                SocketMessage::Text(text) => (true, text.as_bytes()),
                SocketMessage::Binary(bytes) => (false, bytes.as_slice()),
            };
            let bytes = env.byte_array_from_slice(bytes)?;
            env.call_method(
                host,
                jni_str!("socketSend"),
                jni_sig!("(IZ[B)V"),
                &[
                    JValue::Int(id.token().cast_signed()),
                    JValue::Bool(text),
                    JValue::Object(&bytes),
                ],
            )?;
        }
        SocketOperation::Close(id) | SocketOperation::Cancel(id) => {
            env.call_method(
                host,
                jni_str!("socketClose"),
                jni_sig!("(IZ)V"),
                &[
                    JValue::Int(id.token().cast_signed()),
                    JValue::Bool(matches!(operation, SocketOperation::Cancel(_))),
                ],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn event(kind: i32, index: i32, text: Option<String>) -> Reply {
    Reply::WebSocket(match kind {
        110 => SocketEvent::Opened,
        111 => SocketEvent::Message(SocketMessage::Text(text.unwrap_or_default())),
        112 => SocketEvent::Closed {
            code: u16::try_from(index).unwrap_or_default(),
            reason: text.unwrap_or_default(),
        },
        _ => SocketEvent::Failed(match index {
            1 => SocketError::Send,
            2 => SocketError::TooLarge,
            3 => SocketError::Unavailable,
            _ => SocketError::Connection,
        }),
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_socketBytes<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    token: i32,
    bytes: JByteArray<'local>,
) {
    env.with_env(|env| -> Result<()> {
        let bytes = env.convert_byte_array(&bytes)?;
        send(Event::Reply {
            token: token.cast_unsigned(),
            reply: Reply::WebSocket(SocketEvent::Message(SocketMessage::Binary(bytes))),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}
