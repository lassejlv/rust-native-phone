use jni::{
    EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::JClass,
    sys::jfloat,
};
use rust_native_phone_core::{Event, Insets, Size, WindowMetrics};

#[unsafe(no_mangle)]
pub(crate) extern "system" fn Java_dev_rustnative_phone_Native_window<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    screen_width: jfloat,
    screen_height: jfloat,
    width: jfloat,
    height: jfloat,
    top: jfloat,
    start: jfloat,
    bottom: jfloat,
    end: jfloat,
) {
    env.with_env(|_| -> Result<()> {
        crate::exports::send(Event::Window(WindowMetrics::android(
            Size::new(screen_width, screen_height),
            Size::new(width, height),
            Insets {
                top,
                start,
                bottom,
                end,
            },
        )));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}
