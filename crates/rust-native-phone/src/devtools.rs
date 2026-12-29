use std::path::PathBuf;

use crate::App;

pub(crate) fn launch<S: 'static, M: 'static>(app: App<S, M>) -> App<S, M> {
    app.development_launch(
        option_env!("RNP_DEV_PREVIEW"),
        option_env!("RNP_DEV_INSPECT") == Some("1"),
        option_env!("RNP_DEV_RELOAD").and_then(|value| value.parse().ok()),
        cache_dir,
    )
}

#[cfg(target_os = "ios")]
fn cache_dir() -> Option<PathBuf> {
    use objc2_foundation::{NSFileManager, NSSearchPathDirectory, NSSearchPathDomainMask};

    let url = NSFileManager::defaultManager()
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::CachesDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            None,
            true,
        )
        .ok()?;
    Some(PathBuf::from(url.path()?.to_string()))
}

#[cfg(target_os = "android")]
fn cache_dir() -> Option<PathBuf> {
    use jni::{jni_sig, jni_str, objects::JString};

    crate::android::with_activity(|env, activity| {
        let folder = env
            .call_method(
                activity,
                jni_str!("getCacheDir"),
                jni_sig!("()Ljava/io/File;"),
                &[],
            )?
            .l()?;
        if folder.is_null() {
            return Ok(None);
        }
        let path = env
            .call_method(
                &folder,
                jni_str!("getAbsolutePath"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        Ok(Some(PathBuf::from(
            env.cast_local::<JString>(path)?.try_to_string(env)?,
        )))
    })
    .ok()
    .flatten()
}
