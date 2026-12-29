//! Android platform layer for the probe: NSH 0.11.1 permissions/activity helpers plus
//! JNI calls into the debug-only helper AAR.

use std::sync::OnceLock;

use nsh::activity;
use nsh::jni;
use nsh::jni::objects::{GlobalRef, JClass, JString, JValue};
use nsh::permissions;
use nsh::with_env;

use crate::model::*;

/// GlobalRef to ProbeBridge, created by ProbeInitProvider.nativeInit on the main thread
/// through the app class loader. Rust's engine thread cannot FindClass app classes.
static BRIDGE: OnceLock<GlobalRef> = OnceLock::new();

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_danii1kq_fileswiper_probe_helper_ProbeInitProvider_nativeInit<
    'local,
>(
    mut env: jni::JNIEnv<'local>,
    _class: JClass<'local>,
) {
    let found = env
        .find_class("io/github/danii1kq/fileswiper/probe/helper/ProbeBridge")
        .and_then(|class| env.new_global_ref(class));
    match found {
        Ok(class) => {
            let _ = BRIDGE.set(class);
        }
        Err(_) => {
            let _ = env.exception_clear();
        }
    }
}

fn bridge_class<'a>(env: &mut jni::JNIEnv<'a>) -> jni::errors::Result<&'static GlobalRef> {
    let _ = env;
    BRIDGE.get().ok_or(jni::errors::Error::NullPtr("bridge"))
}

fn read_string(
    env: &mut jni::JNIEnv<'_>,
    value: jni::objects::JValueOwned<'_>,
) -> jni::errors::Result<String> {
    let obj = value.l()?;
    if obj.is_null() {
        return Ok(String::new());
    }
    let text: JString = obj.into();
    Ok(String::from(env.get_string(&text)?))
}

fn helper_string(method: &str, sig: &str, args: &[JValue]) -> Result<String, String> {
    with_env(|env| {
        let bridge = bridge_class(env)?;
        let class: &JClass = bridge.as_obj().into();
        let value = env.call_static_method(class, method, sig, args)?;
        read_string(env, value)
    })
    .map_err(|_| "helper_error".to_string())
}

fn helper_string_one(method: &str, sig: &str, arg: &str) -> Result<String, String> {
    with_env(|env| {
        let bridge = bridge_class(env)?;
        let class: &JClass = bridge.as_obj().into();
        let jarg = env.new_string(arg)?;
        let value = env.call_static_method(class, method, sig, &[JValue::Object(&jarg)])?;
        read_string(env, value)
    })
    .map_err(|_| "helper_error".to_string())
}

pub fn runtime_info() -> Result<RuntimeDto, String> {
    let raw = helper_string("runtimeInfo", "()Ljava/lang/String;", &[])?;
    let dto: RuntimeDto = serde_json::from_str(&raw).map_err(|_| "helper_json".to_string())?;
    if !dto.ok {
        return Err(non_empty(&dto.error, "helper_error"));
    }
    Ok(dto)
}

pub fn permission_state(permission: &str) -> Result<String, String> {
    permissions::state(permission)
        .map(|state| state.as_str().to_string())
        .map_err(|_| "permission_error".to_string())
}

pub async fn request_permissions(
    permissions_needed: &[&'static str],
) -> Result<Vec<String>, String> {
    let answers = permissions::request(permissions_needed)
        .await
        .map_err(|_| "permission_error".to_string())?;
    Ok(answers
        .into_iter()
        .map(|state| state.as_str().to_string())
        .collect())
}

pub fn list_fixtures() -> Result<Vec<ItemDto>, String> {
    let raw = helper_string("listFixtures", "()Ljava/lang/String;", &[])?;
    let dto: ListDto = serde_json::from_str(&raw).map_err(|_| "helper_json".to_string())?;
    if !dto.ok {
        return Err(non_empty(&dto.error, "helper_error"));
    }
    Ok(dto.items)
}

pub fn get_item(id: i64) -> Result<ItemDto, String> {
    let raw = helper_string("getMediaItem", "(J)Ljava/lang/String;", &[JValue::Long(id)])?;
    let dto: ItemDto = serde_json::from_str(&raw).map_err(|_| "helper_json".to_string())?;
    if !dto.ok {
        return Err(non_empty(&dto.error, "helper_error"));
    }
    Ok(dto)
}

pub fn thumbnail_for_media(id: i64, max_px: i32) -> Result<ThumbDto, String> {
    let raw = helper_string(
        "thumbnailForMedia",
        "(JI)Ljava/lang/String;",
        &[JValue::Long(id), JValue::Int(max_px)],
    )?;
    let dto: ThumbDto = serde_json::from_str(&raw).map_err(|_| "helper_json".to_string())?;
    if !dto.ok {
        return Err(non_empty(&dto.error, "helper_error"));
    }
    Ok(dto)
}

fn parse_ack(raw: &str) -> Result<(), String> {
    let ack: AckDto = serde_json::from_str(raw).map_err(|_| "helper_json".to_string())?;
    if ack.ok {
        Ok(())
    } else {
        Err(non_empty(&ack.error, "helper_error"))
    }
}

pub fn prepare_trash(token: &str, ids: &[i64]) -> Result<(), String> {
    let raw = with_env(|env| {
        let bridge = bridge_class(env)?;
        let class: &JClass = bridge.as_obj().into();
        let jtoken = env.new_string(token)?;
        let jids = env.new_long_array(ids.len() as i32)?;
        env.set_long_array_region(&jids, 0, ids)?;
        let value = env.call_static_method(
            class,
            "prepareTrash",
            "(Ljava/lang/String;[J)Ljava/lang/String;",
            &[JValue::Object(&jtoken), JValue::Object(&jids)],
        )?;
        read_string(env, value)
    })
    .map_err(|_| "helper_error".to_string())?;
    parse_ack(&raw)
}

pub fn abandon_trash(token: &str) {
    let _ = with_env(|env| {
        let bridge = bridge_class(env)?;
        let class: &JClass = bridge.as_obj().into();
        let jtoken = env.new_string(token)?;
        env.call_static_method(
            class,
            "abandonTrash",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&jtoken)],
        )?;
        Ok(())
    });
}

// NSH owns the result channel. Drop all thread-local JNI references before awaiting.
type Started = std::pin::Pin<
    Box<
        dyn std::future::Future<Output = Result<activity::ActivityResult, activity::ActivityError>>
            + Send,
    >,
>;

async fn launch(trash_token: Option<&str>) -> Result<activity::ActivityResult, String> {
    let started = with_env(|env| {
        let class: &JClass = bridge_class(env)?.as_obj().into();
        let intent = if let Some(token) = trash_token {
            let token = env.new_string(token)?;
            env.call_static_method(
                class,
                "newTrashIntent",
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&token)],
            )?
        } else {
            env.call_static_method(
                class,
                "newOpenDocumentIntent",
                "()Landroid/content/Intent;",
                &[],
            )?
        }
        .l()?;
        if intent.is_null() {
            return Err(jni::errors::Error::NullPtr("intent"));
        }
        Ok(Box::pin(activity::start_for_result(env, &intent)) as Started)
    })
    .map_err(|_| "helper_error")?;
    started.await.map_err(|_| "launch_failed".into())
}

pub async fn launch_trash(token: &str) -> Result<(), String> {
    let result = launch(Some(token)).await;
    if result.is_err() {
        abandon_trash(token);
    }
    result.map(|_| ())
}

pub fn take_trash_outcome(token: &str) -> Result<OutcomeDto, String> {
    let raw = helper_string_one(
        "takeTrashOutcome",
        "(Ljava/lang/String;)Ljava/lang/String;",
        token,
    )?;
    let dto: OutcomeDto = serde_json::from_str(&raw).map_err(|_| "helper_json".to_string())?;
    if dto.ok == Some(false) || dto.status.is_empty() {
        return Err(non_empty(
            dto.error.as_deref().unwrap_or(""),
            "helper_error",
        ));
    }
    Ok(dto)
}

pub fn read_journal() -> Result<String, String> {
    helper_string("readJournal", "()Ljava/lang/String;", &[])
}

pub fn write_journal(json: &str) -> Result<(), String> {
    with_env(|env| {
        let bridge = bridge_class(env)?;
        let class: &JClass = bridge.as_obj().into();
        let jarg = env.new_string(json)?;
        let value = env.call_static_method(
            class,
            "writeJournal",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&jarg)],
        )?;
        Ok(value.z()?)
    })
    .map_err(|_| "helper_error".to_string())
    .and_then(|saved| {
        if saved {
            Ok(())
        } else {
            Err("journal_write_failed".to_string())
        }
    })
}

pub async fn pick_document() -> Result<DocPick, String> {
    let result = launch(None).await?;
    if result.code != activity::RESULT_OK {
        return Ok(DocPick {
            cancelled: true,
            ..DocPick::default()
        });
    }
    let Some(intent_ref) = result.data else {
        return Ok(DocPick {
            cancelled: true,
            ..DocPick::default()
        });
    };

    let describe = |intent_ref: &GlobalRef| -> Result<String, String> {
        with_env(|env| {
            let bridge = bridge_class(env)?;
            let class: &JClass = bridge.as_obj().into();
            let value = env.call_static_method(
                class,
                "describeDocument",
                "(Landroid/content/Intent;)Ljava/lang/String;",
                &[JValue::Object(intent_ref.as_obj())],
            )?;
            read_string(env, value)
        })
        .map_err(|_| "helper_error".to_string())
    };
    let raw = describe(&intent_ref)?;
    let doc: DocumentDto = serde_json::from_str(&raw).map_err(|_| "helper_json".to_string())?;
    if !doc.ok {
        return Ok(DocPick {
            cancelled: false,
            document: None,
            thumb: None,
            error: Some(non_empty(&doc.error, "helper_error")),
        });
    }

    let mut thumb = None;
    if doc.accepted && doc.mime.starts_with("image/") {
        let raw_thumb = with_env(|env| {
            let bridge = bridge_class(env)?;
            let class: &JClass = bridge.as_obj().into();
            let value = env.call_static_method(
                class,
                "thumbnailForDocument",
                "(Landroid/content/Intent;I)Ljava/lang/String;",
                &[
                    JValue::Object(intent_ref.as_obj()),
                    JValue::Int(THUMB_BOUND_PX),
                ],
            )?;
            read_string(env, value)
        });
        if let Ok(raw_thumb) = raw_thumb {
            if let Ok(parsed) = serde_json::from_str::<ThumbDto>(&raw_thumb) {
                if parsed.ok {
                    thumb = Some(parsed);
                }
            }
        }
    }

    Ok(DocPick {
        cancelled: false,
        document: Some(doc),
        thumb,
        error: None,
    })
}

fn non_empty(value: &str, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_string()
    } else {
        value.to_string()
    }
}
