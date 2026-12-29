use std::path::PathBuf;

use rust_native_phone_core::{Document, DocumentError, Reply};

pub(crate) fn decode(kind: i32, status: i32, content: Option<String>) -> Reply {
    let result = match status {
        152 => Ok(()),
        153 => Err(DocumentError::Cancelled),
        154 => Err(DocumentError::Busy),
        155 => Err(DocumentError::Unavailable),
        156 => Err(DocumentError::AccessDenied),
        157 => Err(DocumentError::TooLarge),
        _ => Err(DocumentError::Failed),
    };
    if kind == 151 {
        return Reply::DocumentExported(result);
    }
    Reply::Documents(result.and_then(|()| {
        content
            .as_deref()
            .and_then(files)
            .ok_or(DocumentError::Failed)
    }))
}

fn files(content: &str) -> Option<Vec<Document>> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(content).ok()?;
    if rows.is_empty() || rows.len() > 32 {
        return None;
    }
    rows.into_iter()
        .map(|row| {
            let path = PathBuf::from(row.get("path")?.as_str()?);
            path.is_absolute().then(|| {
                let name = row
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                Document::temporary(name.into(), path)
            })
        })
        .collect()
}

#[cfg(target_os = "android")]
pub(crate) fn pick(
    env: &mut jni::Env<'_>,
    host: &jni::objects::JObject<'_>,
    token: i32,
    request: &rust_native_phone_core::DocumentPicker,
) -> jni::errors::Result<()> {
    use jni::{
        jni_sig, jni_str,
        objects::{JObjectArray, JString, JValue},
    };

    let empty = env.new_string("")?;
    let types = JObjectArray::<JString>::new(env, request.types().len(), &empty)?;
    for (index, mime) in request.types().iter().enumerate() {
        let value = env.new_string(mime)?;
        types.set_element(env, index, &value)?;
    }
    env.call_method(
        host,
        jni_str!("pickDocuments"),
        jni_sig!("(I[Ljava/lang/String;Z)V"),
        &[
            JValue::Int(token),
            JValue::Object(&types),
            JValue::Bool(request.allows_multiple()),
        ],
    )?;
    Ok(())
}

#[cfg(target_os = "android")]
pub(crate) fn export(
    env: &mut jni::Env<'_>,
    host: &jni::objects::JObject<'_>,
    token: i32,
    export: &rust_native_phone_core::DocumentExport,
) -> jni::errors::Result<()> {
    use jni::{jni_sig, jni_str, objects::JValue};

    let name = env.new_string(export.name())?;
    let mime = env.new_string(export.mime_type())?;
    let bytes = env.byte_array_from_slice(export.bytes())?;
    env.call_method(
        host,
        jni_str!("exportDocument"),
        jni_sig!("(ILjava/lang/String;Ljava/lang/String;[B)V"),
        &[
            JValue::Int(token),
            JValue::Object(&name),
            JValue::Object(&mime),
            JValue::Object(&bytes),
        ],
    )?;
    Ok(())
}
