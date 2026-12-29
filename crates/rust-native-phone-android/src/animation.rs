use std::{cell::RefCell, collections::HashMap};

use jni::{
    EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JDoubleArray},
    sys::{jboolean, jdouble, jint},
};
use rust_native_phone_core::{Motion, NodeId, playback::Playback};

thread_local! {
    static PLAYERS: RefCell<HashMap<NodeId, Playback>> = RefCell::default();
}

pub(crate) fn reset() {
    PLAYERS.with_borrow_mut(HashMap::clear);
}

pub(crate) fn set(id: NodeId, settings: Option<&Motion>, created: bool) {
    PLAYERS.with_borrow_mut(|players| {
        if let Some(&settings) = settings {
            if !created && let Some(player) = players.get_mut(&id) {
                player.update(settings);
            } else {
                players.insert(id, Playback::new(settings));
            }
        } else {
            players.remove(&id);
        }
    });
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
            let Some(player) = players.get_mut(&id.cast_unsigned()) else {
                return Ok(false);
            };
            if layout {
                let mut before = [0.0; 4];
                let mut after = [0.0; 4];
                values.get_region(env, 0, &mut before)?;
                values.get_region(env, 4, &mut after)?;
                player.layout(before, after);
            }
            let frame = player.frame(seconds, down, reduced);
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
