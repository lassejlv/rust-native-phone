use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    mem,
    path::PathBuf,
    sync::OnceLock,
    time::UNIX_EPOCH,
};

use jni::{
    Env, JValue,
    errors::Result,
    jni_sig, jni_str,
    objects::{JIntArray, JObject, JObjectArray, JString},
};
use rust_native_phone_core::{
    Backend, Common, Config, Device, Effect, EffectKind, Element, Event, Node, NodeId, Reply,
    Request, SecretError, SignInRequest, Tree, Weight,
};
use serde::Serialize;

use crate::host::{call, try_call};
use crate::native::NativeFactory;

/// Sends the view tree to the Kotlin host as small JSON documents.
#[derive(Debug, Default)]
pub(crate) struct Views {
    config: Cell<Config>,
    changed_lists: RefCell<BTreeSet<NodeId>>,
}

#[derive(Serialize)]
struct Props<'node> {
    element: &'node Element,
    common: &'node Common,
}

fn props(node: &Node) -> String {
    json(&Props {
        element: &node.element,
        common: &node.common,
    })
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("elements only hold plain values")
}

fn java_id(id: NodeId) -> JValue<'static> {
    JValue::Int(id.cast_signed())
}

impl Views {
    /// Repeat the settings for a new activity.
    pub(crate) fn reattach(&self) {
        crate::animation::reset();
        self.configure(self.config.get());
    }
}

impl Backend for Views {
    fn language(&self) -> String {
        device_part(2)
    }

    fn create(&self, id: NodeId, node: &Node, tree: &Tree) {
        crate::animation::set(id, node.common.motion.as_deref(), true);
        let props = props(node);
        let in_row = tree.in_list_row(id);
        call(|env, host| {
            let props = env.new_string(&props)?;
            env.call_method(
                host,
                jni_str!("create"),
                jni_sig!("(ILjava/lang/String;Z)V"),
                &[java_id(id), JValue::Object(&props), JValue::Bool(in_row)],
            )?;
            if let Element::Native(native) = &node.element
                && let Some(factory) = native.factory::<NativeFactory>()
            {
                let context = env
                    .call_method(
                        host,
                        jni_str!("context"),
                        jni_sig!("()Landroid/content/Context;"),
                        &[],
                    )?
                    .l()?;
                let view = factory.make(env, &context, id)?;
                env.call_method(
                    host,
                    jni_str!("attach"),
                    jni_sig!("(ILandroid/view/View;)V"),
                    &[java_id(id), JValue::Object(&view)],
                )?;
                (factory.update)(env, &view)?;
            }
            Ok(())
        });
    }

    fn update(&self, id: NodeId, node: &Node, _: &Tree) {
        crate::animation::set(id, node.common.motion.as_deref(), false);
        if matches!(node.element, Element::Section(_)) {
            self.changed_lists.borrow_mut().insert(node.parent);
        }
        let props = props(node);
        call(|env, host| {
            let props = env.new_string(&props)?;
            env.call_method(
                host,
                jni_str!("update"),
                jni_sig!("(ILjava/lang/String;I)V"),
                &[java_id(id), JValue::Object(&props), java_id(node.parent)],
            )?;
            if let Element::Native(native) = &node.element
                && let Some(factory) = native.factory::<NativeFactory>()
            {
                let view = env
                    .call_method(
                        host,
                        jni_str!("nativeView"),
                        jni_sig!("(I)Landroid/view/View;"),
                        &[java_id(id)],
                    )?
                    .l()?;
                if !view.is_null() {
                    (factory.update)(env, &view)?;
                }
            }
            Ok(())
        });
    }

    fn set_children(&self, id: NodeId, node: &Node, _: &Tree) {
        match node.element {
            Element::List(_) => {
                self.changed_lists.borrow_mut().insert(id);
            }
            Element::Section(_) => {
                self.changed_lists.borrow_mut().insert(node.parent);
            }
            _ => {
                let ids: Vec<i32> = node.children.iter().map(|id| id.cast_signed()).collect();
                call(|env, host| send_ids(env, host, jni_str!("children"), id, &ids));
            }
        }
    }

    fn remove(&self, id: NodeId) {
        crate::animation::set(id, None, false);
        call(|env, host| {
            env.call_method(host, jni_str!("remove"), jni_sig!("(I)V"), &[java_id(id)])?;
            Ok(())
        });
    }

    fn commit(&self, tree: &Tree) {
        for list in mem::take(&mut *self.changed_lists.borrow_mut()) {
            let mut flat = Vec::new();
            for section in tree.sections(list) {
                flat.push(section.id.cast_signed());
                flat.push(i32::try_from(section.rows.len()).unwrap_or(i32::MAX));
                flat.extend(section.rows.iter().map(|id| id.cast_signed()));
            }
            call(|env, host| send_ids(env, host, jni_str!("sections"), list, &flat));
        }
        call(|env, host| {
            env.call_method(host, jni_str!("commit"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn focus(&self, id: NodeId) {
        call(|env, host| {
            env.call_method(host, jni_str!("focus"), jni_sig!("(I)V"), &[java_id(id)])?;
            Ok(())
        });
    }

    fn accessibility_focus(&self, id: NodeId) {
        call(|env, host| {
            env.call_method(
                host,
                jni_str!("accessibilityFocus"),
                jni_sig!("(I)V"),
                &[java_id(id)],
            )?;
            Ok(())
        });
    }

    fn scroll_to(&self, container: NodeId, child: NodeId) {
        call(|env, host| {
            env.call_method(
                host,
                jni_str!("scrollTo"),
                jni_sig!("(II)V"),
                &[java_id(container), java_id(child)],
            )?;
            Ok(())
        });
    }

    fn perform(&self, effect: Effect) {
        call(|env, host| perform(env, host, &effect));
    }

    fn watch_location(&self, enabled: bool) {
        call(|env, host| {
            env.call_method(
                host,
                jni_str!("watchLocation"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(enabled)],
            )?;
            Ok(())
        });
    }

    fn configure(&self, config: Config) {
        self.config.set(config);
        let weight = config.title_weight.map(|weight| match weight {
            Weight::Regular => "regular",
            Weight::Medium => "medium",
            Weight::Semibold => "semibold",
            Weight::Bold => "bold",
        });
        if let Some(weight) = weight {
            call(|env, host| send_text(env, host, jni_str!("configure"), weight));
        }
    }
}

fn send_ids(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    method: &jni::strings::JNIStr,
    id: NodeId,
    ids: &[i32],
) -> Result<()> {
    let array = JIntArray::new(env, ids.len())?;
    array.set_region(env, 0, ids)?;
    env.call_method(
        host,
        method,
        jni_sig!("(I[I)V"),
        &[java_id(id), JValue::Object(&array)],
    )?;
    Ok(())
}

fn send_text(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    method: &jni::strings::JNIStr,
    text: &str,
) -> Result<()> {
    let text = env.new_string(text)?;
    env.call_method(
        host,
        method,
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&text)],
    )?;
    Ok(())
}

fn perform(env: &mut Env<'_>, host: &JObject<'_>, effect: &Effect) -> Result<()> {
    let token = effect.token.cast_signed();
    match &effect.kind {
        #[cfg(feature = "media")]
        EffectKind::Media(key, command) => crate::media::control(env, host, key, *command)?,
        EffectKind::Store(request) => {
            let props = env.new_string(json(request))?;
            env.call_method(
                host,
                jni_str!("store"),
                jni_sig!("(ILjava/lang/String;)V"),
                &[JValue::Int(token), JValue::Object(&props)],
            )?;
        }
        EffectKind::Dialog(dialog) => {
            let props = env.new_string(json(dialog))?;
            env.call_method(
                host,
                jni_str!("dialog"),
                jni_sig!("(ILjava/lang/String;)V"),
                &[JValue::Int(token), JValue::Object(&props)],
            )?;
        }
        EffectKind::Haptic(haptic) => {
            let name = json(haptic);
            send_text(env, host, jni_str!("haptic"), name.trim_matches('"'))?;
        }
        EffectKind::Appearance(mode) => {
            let name = json(mode);
            send_text(env, host, jni_str!("appearance"), name.trim_matches('"'))?;
        }
        EffectKind::Copy(text) => send_text(env, host, jni_str!("copy"), text)?,
        EffectKind::Announce(text) => send_text(env, host, jni_str!("announce"), text)?,
        EffectKind::Share(text) => send_text(env, host, jni_str!("share"), text)?,
        EffectKind::Toast(text) => send_text(env, host, jni_str!("toast"), text)?,
        EffectKind::Paste => {
            let text = read_text(
                env,
                host,
                jni_str!("paste"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            reply(effect, Reply::Text(text));
        }
        EffectKind::OpenUrl(url) => {
            let url = env.new_string(url)?;
            let opened = env
                .call_method(
                    host,
                    jni_str!("openUrl"),
                    jni_sig!("(Ljava/lang/String;)Z"),
                    &[JValue::Object(&url)],
                )?
                .z()?;
            reply(effect, Reply::Flag(opened));
        }
        EffectKind::AuthenticationAvailability(policy)
        | EffectKind::Authenticate { policy, .. } => {
            let credential = match policy {
                rust_native_phone_core::AuthenticationPolicy::BiometricsOnly => false,
                rust_native_phone_core::AuthenticationPolicy::BiometricsOrDeviceCredential => true,
            };
            let reason = if let EffectKind::Authenticate { reason, .. } = &effect.kind {
                env.new_string(reason)?
            } else {
                JString::null()
            };
            env.call_method(
                host,
                jni_str!("localAuthentication"),
                jni_sig!("(IZLjava/lang/String;)V"),
                &[
                    JValue::Int(token),
                    JValue::Bool(credential),
                    JValue::Object(&reason),
                ],
            )?;
        }
        EffectKind::CancelAuthentication(id) => {
            env.call_method(
                host,
                jni_str!("cancelAuthentication"),
                jni_sig!("(I)V"),
                &[JValue::Int(id.cast_signed())],
            )?;
        }
        EffectKind::BackgroundLocation(operation) => {
            let props = env.new_string(json(operation))?;
            env.call_method(
                host,
                jni_str!("backgroundLocation"),
                jni_sig!("(ILjava/lang/String;)V"),
                &[JValue::Int(token), JValue::Object(&props)],
            )?;
        }
        EffectKind::LocationPermission => {
            env.call_method(
                host,
                jni_str!("locationPermission"),
                jni_sig!("(I)V"),
                &[JValue::Int(token)],
            )?;
        }
        EffectKind::Radio(request) => {
            if let Err(error) = request.validate() {
                reply(effect, Reply::Radio(Err(error)));
                return Ok(());
            }
            let props = env.new_string(json(request))?;
            env.call_method(
                host,
                jni_str!("radio"),
                jni_sig!("(ILjava/lang/String;)V"),
                &[JValue::Int(token), JValue::Object(&props)],
            )?;
        }
        EffectKind::Location(timeout) => {
            let millis = i64::try_from(timeout.as_millis()).unwrap_or(i64::MAX);
            env.call_method(
                host,
                jni_str!("location"),
                jni_sig!("(IJ)V"),
                &[JValue::Int(token), JValue::Long(millis)],
            )?;
        }
        EffectKind::Fetch(request) => fetch(env, host, token, request, false)?,
        EffectKind::StreamLines(request) => fetch(env, host, token, request, true)?,
        EffectKind::WebSocket(operation) => crate::socket::perform(env, host, token, operation)?,
        #[cfg(feature = "background-jobs")]
        EffectKind::ScheduleJob(delay) => reply(
            effect,
            Reply::Job(crate::background::request(env, host, Some(*delay))?),
        ),
        #[cfg(feature = "background-jobs")]
        EffectKind::CancelJob => reply(
            effect,
            Reply::Job(crate::background::request(env, host, None)?),
        ),
        EffectKind::CancelRequest(id) => {
            env.call_method(
                host,
                jni_str!("cancelRequest"),
                jni_sig!("(I)V"),
                &[JValue::Int(id.cast_signed())],
            )?;
        }
        EffectKind::OpenWebPage(url) => {
            let url = env.new_string(url)?;
            let opened = env
                .call_method(
                    host,
                    jni_str!("openWebPage"),
                    jni_sig!("(Ljava/lang/String;)Z"),
                    &[JValue::Object(&url)],
                )?
                .z()?;
            reply(effect, Reply::Flag(opened));
        }
        EffectKind::SignIn(request) => {
            let (method, first, second) = match request {
                SignInRequest::Browser { url, redirect_uri } => {
                    (jni_str!("browserSignIn"), url, redirect_uri)
                }
                SignInRequest::Google { client_id, nonce } => {
                    (jni_str!("googleSignIn"), client_id, nonce)
                }
            };
            let first = env.new_string(first)?;
            let second = env.new_string(second)?;
            env.call_method(
                host,
                method,
                jni_sig!("(ILjava/lang/String;Ljava/lang/String;)V"),
                &[
                    JValue::Int(token),
                    JValue::Object(&first),
                    JValue::Object(&second),
                ],
            )?;
        }
        EffectKind::ReadPreference(key) => {
            let key = env.new_string(key)?;
            let value = read_text(
                env,
                host,
                jni_str!("readPreference"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&key)],
            )?;
            reply(
                effect,
                Reply::Preference(value.as_deref().and_then(crate::account::preference)),
            );
        }
        EffectKind::After(delay) => {
            let delay = i64::try_from(delay.as_millis()).unwrap_or(i64::MAX);
            env.call_method(
                host,
                jni_str!("after"),
                jni_sig!("(IJ)V"),
                &[JValue::Int(token), JValue::Long(delay)],
            )?;
        }
        EffectKind::Notify(notification) => {
            let props = env.new_string(json(notification))?;
            let time = notification.time.duration_since(UNIX_EPOCH);
            let time = time.map_or(0, |time| time.as_millis());
            env.call_method(
                host,
                jni_str!("notify"),
                jni_sig!("(ILjava/lang/String;J)V"),
                &[
                    JValue::Int(token),
                    JValue::Object(&props),
                    JValue::Long(i64::try_from(time).unwrap_or(i64::MAX)),
                ],
            )?;
        }
        EffectKind::CancelNotification(id) => {
            send_text(env, host, jni_str!("cancelNotification"), id)?;
        }
        EffectKind::NotificationPermission | EffectKind::RequestNotificationPermission => {
            let request = matches!(effect.kind, EffectKind::RequestNotificationPermission);
            env.call_method(
                host,
                jni_str!("notificationPermission"),
                jni_sig!("(IZ)V"),
                &[JValue::Int(token), JValue::Bool(request)],
            )?;
        }
        EffectKind::RegisterPush { at_launch } => {
            env.call_method(
                host,
                jni_str!("registerPush"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(*at_launch)],
            )?;
        }
        EffectKind::OngoingProgress(id) => {
            let id = env.new_string(id)?;
            let progress = env
                .call_method(
                    host,
                    jni_str!("ongoingProgress"),
                    jni_sig!("(Ljava/lang/String;)I"),
                    &[JValue::Object(&id)],
                )?
                .i()?;
            reply(effect, Reply::OngoingProgress(u8::try_from(progress).ok()));
        }
        EffectKind::PickDocuments(request) => crate::documents::pick(env, host, token, request)?,
        EffectKind::ExportDocument(export) => crate::documents::export(env, host, token, export)?,
        EffectKind::PickPhoto | EffectKind::TakePhoto => {
            let method = match effect.kind {
                EffectKind::PickPhoto => jni_str!("pickPhoto"),
                _ => jni_str!("takePhoto"),
            };
            env.call_method(host, method, jni_sig!("(I)V"), &[JValue::Int(token)])?;
        }
        EffectKind::HideKeyboard => {
            env.call_method(host, jni_str!("hideKeyboard"), jni_sig!("()V"), &[])?;
        }
        _ => {}
    }
    Ok(())
}

fn reply(effect: &Effect, reply: Reply) {
    crate::exports::send(Event::Reply {
        token: effect.token,
        reply,
    });
}

fn fetch(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    token: i32,
    request: &Request,
    stream: bool,
) -> Result<()> {
    let method = env.new_string(request.method.to_string())?;
    let url = env.new_string(&request.url)?;
    let empty = env.new_string("")?;
    let headers = JObjectArray::<JString>::new(env, request.headers.len() * 2, &empty)?;
    let parts = request
        .headers
        .iter()
        .flat_map(|(name, value)| [name, value]);
    for (index, part) in parts.enumerate() {
        let part = env.new_string(part)?;
        headers.set_element(env, index, &part)?;
    }
    let body = env.byte_array_from_slice(&request.body)?;
    // Java takes zero for no limit at all.
    let timeout = i32::try_from(request.timeout.as_millis())
        .unwrap_or(i32::MAX)
        .max(1);
    env.call_method(
        host,
        jni_str!("fetch"),
        jni_sig!("(ILjava/lang/String;Ljava/lang/String;[Ljava/lang/String;[BIZ)V"),
        &[
            JValue::Int(token),
            JValue::Object(&method),
            JValue::Object(&url),
            JValue::Object(&headers),
            JValue::Object(&body),
            JValue::Int(timeout),
            JValue::Bool(stream),
        ],
    )?;
    Ok(())
}

fn read_text(
    env: &mut Env<'_>,
    host: &JObject<'_>,
    method: &jni::strings::JNIStr,
    signature: jni::signature::MethodSignature<'_, '_>,
    arguments: &[JValue<'_>],
) -> Result<Option<String>> {
    let value = env.call_method(host, method, signature, arguments)?.l()?;
    if value.is_null() {
        return Ok(None);
    }
    let text = env.cast_local::<JString>(value)?;
    text.try_to_string(env).map(Some)
}

/// Read a value saved with [`storage_set`].
///
/// # Panics
///
/// If called before the app has launched.
#[must_use]
pub fn storage_get(key: &str) -> Option<String> {
    call(|env, host| {
        let key = env.new_string(key)?;
        read_text(
            env,
            host,
            jni_str!("load"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&key)],
        )
    })
}

/// The app's own folder, which stays when the app closes.
///
/// # Panics
///
/// If the app hasn't started, or the first time if called away from the main thread.
pub fn folder() -> PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    let find = || {
        let path = call(|env, host| {
            read_text(
                env,
                host,
                jni_str!("folder"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )
        });
        PathBuf::from(path.expect("every app has a folder"))
    };
    FOLDER.get_or_init(find).clone()
}

/// Save a value in the app's shared preferences.
///
/// # Panics
///
/// If called before the app has launched.
pub fn storage_set(key: &str, value: &str) {
    call(|env, host| {
        let key = env.new_string(key)?;
        let value = env.new_string(value)?;
        env.call_method(
            host,
            jni_str!("save"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
        Ok(())
    });
}

/// Remove a saved value.
///
/// # Panics
///
/// If called before the app has launched.
pub fn storage_remove(key: &str) {
    call(|env, host| send_text(env, host, jni_str!("forget"), key));
}

fn secret_error(error: &jni::errors::Error) -> SecretError {
    SecretError::new(format!("the Keystore failed: {error}"))
}

/// Read a secret that the Keystore's key encrypted.
///
/// # Errors
///
/// If the Keystore can't decrypt it.
pub fn secret_get(key: &str) -> std::result::Result<Option<String>, SecretError> {
    try_call(|env, host| {
        let key = env.new_string(key)?;
        read_text(
            env,
            host,
            jni_str!("loadSecret"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&key)],
        )
    })
    .map_err(|error| secret_error(&error))
}

/// Encrypt a secret with a key from the Keystore and keep it on this phone only.
///
/// # Errors
///
/// If the Keystore can't encrypt it or the phone can't write it.
pub fn secret_set(key: &str, value: &str) -> std::result::Result<(), SecretError> {
    try_call(|env, host| {
        let key = env.new_string(key)?;
        let value = env.new_string(value)?;
        env.call_method(
            host,
            jni_str!("saveSecret"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
        Ok(())
    })
    .map_err(|error| secret_error(&error))
}

/// Remove a secret.
///
/// # Errors
///
/// If Android refuses.
pub fn secret_remove(key: &str) -> std::result::Result<(), SecretError> {
    try_call(|env, host| send_text(env, host, jni_str!("forgetSecret"), key))
        .map_err(|error| secret_error(&error))
}

fn device_part(index: i32) -> String {
    try_call(|env, host| {
        read_text(
            env,
            host,
            jni_str!("device"),
            jni_sig!("(I)Ljava/lang/String;"),
            &[JValue::Int(index)],
        )
    })
    .ok()
    .flatten()
    .unwrap_or_default()
}

/// Describe the phone.
#[must_use]
pub fn device() -> Device {
    Device {
        system: "Android".to_owned(),
        version: device_part(0),
        model: device_part(1),
        language: device_part(2),
        has_haptics: device_part(3) == "true",
    }
}
