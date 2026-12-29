mod players;

use std::cell::RefCell;

use jni::{
    EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JDoubleArray},
    sys::{jboolean, jdouble, jint},
};
use players::Players;
use rust_native_phone_core::{Node, NodeId};

thread_local! {
    static PLAYERS: RefCell<Players> = RefCell::default();
}

pub(crate) fn reset() {
    PLAYERS.set(Players::default());
}

pub(crate) fn set(id: NodeId, node: &Node, created: bool) {
    PLAYERS.with_borrow_mut(|players| players.set(id, node, created));
}

pub(crate) fn remove(id: NodeId) {
    PLAYERS.with_borrow_mut(|players| players.remove(id));
}

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_motionExit(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    id: jint,
) -> jboolean {
    PLAYERS.with_borrow_mut(|players| players.exit(id.cast_unsigned()))
}

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_motionFrame<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    id: jint,
    seconds: jdouble,
    down: jboolean,
    reduced: jboolean,
    layout: jboolean,
    values: JDoubleArray<'local>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean> {
        PLAYERS.with_borrow_mut(|players| {
            let id = id.cast_unsigned();
            let bounds = if layout {
                let mut before = [0.0; 4];
                let mut after = [0.0; 4];
                values.get_region(env, 0, &mut before)?;
                values.get_region(env, 4, &mut after)?;
                Some([before, after])
            } else {
                None
            };
            let Some(frame) = players.frame(id, seconds, down, reduced, bounds) else {
                return Ok(false);
            };
            values.set_region(
                env,
                0,
                &[
                    frame.x,
                    frame.y,
                    frame.scale_x,
                    frame.scale_y,
                    frame.opacity,
                    frame.number.map_or(f64::NAN, f64::from),
                ],
            )?;
            Ok(frame.running)
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
