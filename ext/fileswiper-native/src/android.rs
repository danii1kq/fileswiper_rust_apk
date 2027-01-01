//! Read-only SAF selection and bounded previews. MediaStore access is separate.
pub mod device;

use base64::Engine;
use std::collections::HashSet;
use std::path::PathBuf;

use nsh::activity;
use nsh::jni::JNIEnv;
use nsh::jni::objects::{JByteArray, JObject, JObjectArray, JString, JValue};
use nsh::jni::sys::jobject;

use crate::model::{Capability, Item};

const ACTION_OPEN_DOCUMENT: &str = "android.intent.action.OPEN_DOCUMENT";
const CATEGORY_OPENABLE: &str = "android.intent.category.OPENABLE";
const EXTRA_ALLOW_MULTIPLE: &str = "android.intent.extra.ALLOW_MULTIPLE";

const FLAG_GRANT_READ_URI_PERMISSION: i32 = 0x0000_0001;
const FLAG_GRANT_PERSISTABLE_URI_PERMISSION: i32 = 0x0000_0040;
const PERMISSION_GRANTED: i32 = 0;

const MAX_PICK_ITEMS: usize = 200;
const MAX_URI_CHARS: usize = 4096;
const MAX_NAME_CHARS: usize = 512;
const MAX_ALBUM_CHARS: usize = 120;
const MAX_DATE_MS: i64 = 4_102_444_800_000; // 2100-01-01T00:00:00Z

const MAX_TEXT_BYTES: usize = 32 * 1024;
const MAX_TEXT_CHARS: usize = 4000;
const MAX_IMAGE_INPUT_BYTES: usize = 24 * 1024 * 1024;
const MAX_IMAGE_DIM: i32 = 960;
const MAX_PDF_DIM: i32 = 900;
const MAX_VIDEO_DIM: i32 = 720;
const MAX_PREVIEW_JPEG_BYTES: usize = 256 * 1024;
const VIEWER_DIM: i32 = 2048;
const PHOTO_BYTES: usize = 3 * 1024 * 1024;
const VIEWER_TEXT_BYTES: usize = 128 * 1024;

const QUERY_SIG: &str = "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;";
const OPEN_INPUT_SIG: &str = "(Landroid/net/Uri;)Ljava/io/InputStream;";
const OPEN_FD_SIG: &str = "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;";
const TAKE_PERSIST_SIG: &str = "(Landroid/net/Uri;I)V";
const RELEASE_PERSIST_SIG: &str = "(Landroid/net/Uri;I)V";

// Erase the Rust 2024 captures of the local JNI environment before awaiting.
type Started = std::pin::Pin<
    Box<
        dyn std::future::Future<Output = Result<activity::ActivityResult, activity::ActivityError>>
            + Send,
    >,
>;

/// Picks one or more files of `family` with the system document picker.
///
/// The picker is the explicit user action. When the system offers a
/// persistable read grant, `pick` takes read-only access so the selection can
/// be revalidated later; `disconnect` releases it.
pub async fn pick(family: String) -> Result<Vec<Item>, String> {
    let family = normalize_family(&family)?;
    let started = nsh::with_env(|env| -> nsh::jni::errors::Result<Option<Started>> {
        match build_pick_intent(env, &family) {
            Ok(intent) => {
                let future = activity::start_for_result(env, &intent);
                Ok(Some(Box::pin(future) as Started))
            }
            Err(_) => {
                clear(env);
                Ok(None)
            }
        }
    });
    let Some(started) = started.ok().flatten() else {
        return Err("The system file picker could not be opened.".to_string());
    };

    let result = started
        .await
        .map_err(|_| "The system file picker could not be opened.".to_string())?;
    if result.code == activity::RESULT_CANCELED {
        return Ok(Vec::new());
    }
    if result.code != activity::RESULT_OK {
        return Err("The system file picker did not return a selection.".to_string());
    }
    let Some(data) = result.data else {
        return Ok(Vec::new());
    };

    let outcome = nsh_core::prelude::blocking(move || {
        let Some(ctx) = android_context() else {
            return SelectionOutcome::Unreadable;
        };
        with_env_quiet(|env| collect_selection(env, ctx, data.as_obj(), &family, true))
            .unwrap_or(SelectionOutcome::Unreadable)
    })
    .await
    .map_err(|_| "worker")?;

    match outcome {
        SelectionOutcome::Items(items) => Ok(items),
        SelectionOutcome::NoData => Ok(Vec::new()),
        SelectionOutcome::TooMany => Err(format!(
            "Too many files were selected. Choose at most {MAX_PICK_ITEMS} at a time."
        )),
        SelectionOutcome::Unreadable => {
            Err("The selected files could not be read with the granted access.".to_string())
        }
    }
}

/// Revalidates every item against its provider. Revoked, missing or changed
/// rows are refreshed; rows that no longer pass validation are removed.
pub fn refresh(items: &[Item]) -> Vec<Item> {
    refresh_checked(items).unwrap_or_default()
}

// Only a successful scan may replace the saved manual selection. A revoked
// grant returns Ok(None), while a provider failure must not erase history.
pub fn refresh_checked(items: &[Item]) -> Option<Vec<Item>> {
    if items.is_empty() {
        return Some(Vec::new());
    }
    let ctx = android_context()?;
    with_env_quiet(|env| {
        let context = context_obj(ctx);
        let resolver = resolver_for(env, &context)?;
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            if item.id.is_empty() {
                continue;
            }
            let loaded = env.with_local_frame(24, |env| {
                load_item_for_uri_string(env, &context, &resolver, &item.id, &item.family)
            });
            match loaded {
                Ok(Some(item)) => out.push(item),
                Ok(None) => {}
                Err(_) => {
                    clear(env);
                    return None;
                }
            }
        }
        Some(out)
    })
    .flatten()
}

/// Releases persistable read access for the supplied items. Transient grants
/// end with the app process. No previews are cached on disk by this module.
pub fn disconnect(items: &[Item]) {
    if items.is_empty() {
        return;
    }
    let Some(ctx) = android_context() else {
        return;
    };
    with_env_quiet(|env| {
        let context = context_obj(ctx);
        let Some(resolver) = resolver_for(env, &context) else {
            return;
        };
        let mut seen: HashSet<&str> = HashSet::new();
        for item in items {
            if !seen.insert(item.id.as_str()) {
                continue;
            }
            let released = env.with_local_frame(16, |env| -> nsh::jni::errors::Result<()> {
                let Some((uri, _)) = parse_content_uri(env, &item.id) else {
                    return Ok(());
                };
                let result = env.call_method(
                    &resolver,
                    "releasePersistableUriPermission",
                    RELEASE_PERSIST_SIG,
                    &[
                        JValue::Object(&uri),
                        JValue::Int(FLAG_GRANT_READ_URI_PERMISSION),
                    ],
                );
                if result.is_err() {
                    clear(env);
                }
                Ok(())
            });
            if released.is_err() {
                clear(env);
            }
        }
    });
}

/// Returns a small card preview, or structured viewer data for a requested page.
/// Both paths check access and version before reading the provider.
pub fn preview(item: &Item, device: bool, page: Option<u32>) -> Option<String> {
    if device && !device::matches(item) {
        return None;
    }
    let ctx = android_context()?;
    with_env_quiet(|env| preview_inner(env, ctx, item, device, page)).flatten()
}

/// SAF grants can name providers outside MediaStore. Play these directly in
/// an activity-owned VideoView without copying the file or sharing its URI.
pub async fn play_selected(item: Item) -> bool {
    let valid = nsh_core::prelude::blocking(move || {
        let current = refresh(std::slice::from_ref(&item)).pop()?;
        (current == item && matches!(item.family.as_str(), "video" | "audio")).then_some(item.id)
    })
    .await;
    let Ok(Some(id)) = valid else { return false };
    nsh_core::prelude::run_on_main_thread(move || {
        with_env_quiet(|env| show_player(env, &id).is_ok_and(|shown| shown)).unwrap_or(false)
    })
    .await
    .unwrap_or(false)
}

fn show_player(env: &mut JNIEnv<'_>, id: &str) -> nsh::jni::errors::Result<bool> {
    let Some(activity) = nsh::presenting_activity(env)? else {
        return Ok(false);
    };
    let Some((uri, _)) = parse_content_uri(env, id) else {
        return Ok(false);
    };
    let ctx = JValue::Object(activity.as_obj());
    let theme = env
        .get_static_field(
            "android/R$style",
            "Theme_DeviceDefault_NoActionBar_Fullscreen",
            "I",
        )?
        .i()?;
    let dialog = env.new_object(
        "android/app/Dialog",
        "(Landroid/content/Context;I)V",
        &[ctx, JValue::Int(theme)],
    )?;
    let player = env.new_object(
        "android/widget/VideoView",
        "(Landroid/content/Context;)V",
        &[ctx],
    )?;
    let controls = env.new_object(
        "android/widget/MediaController",
        "(Landroid/content/Context;)V",
        &[ctx],
    )?;
    env.call_method(
        &player,
        "setMediaController",
        "(Landroid/widget/MediaController;)V",
        &[JValue::Object(&controls)],
    )?;
    env.call_method(
        &player,
        "setVideoURI",
        "(Landroid/net/Uri;)V",
        &[JValue::Object(&uri)],
    )?;
    // MATCH_PARENT in both axes, Gravity.CENTER keeps the aspect-fitted video centred.
    let layout = env.new_object(
        "android/widget/FrameLayout$LayoutParams",
        "(III)V",
        &[JValue::Int(-1), JValue::Int(-1), JValue::Int(17)],
    )?;
    env.call_method(
        &dialog,
        "setContentView",
        "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
        &[JValue::Object(&player), JValue::Object(&layout)],
    )?;
    env.call_method(&dialog, "show", "()V", &[])?;
    env.call_method(&player, "start", "()V", &[])?;
    Ok(true)
}

const STORAGE_PROVIDER: &str = "com.android.externalstorage.documents";

enum Location {
    Directory(String),
    // Only this provider knows the parent. Android can navigate from a child URI.
    Document(String),
}

fn locate(item: Item, device: bool) -> Option<Location> {
    if device {
        return device::parent_id(&item).map(Location::Directory);
    }
    if refresh(std::slice::from_ref(&item)).first() != Some(&item) {
        return None;
    }
    with_env_quiet(|env| {
        let (uri, authority) = parse_content_uri(env, &item.id)?;
        if authority == STORAGE_PROVIDER {
            let id = get_document_id(env, &uri)?;
            return crate::folder::document_parent(&id).map(Location::Directory);
        }
        Some(Location::Document(item.id))
    })
    .flatten()
}

fn launch_folder(location: &Location, picker: bool) -> Option<Started> {
    with_env_quiet(|env| {
        let uri = match location {
            Location::Document(raw) => parse_content_uri(env, raw)?.0,
            Location::Directory(id) => {
                let provider = env.new_string(STORAGE_PROVIDER).ok()?;
                let path = env.new_string(id).ok()?;
                env.call_static_method(
                    "android/provider/DocumentsContract",
                    "buildDocumentUri",
                    "(Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&provider), JValue::Object(&path)],
                )
                .ok()?
                .l()
                .ok()?
            }
        };
        let action = env
            .new_string(if picker {
                ACTION_OPEN_DOCUMENT
            } else {
                "android.intent.action.VIEW"
            })
            .ok()?;
        let intent = env
            .new_object(
                "android/content/Intent",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&action)],
            )
            .ok()?;
        if picker {
            let key = env.new_string("android.provider.extra.INITIAL_URI").ok()?;
            let mime = env.new_string("*/*").ok()?;
            env.call_method(
                &intent,
                "setType",
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&mime)],
            )
            .ok()?;
            env.call_method(
                &intent,
                "putExtra",
                "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;",
                &[JValue::Object(&key), JValue::Object(&uri)],
            )
            .ok()?;
        } else {
            let mime = env.new_string("vnd.android.document/directory").ok()?;
            env.call_method(
                &intent,
                "setDataAndType",
                "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&uri), JValue::Object(&mime)],
            )
            .ok()?;
        }
        Some(Box::pin(activity::start_for_result(env, &intent)) as Started)
    })
    .flatten()
}

/// Never grant a directory, persist a selection, or import the picker's result.
pub async fn open_folder(item: Item, device: bool) -> Result<(), String> {
    let location = nsh_core::prelude::blocking(move || locate(item, device))
        .await
        .map_err(|_| "worker")?
        .ok_or("unavailable")?;
    if matches!(location, Location::Directory(_)) {
        match launch_folder(&location, false).ok_or("folder")?.await {
            Ok(_) => return Ok(()),
            Err(activity::ActivityError::NotFound | activity::ActivityError::Failed(_)) => (),
            Err(_) => return Err("folder".into()),
        }
    }
    launch_folder(&location, true)
        .ok_or("folder")?
        .await
        .map(|_| ())
        .map_err(|_| "folder".into())
}

/// The user chooses the external viewer. Only this file receives a read grant.
pub async fn open_in_viewer(item: Item, device: bool) -> Result<(), String> {
    let started = nsh_core::prelude::blocking(move || {
        let valid = if device {
            device::matches(&item)
        } else {
            refresh(std::slice::from_ref(&item)).first() == Some(&item)
        };
        if !valid {
            return None;
        }
        with_env_quiet(|env| {
            let context = context_obj(android_context()?);
            let resolver = resolver_for(env, &context)?;
            let (uri, _) = parse_content_uri(env, &item.id)?;
            let mime = mime_type(env, &resolver, &uri)?;
            if !["audio/", "video/", "image/"]
                .iter()
                .any(|p| mime.starts_with(p))
                && !is_text_mime(&mime)
                && !mime.starts_with("application/vnd.openxmlformats-officedocument.")
                && !mime.starts_with("application/vnd.oasis.opendocument.")
                && !matches!(
                    mime.as_str(),
                    "application/pdf"
                        | "application/zip"
                        | "application/msword"
                        | "application/rtf"
                )
            {
                return None;
            }
            let action = env.new_string("android.intent.action.VIEW").ok()?;
            let intent = env
                .new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&action)],
                )
                .ok()?;
            let kind = env.new_string(mime).ok()?;
            env.call_method(
                &intent,
                "setDataAndType",
                "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&uri), JValue::Object(&kind)],
            )
            .ok()?;
            env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(FLAG_GRANT_READ_URI_PERMISSION)],
            )
            .ok()?;
            let chooser = env
                .call_static_method(
                    "android/content/Intent",
                    "createChooser",
                    "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                    &[JValue::Object(&intent), JValue::Object(&JObject::null())],
                )
                .ok()?
                .l()
                .ok()?;
            Some(Box::pin(activity::start_for_result(env, &chooser)) as Started)
        })
        .flatten()
    })
    .await
    .map_err(|_| "worker")?
    .ok_or("unavailable")?;
    started.await.map(|_| ()).map_err(|_| "viewer".into())
}

/// The app's `noBackupFilesDir`, where private indexes and drafts belong.
pub fn private_dir() -> Option<PathBuf> {
    let ctx = android_context()?;
    with_env_quiet(|env| {
        let context = context_obj(ctx);
        let file = match env.call_method(&context, "getNoBackupFilesDir", "()Ljava/io/File;", &[]) {
            Ok(value) => value.l().ok(),
            Err(_) => {
                clear(env);
                None
            }
        }?;
        if file.is_null() {
            return None;
        }
        string_call(env, &file, "getAbsolutePath")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    })
    .flatten()
}

/// The device's current IANA time zone id, or `"UTC"` when unavailable.
pub fn zone() -> String {
    with_env_quiet(|env| {
        let tz = match env.call_static_method(
            "java/util/TimeZone",
            "getDefault",
            "()Ljava/util/TimeZone;",
            &[],
        ) {
            Ok(value) => match value.l() {
                Ok(tz) => tz,
                Err(_) => return "UTC".to_string(),
            },
            Err(_) => return "UTC".to_string(),
        };
        if tz.is_null() {
            return "UTC".to_string();
        }
        match string_call(env, &tz, "getID") {
            Some(id)
                if !id.is_empty()
                    && id.len() <= 64
                    && !id.chars().any(|c| c.is_control() || c.is_whitespace()) =>
            {
                id
            }
            _ => "UTC".to_string(),
        }
    })
    .unwrap_or_else(|| "UTC".to_string())
}

fn normalize_family(family: &str) -> Result<String, String> {
    let family = family.trim().to_ascii_lowercase();
    match family.as_str() {
        "photo" | "video" | "audio" | "document" => Ok(family),
        _ => Err("Unsupported file family.".to_string()),
    }
}

fn family_mime(family: &str) -> &'static str {
    match family {
        "photo" => "image/*",
        "video" => "video/*",
        "audio" => "audio/*",
        _ => "*/*",
    }
}

fn build_pick_intent<'local>(
    env: &mut JNIEnv<'local>,
    family: &str,
) -> nsh::jni::errors::Result<JObject<'local>> {
    let action = env.new_string(ACTION_OPEN_DOCUMENT)?;
    let intent = env.new_object(
        "android/content/Intent",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&action)],
    )?;
    let category = env.new_string(CATEGORY_OPENABLE)?;
    env.call_method(
        &intent,
        "addCategory",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&category)],
    )?;
    let mime = env.new_string(family_mime(family))?;
    env.call_method(
        &intent,
        "setType",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&mime)],
    )?;
    env.call_method(
        &intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(FLAG_GRANT_READ_URI_PERMISSION)],
    )?;
    let key = env.new_string(EXTRA_ALLOW_MULTIPLE)?;
    env.call_method(
        &intent,
        "putExtra",
        "(Ljava/lang/String;Z)Landroid/content/Intent;",
        &[JValue::Object(&key), JValue::Bool(1)],
    )?;
    Ok(intent)
}

enum SelectionOutcome {
    Items(Vec<Item>),
    NoData,
    TooMany,
    Unreadable,
}

fn collect_selection(
    env: &mut JNIEnv<'_>,
    ctx: ndk_context::AndroidContext,
    intent: &JObject<'_>,
    family: &str,
    persist: bool,
) -> SelectionOutcome {
    match collect_selection_inner(env, ctx, intent, family, persist) {
        Ok(outcome) => outcome,
        Err(_) => {
            clear(env);
            SelectionOutcome::Unreadable
        }
    }
}

fn collect_selection_inner(
    env: &mut JNIEnv<'_>,
    ctx: ndk_context::AndroidContext,
    intent: &JObject<'_>,
    family: &str,
    persist: bool,
) -> nsh::jni::errors::Result<SelectionOutcome> {
    let flags = env.call_method(intent, "getFlags", "()I", &[])?.i()?;
    let can_persist = persist
        && (flags & FLAG_GRANT_READ_URI_PERMISSION) != 0
        && (flags & FLAG_GRANT_PERSISTABLE_URI_PERMISSION) != 0;

    let clip = env
        .call_method(intent, "getClipData", "()Landroid/content/ClipData;", &[])?
        .l()?;
    let data = env
        .call_method(intent, "getData", "()Landroid/net/Uri;", &[])?
        .l()?;

    let mut raw_uris: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    if !clip.is_null() {
        let count = env.call_method(&clip, "getItemCount", "()I", &[])?.i()?;
        if count > MAX_PICK_ITEMS as i32 {
            return Ok(SelectionOutcome::TooMany);
        }
        for index in 0..count.max(0) {
            let uri =
                env.with_local_frame(12, |env| -> nsh::jni::errors::Result<Option<String>> {
                    let item = env
                        .call_method(
                            &clip,
                            "getItemAt",
                            "(I)Landroid/content/ClipData$Item;",
                            &[JValue::Int(index)],
                        )?
                        .l()?;
                    if item.is_null() {
                        return Ok(None);
                    }
                    let uri = env
                        .call_method(&item, "getUri", "()Landroid/net/Uri;", &[])?
                        .l()?;
                    if uri.is_null() {
                        return Ok(None);
                    }
                    Ok(string_call(env, &uri, "toString"))
                })?;
            if let Some(uri) = uri
                && seen.insert(uri.clone())
            {
                raw_uris.push(uri);
            }
        }
    }

    if !data.is_null()
        && let Some(uri) = string_call(env, &data, "toString")
        && seen.insert(uri.clone())
    {
        raw_uris.push(uri);
    }

    if raw_uris.len() > MAX_PICK_ITEMS {
        return Ok(SelectionOutcome::TooMany);
    }
    if raw_uris.is_empty() {
        return Ok(SelectionOutcome::NoData);
    }

    let context = context_obj(ctx);
    let Some(resolver) = resolver_for(env, &context) else {
        return Ok(SelectionOutcome::Unreadable);
    };

    let mut items = Vec::with_capacity(raw_uris.len());
    for raw in &raw_uris {
        let loaded = env.with_local_frame(24, |env| {
            load_item_for_uri_string(env, &context, &resolver, raw, family)
        });
        match loaded {
            Ok(Some(item)) => items.push(item),
            Ok(None) => {
                clear(env);
                return Ok(SelectionOutcome::Unreadable);
            }
            Err(_) => {
                clear(env);
                return Ok(SelectionOutcome::Unreadable);
            }
        }
    }

    if can_persist {
        for raw in &raw_uris {
            let taken = env.with_local_frame(16, |env| -> nsh::jni::errors::Result<()> {
                let Some((uri, _)) = parse_content_uri(env, raw) else {
                    return Ok(());
                };
                let result = env.call_method(
                    &resolver,
                    "takePersistableUriPermission",
                    TAKE_PERSIST_SIG,
                    &[
                        JValue::Object(&uri),
                        JValue::Int(FLAG_GRANT_READ_URI_PERMISSION),
                    ],
                );
                if result.is_err() {
                    clear(env);
                }
                Ok(())
            });
            if taken.is_err() {
                clear(env);
            }
        }
    }

    Ok(SelectionOutcome::Items(items))
}

fn load_item_for_uri_string(
    env: &mut JNIEnv<'_>,
    context: &JObject<'_>,
    resolver: &JObject<'_>,
    raw: &str,
    family: &str,
) -> nsh::jni::errors::Result<Option<Item>> {
    let Some((uri, authority)) = parse_content_uri(env, raw) else {
        return Ok(None);
    };
    let pid = env
        .call_static_method("android/os/Process", "myPid", "()I", &[])?
        .i()?;
    let uid = env
        .call_static_method("android/os/Process", "myUid", "()I", &[])?
        .i()?;
    let permitted = env
        .call_method(
            context,
            "checkUriPermission",
            "(Landroid/net/Uri;III)I",
            &[
                JValue::Object(&uri),
                JValue::Int(pid),
                JValue::Int(uid),
                JValue::Int(FLAG_GRANT_READ_URI_PERMISSION),
            ],
        )?
        .i()?;
    if permitted != PERMISSION_GRANTED {
        return Ok(None);
    }

    let Some((raw_name, raw_size)) = query_openable(env, resolver, &uri)? else {
        return Ok(None);
    };
    let doc = match query_document(env, resolver, &uri) {
        Ok(doc) => doc,
        Err(_) => {
            clear(env);
            DocInfo::default()
        }
    };
    let doc_id = doc
        .document_id
        .filter(|id| !id.is_empty())
        .or_else(|| get_document_id(env, &uri));

    let name = clean_name(raw_name.as_deref());
    let size = raw_size.filter(|&size| size >= 0).map(|size| size as u64);
    let modified_ms = doc.last_modified.filter(|&ms| ms > 0 && ms <= MAX_DATE_MS);

    let identity = doc_id.as_deref().unwrap_or(raw);
    let version = version_for(&authority, identity, size, modified_ms);
    let parent = doc_id.as_deref().and_then(parent_of);
    let album_id = album_id_for(&authority, parent);
    let album = album_label(&authority, parent);

    let mime = mime_type(env, resolver, &uri).unwrap_or_default();
    let family = match mime.split('/').next() {
        Some("image") => "photo",
        Some("video") => "video",
        Some("audio") => "audio",
        _ => family,
    };
    Ok(Some(Item {
        id: raw.to_string(),
        version,
        name,
        family: family.to_string(),
        album_id,
        album,
        size,
        taken_ms: None,
        modified_ms,
        added_ms: None,
        capability: Capability::ViewOnly,
        protected: false,
    }))
}

#[derive(Default)]
struct DocInfo {
    last_modified: Option<i64>,
    document_id: Option<String>,
}

fn query_openable(
    env: &mut JNIEnv<'_>,
    resolver: &JObject<'_>,
    uri: &JObject<'_>,
) -> nsh::jni::errors::Result<Option<(Option<String>, Option<i64>)>> {
    let projection = string_array(env, &["_display_name", "_size"])?;
    let null = JObject::null();
    let cursor = env
        .call_method(
            resolver,
            "query",
            QUERY_SIG,
            &[
                JValue::Object(uri),
                JValue::Object(&projection),
                JValue::Object(&null),
                JValue::Object(&null),
                JValue::Object(&null),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Err(nsh::jni::errors::Error::NullPtr("openable cursor"));
    }

    let read = (|| -> nsh::jni::errors::Result<Option<(Option<String>, Option<i64>)>> {
        let moved = env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()?;
        if !moved {
            return Ok(None);
        }
        let name_col = column_index(env, &cursor, "_display_name")?;
        let size_col = column_index(env, &cursor, "_size")?;
        let name = if name_col >= 0 && !cursor_is_null(env, &cursor, name_col)? {
            cursor_string(env, &cursor, name_col)?
        } else {
            None
        };
        let size = if size_col >= 0 && !cursor_is_null(env, &cursor, size_col)? {
            Some(
                env.call_method(&cursor, "getLong", "(I)J", &[JValue::Int(size_col)])?
                    .j()?,
            )
        } else {
            None
        };
        Ok(Some((name, size)))
    })();

    if read.is_err() {
        clear(env);
    }
    if env.call_method(&cursor, "close", "()V", &[]).is_err() {
        clear(env);
    }
    read
}

fn query_document(
    env: &mut JNIEnv<'_>,
    resolver: &JObject<'_>,
    uri: &JObject<'_>,
) -> nsh::jni::errors::Result<DocInfo> {
    let projection = string_array(env, &["last_modified", "document_id"])?;
    let null = JObject::null();
    let cursor = env
        .call_method(
            resolver,
            "query",
            QUERY_SIG,
            &[
                JValue::Object(uri),
                JValue::Object(&projection),
                JValue::Object(&null),
                JValue::Object(&null),
                JValue::Object(&null),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(DocInfo::default());
    }

    let read = (|| -> nsh::jni::errors::Result<DocInfo> {
        let moved = env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()?;
        if !moved {
            return Ok(DocInfo::default());
        }
        let modified_col = column_index(env, &cursor, "last_modified")?;
        let id_col = column_index(env, &cursor, "document_id")?;
        let last_modified = if modified_col >= 0 && !cursor_is_null(env, &cursor, modified_col)? {
            Some(
                env.call_method(&cursor, "getLong", "(I)J", &[JValue::Int(modified_col)])?
                    .j()?,
            )
        } else {
            None
        };
        let document_id = if id_col >= 0 && !cursor_is_null(env, &cursor, id_col)? {
            cursor_string(env, &cursor, id_col)?
        } else {
            None
        };
        Ok(DocInfo {
            last_modified,
            document_id,
        })
    })();

    if read.is_err() {
        clear(env);
    }
    if env.call_method(&cursor, "close", "()V", &[]).is_err() {
        clear(env);
    }
    read
}

fn column_index(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    name: &str,
) -> nsh::jni::errors::Result<i32> {
    let name = env.new_string(name)?;
    env.call_method(
        cursor,
        "getColumnIndex",
        "(Ljava/lang/String;)I",
        &[JValue::Object(&name)],
    )?
    .i()
}

fn cursor_is_null(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    column: i32,
) -> nsh::jni::errors::Result<bool> {
    env.call_method(cursor, "isNull", "(I)Z", &[JValue::Int(column)])?
        .z()
}

fn cursor_string(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    column: i32,
) -> nsh::jni::errors::Result<Option<String>> {
    let value = env
        .call_method(
            cursor,
            "getString",
            "(I)Ljava/lang/String;",
            &[JValue::Int(column)],
        )?
        .l()?;
    if value.is_null() {
        return Ok(None);
    }
    let value: JString = value.into();
    Ok(Some(String::from(env.get_string(&value)?)))
}

fn get_document_id(env: &mut JNIEnv<'_>, uri: &JObject<'_>) -> Option<String> {
    match env.call_static_method(
        "android/provider/DocumentsContract",
        "getDocumentId",
        "(Landroid/net/Uri;)Ljava/lang/String;",
        &[JValue::Object(uri)],
    ) {
        Ok(value) => match value.l() {
            Ok(value) if !value.is_null() => {
                let value: JString = value.into();
                match env.get_string(&value) {
                    Ok(id) => {
                        let id = String::from(id);
                        (!id.is_empty()).then_some(id)
                    }
                    Err(_) => {
                        clear(env);
                        None
                    }
                }
            }
            _ => None,
        },
        Err(_) => {
            clear(env);
            None
        }
    }
}

fn string_array<'local>(
    env: &mut JNIEnv<'local>,
    items: &[&str],
) -> nsh::jni::errors::Result<JObjectArray<'local>> {
    let array = env.new_object_array(items.len() as i32, "java/lang/String", JObject::null())?;
    for (index, item) in items.iter().enumerate() {
        let value = env.new_string(item)?;
        env.set_object_array_element(&array, index as i32, &value)?;
    }
    Ok(array)
}

fn parse_content_uri<'local>(
    env: &mut JNIEnv<'local>,
    raw: &str,
) -> Option<(JObject<'local>, String)> {
    if raw.is_empty() || raw.len() > MAX_URI_CHARS || !raw.starts_with("content://") {
        return None;
    }
    let input = match env.new_string(raw) {
        Ok(value) => value,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let uri = match env.call_static_method(
        "android/net/Uri",
        "parse",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[JValue::Object(&input)],
    ) {
        Ok(value) => match value.l() {
            Ok(uri) => uri,
            Err(_) => {
                clear(env);
                return None;
            }
        },
        Err(_) => {
            clear(env);
            return None;
        }
    };
    if uri.is_null() {
        return None;
    }
    let scheme = string_call(env, &uri, "getScheme")?;
    if !scheme.eq_ignore_ascii_case("content") {
        return None;
    }
    let authority = string_call(env, &uri, "getAuthority")?;
    if authority.is_empty()
        || authority.len() > 200
        || authority
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some((uri, authority))
}

fn resolver_for<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject<'local>,
) -> Option<JObject<'local>> {
    match env.call_method(
        context,
        "getContentResolver",
        "()Landroid/content/ContentResolver;",
        &[],
    ) {
        Ok(value) => match value.l() {
            Ok(resolver) if !resolver.is_null() => Some(resolver),
            _ => {
                clear(env);
                None
            }
        },
        Err(_) => {
            clear(env);
            None
        }
    }
}

fn string_call(env: &mut JNIEnv<'_>, obj: &JObject<'_>, method: &str) -> Option<String> {
    let value = match env.call_method(obj, method, "()Ljava/lang/String;", &[]) {
        Ok(value) => value,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let value = match value.l() {
        Ok(value) if !value.is_null() => value,
        Ok(_) => return None,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let value: JString = value.into();
    match env.get_string(&value) {
        Ok(text) => Some(String::from(text)),
        Err(_) => {
            clear(env);
            None
        }
    }
}

fn mime_type(env: &mut JNIEnv<'_>, resolver: &JObject<'_>, uri: &JObject<'_>) -> Option<String> {
    let value = match env.call_method(
        resolver,
        "getType",
        "(Landroid/net/Uri;)Ljava/lang/String;",
        &[JValue::Object(uri)],
    ) {
        Ok(value) => value,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let value = match value.l() {
        Ok(value) if !value.is_null() => value,
        _ => return None,
    };
    let value: JString = value.into();
    match env.get_string(&value) {
        Ok(text) => {
            let text = String::from(text).trim().to_ascii_lowercase();
            (!text.is_empty()).then_some(text)
        }
        Err(_) => {
            clear(env);
            None
        }
    }
}

fn open_input<'local>(
    env: &mut JNIEnv<'local>,
    resolver: &JObject<'local>,
    uri: &JObject<'local>,
) -> Option<JObject<'local>> {
    match env.call_method(
        resolver,
        "openInputStream",
        OPEN_INPUT_SIG,
        &[JValue::Object(uri)],
    ) {
        Ok(value) => match value.l() {
            Ok(stream) if !stream.is_null() => Some(stream),
            _ => {
                clear(env);
                None
            }
        },
        Err(_) => {
            clear(env);
            None
        }
    }
}

fn preview_inner<'local>(
    env: &mut JNIEnv<'local>,
    ctx: ndk_context::AndroidContext,
    item: &Item,
    device: bool,
    page: Option<u32>,
) -> Option<String> {
    let context = context_obj(ctx);
    let resolver = resolver_for(env, &context)?;

    // Revalidate access and version so a revoked or changed item is never
    // previewed from stale metadata.
    if !device {
        let current = env
            .with_local_frame(24, |env| {
                load_item_for_uri_string(env, &context, &resolver, &item.id, &item.family)
            })
            .ok()
            .flatten()?;
        if current.version != item.version {
            return None;
        }
    }

    let (uri, _) = parse_content_uri(env, &item.id)?;
    let mime = mime_type(env, &resolver, &uri);
    let kind = classify_preview(item, mime.as_deref());
    if let Some(page) = page {
        // The active card and full-screen viewer share the high-quality path.
        let (kind, data, pages, truncated) = match kind {
            PreviewKind::Image => (
                "image",
                preview_image(env, &resolver, &uri, item, true)?,
                1,
                false,
            ),
            PreviewKind::Pdf => {
                let (data, count) = preview_pdf(env, &resolver, &uri, Some(page))?;
                ("pdf", data, count, false)
            }
            PreviewKind::Text => {
                let (text, truncated) = preview_text(env, &resolver, &uri, true)?;
                ("text", text, 1, truncated)
            }
            PreviewKind::Video | PreviewKind::Audio => {
                let kind = if matches!(kind, PreviewKind::Video) {
                    "video"
                } else {
                    "audio"
                };
                (
                    kind,
                    if device {
                        item.id.clone()
                    } else {
                        String::new()
                    },
                    1,
                    false,
                )
            }
            PreviewKind::None => return None,
        };
        return Some(
            serde_json::json!({
                "kind":kind,"data":data,"pages":pages,"truncated":truncated
            })
            .to_string(),
        );
    }
    if device && matches!(kind, PreviewKind::Image | PreviewKind::Video) {
        // Let MediaStore subsample large camera originals and reuse its thumbnails.
        let result = media_thumbnail(env, &resolver, &uri);
        clear(env);
        if let Ok(Some(data)) = result {
            return Some(data);
        }
    }
    match kind {
        PreviewKind::Image => preview_image(env, &resolver, &uri, item, false),
        PreviewKind::Pdf => preview_pdf(env, &resolver, &uri, None).map(|v| v.0),
        PreviewKind::Text => preview_text(env, &resolver, &uri, false).map(|v| v.0),
        PreviewKind::Video => preview_video(env, &context, &resolver, &uri),
        PreviewKind::None | PreviewKind::Audio => None,
    }
}

fn media_thumbnail(
    env: &mut JNIEnv<'_>,
    resolver: &JObject<'_>,
    uri: &JObject<'_>,
) -> nsh::jni::errors::Result<Option<String>> {
    if env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
        .i()?
        < 29
    {
        return Ok(None);
    }
    let size = env.new_object(
        "android/util/Size",
        "(II)V",
        &[JValue::Int(MAX_IMAGE_DIM), JValue::Int(MAX_IMAGE_DIM)],
    )?;
    let bitmap=env.call_method(resolver,"loadThumbnail",
        "(Landroid/net/Uri;Landroid/util/Size;Landroid/os/CancellationSignal;)Landroid/graphics/Bitmap;",
        &[JValue::Object(uri),JValue::Object(&size),JValue::Object(&JObject::null())])?.l()?;
    if bitmap.is_null() {
        return Ok(None);
    }
    let preview = bitmap_to_data_uri(env, &bitmap);
    recycle_quiet(env, &bitmap);
    Ok(preview)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewKind {
    Image,
    Pdf,
    Text,
    Video,
    Audio,
    None,
}

fn classify_preview(item: &Item, mime: Option<&str>) -> PreviewKind {
    if let Some(mime) = mime {
        if mime.starts_with("image/") {
            return PreviewKind::Image;
        }
        if mime == "application/pdf" {
            return PreviewKind::Pdf;
        }
        if mime.starts_with("video/") {
            return PreviewKind::Video;
        }
        if mime.starts_with("audio/") {
            return PreviewKind::Audio;
        }
        if is_text_mime(mime) {
            return PreviewKind::Text;
        }
    }
    let ext = item
        .name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some("jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "heic" | "heif" | "avif") => {
            PreviewKind::Image
        }
        Some("pdf") => PreviewKind::Pdf,
        Some(
            "txt" | "md" | "markdown" | "csv" | "tsv" | "json" | "xml" | "yaml" | "yml" | "log"
            | "ini" | "toml" | "conf" | "sql",
        ) => PreviewKind::Text,
        Some("mp4" | "mkv" | "webm" | "mov" | "m4v" | "3gp") => PreviewKind::Video,
        _ if item.family == "photo" => PreviewKind::Image,
        _ if item.family == "video" => PreviewKind::Video,
        _ if item.family == "audio" => PreviewKind::Audio,
        _ => PreviewKind::None,
    }
}

fn is_text_mime(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/json"
                | "application/ld+json"
                | "application/xml"
                | "application/xhtml+xml"
                | "application/javascript"
                | "application/x-javascript"
                | "application/x-yaml"
                | "application/yaml"
                | "application/x-toml"
                | "application/toml"
                | "application/csv"
                | "application/sql"
                | "application/x-ndjson"
        )
}

fn preview_text<'local>(
    env: &mut JNIEnv<'local>,
    resolver: &JObject<'local>,
    uri: &JObject<'local>,
    viewer: bool,
) -> Option<(String, bool)> {
    let stream = open_input(env, resolver, uri)?;
    let limit = if viewer {
        VIEWER_TEXT_BYTES
    } else {
        MAX_TEXT_BYTES
    };
    let read = read_stream(env, &stream, limit + 1, true);
    if read.is_err() {
        clear(env);
    }
    close_quiet(env, &stream);
    let raw = read.ok()??;
    let truncated = raw.len() > limit;
    let mut bytes = &raw[..raw.len().min(limit)];
    if truncated
        && let Err(error) = std::str::from_utf8(bytes)
        && error.error_len().is_none()
    {
        bytes = &bytes[..error.valid_up_to()];
    }
    if bytes.iter().take(4096).any(|&byte| byte == 0) {
        return None;
    }

    let decoded = String::from_utf8_lossy(bytes);
    let total = decoded.chars().count().max(1);
    let bad = decoded.chars().filter(|&c| c == '\u{FFFD}').count();
    if bad > 32 && bad * 8 > total {
        return None;
    }

    let mut clean = String::with_capacity(decoded.len().min(MAX_TEXT_CHARS * 4));
    for ch in decoded.chars() {
        if ch == '\n' || ch == '\r' || ch == '\t' || !ch.is_control() {
            clean.push(ch);
        } else {
            clean.push(' ');
        }
    }
    if viewer {
        return Some((clean, truncated));
    }
    let mut chars = clean.chars();
    let prefix: String = chars.by_ref().take(MAX_TEXT_CHARS).collect();
    let more = chars.next().is_some() || truncated;
    let dots = if more { "..." } else { "" };
    Some((format!("Фрагмент текста\n{prefix}{dots}"), more))
}

fn read_stream(
    env: &mut JNIEnv<'_>,
    stream: &JObject<'_>,
    limit: usize,
    allow_truncate: bool,
) -> nsh::jni::errors::Result<Option<Vec<u8>>> {
    const CHUNK: usize = 16 * 1024;
    let chunk = CHUNK.min(limit.max(1));
    let array = env.new_byte_array(chunk as i32)?;
    let mut buffer = vec![0i8; chunk];
    let mut out = Vec::new();
    let mut zero_reads = 0u32;
    loop {
        let n = env
            .call_method(stream, "read", "([B)I", &[JValue::Object(&array)])?
            .i()?;
        if n < 0 {
            return Ok(Some(out));
        }
        if n == 0 {
            zero_reads += 1;
            if zero_reads > 16 {
                return Ok(Some(out));
            }
            continue;
        }
        zero_reads = 0;
        let n = (n as usize).min(chunk);
        env.get_byte_array_region(&array, 0, &mut buffer[..n])?;
        if out.len() + n > limit {
            if !allow_truncate {
                return Ok(None);
            }
            let room = limit - out.len();
            out.extend(buffer[..room].iter().map(|&byte| byte as u8));
            return Ok(Some(out));
        }
        out.extend(buffer[..n].iter().map(|&byte| byte as u8));
        if out.len() >= limit && allow_truncate {
            return Ok(Some(out));
        }
    }
}

fn preview_image<'local>(
    env: &mut JNIEnv<'local>,
    resolver: &JObject<'local>,
    uri: &JObject<'local>,
    item: &Item,
    viewer: bool,
) -> Option<String> {
    if item
        .size
        .is_some_and(|size| size > MAX_IMAGE_INPUT_BYTES as u64)
    {
        return None;
    }
    let stream = open_input(env, resolver, uri)?;
    let read = read_stream(env, &stream, MAX_IMAGE_INPUT_BYTES, false);
    if read.is_err() {
        clear(env);
    }
    close_quiet(env, &stream);
    let bytes = read.ok()??;
    if bytes.is_empty() {
        return None;
    }
    let array = match env.byte_array_from_slice(&bytes) {
        Ok(array) => array,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let (width, height) = bitmap_bounds(env, &array)?;
    // Bypass recompression for normal, upright photos. Check the real bounds
    // first so that a small compressed file cannot force a huge WebView decode.
    let mime = match bytes.as_slice() {
        [0xff, 0xd8, 0xff, ..] => Some("jpeg"),
        [137, 80, 78, 71, 13, 10, 26, 10, ..] => Some("png"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        _ => None,
    };
    if viewer
        && bytes.len() <= PHOTO_BYTES
        && width.max(height) <= 6144
        && i64::from(width) * i64::from(height) <= 13_000_000
        && let Some(mime) = mime
        && exif_orientation(env, &array).unwrap_or(1) <= 1
    {
        return Some(format!(
            "data:image/{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        ));
    }
    drop(bytes);
    let bitmap = decode_scaled_bitmap(
        env,
        &array,
        width,
        height,
        if viewer { 4096 } else { MAX_IMAGE_DIM },
    )?;
    let data = encode_bitmap(env, &bitmap, viewer);
    recycle_quiet(env, &bitmap);
    data
}

fn bitmap_bounds(env: &mut JNIEnv<'_>, bytes: &JByteArray<'_>) -> Option<(i32, i32)> {
    let length = env.get_array_length(bytes).ok()?;
    if length <= 0 {
        return None;
    }
    let options = env
        .new_object("android/graphics/BitmapFactory$Options", "()V", &[])
        .ok()?;
    env.set_field(&options, "inJustDecodeBounds", "Z", JValue::Bool(1))
        .ok()?;
    let bounds = env
        .call_static_method(
            "android/graphics/BitmapFactory",
            "decodeByteArray",
            "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
            &[
                JValue::Object(bytes),
                JValue::Int(0),
                JValue::Int(length),
                JValue::Object(&options),
            ],
        )
        .ok()?
        .l()
        .ok()?;
    if !bounds.is_null() {
        recycle_quiet(env, &bounds);
    }
    let width = env.get_field(&options, "outWidth", "I").ok()?.i().ok()?;
    let height = env.get_field(&options, "outHeight", "I").ok()?.i().ok()?;
    if width <= 0 || height <= 0 {
        return None;
    }

    Some((width, height))
}

fn decode_scaled_bitmap<'local>(
    env: &mut JNIEnv<'local>,
    bytes: &JByteArray<'local>,
    width: i32,
    height: i32,
    limit: i32,
) -> Option<JObject<'local>> {
    let length = env.get_array_length(bytes).ok()?;
    let max_side = width.max(height);
    let mut sample = 1i32;
    while max_side / sample > limit
        || i64::from(width / sample) * i64::from(height / sample) > 8_000_000
    {
        let next = sample.saturating_mul(2);
        if next <= sample || next > (1 << 30) {
            sample = 1 << 30;
            break;
        }
        sample = next;
    }

    let options = env
        .new_object("android/graphics/BitmapFactory$Options", "()V", &[])
        .ok()?;
    env.set_field(&options, "inSampleSize", "I", JValue::Int(sample))
        .ok()?;
    let config = env
        .get_static_field(
            "android/graphics/Bitmap$Config",
            "ARGB_8888",
            "Landroid/graphics/Bitmap$Config;",
        )
        .ok()?
        .l()
        .ok()?;
    env.set_field(
        &options,
        "inPreferredConfig",
        "Landroid/graphics/Bitmap$Config;",
        JValue::Object(&config),
    )
    .ok()?;
    let bitmap = env
        .call_static_method(
            "android/graphics/BitmapFactory",
            "decodeByteArray",
            "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
            &[
                JValue::Object(bytes),
                JValue::Int(0),
                JValue::Int(length),
                JValue::Object(&options),
            ],
        )
        .ok()?
        .l()
        .ok()?;
    if bitmap.is_null() {
        return None;
    }

    let orientation = exif_orientation(env, bytes).unwrap_or(1);
    if (2..=8).contains(&orientation) {
        match orient_bitmap(env, &bitmap, orientation) {
            Ok(Some(oriented)) => {
                if oriented.as_raw() != bitmap.as_raw() {
                    recycle_quiet(env, &bitmap);
                    return Some(oriented);
                }
            }
            Ok(None) => {}
            Err(_) => clear(env),
        }
    }
    Some(bitmap)
}

fn exif_orientation(env: &mut JNIEnv<'_>, bytes: &JByteArray<'_>) -> Option<i32> {
    let input = match env.new_object(
        "java/io/ByteArrayInputStream",
        "([B)V",
        &[JValue::Object(bytes)],
    ) {
        Ok(input) => input,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let exif = match env.new_object(
        "android/media/ExifInterface",
        "(Ljava/io/InputStream;)V",
        &[JValue::Object(&input)],
    ) {
        Ok(exif) => exif,
        Err(_) => {
            clear(env);
            close_quiet(env, &input);
            return None;
        }
    };
    let tag = match env.new_string("Orientation") {
        Ok(tag) => tag,
        Err(_) => {
            clear(env);
            close_quiet(env, &input);
            return None;
        }
    };
    let value = match env.call_method(
        &exif,
        "getAttributeInt",
        "(Ljava/lang/String;I)I",
        &[JValue::Object(&tag), JValue::Int(1)],
    ) {
        Ok(value) => value.i().ok(),
        Err(_) => {
            clear(env);
            None
        }
    };
    close_quiet(env, &input);
    value
}

fn orient_bitmap<'local>(
    env: &mut JNIEnv<'local>,
    bitmap: &JObject<'local>,
    orientation: i32,
) -> nsh::jni::errors::Result<Option<JObject<'local>>> {
    let width = env.call_method(bitmap, "getWidth", "()I", &[])?.i()?;
    let height = env.call_method(bitmap, "getHeight", "()I", &[])?.i()?;
    if width <= 0 || height <= 0 {
        return Ok(None);
    }
    let matrix = env.new_object("android/graphics/Matrix", "()V", &[])?;
    match orientation {
        2 => {
            scale_matrix(env, &matrix, -1.0, 1.0)?;
            translate_matrix(env, &matrix, width as f32, 0.0)?;
        }
        3 => {
            rotate_matrix(env, &matrix, 180.0)?;
            translate_matrix(env, &matrix, width as f32, height as f32)?;
        }
        4 => {
            scale_matrix(env, &matrix, 1.0, -1.0)?;
            translate_matrix(env, &matrix, 0.0, height as f32)?;
        }
        5 => {
            rotate_matrix(env, &matrix, 90.0)?;
            scale_matrix(env, &matrix, -1.0, 1.0)?;
        }
        6 => {
            rotate_matrix(env, &matrix, 90.0)?;
            translate_matrix(env, &matrix, height as f32, 0.0)?;
        }
        7 => {
            rotate_matrix(env, &matrix, 270.0)?;
            scale_matrix(env, &matrix, -1.0, 1.0)?;
            translate_matrix(env, &matrix, height as f32, width as f32)?;
        }
        8 => {
            rotate_matrix(env, &matrix, 270.0)?;
            translate_matrix(env, &matrix, 0.0, width as f32)?;
        }
        _ => return Ok(None),
    }
    let result = env
        .call_static_method(
            "android/graphics/Bitmap",
            "createBitmap",
            "(Landroid/graphics/Bitmap;IIIILandroid/graphics/Matrix;Z)Landroid/graphics/Bitmap;",
            &[
                JValue::Object(bitmap),
                JValue::Int(0),
                JValue::Int(0),
                JValue::Int(width),
                JValue::Int(height),
                JValue::Object(&matrix),
                JValue::Bool(1),
            ],
        )?
        .l()?;
    if result.is_null() {
        Ok(None)
    } else {
        Ok(Some(result))
    }
}

fn rotate_matrix(
    env: &mut JNIEnv<'_>,
    matrix: &JObject<'_>,
    degrees: f32,
) -> nsh::jni::errors::Result<()> {
    env.call_method(
        matrix,
        "postRotate",
        "(F)Landroid/graphics/Matrix;",
        &[JValue::Float(degrees)],
    )?;
    Ok(())
}

fn scale_matrix(
    env: &mut JNIEnv<'_>,
    matrix: &JObject<'_>,
    x: f32,
    y: f32,
) -> nsh::jni::errors::Result<()> {
    env.call_method(
        matrix,
        "postScale",
        "(FF)Landroid/graphics/Matrix;",
        &[JValue::Float(x), JValue::Float(y)],
    )?;
    Ok(())
}

fn translate_matrix(
    env: &mut JNIEnv<'_>,
    matrix: &JObject<'_>,
    x: f32,
    y: f32,
) -> nsh::jni::errors::Result<()> {
    env.call_method(
        matrix,
        "postTranslate",
        "(FF)Landroid/graphics/Matrix;",
        &[JValue::Float(x), JValue::Float(y)],
    )?;
    Ok(())
}

fn preview_pdf(
    env: &mut JNIEnv<'_>,
    resolver: &JObject<'_>,
    uri: &JObject<'_>,
    page: Option<u32>,
) -> Option<(String, i32)> {
    let mode = match env.new_string("r") {
        Ok(mode) => mode,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let fd = match env.call_method(
        resolver,
        "openFileDescriptor",
        OPEN_FD_SIG,
        &[JValue::Object(uri), JValue::Object(&mode)],
    ) {
        Ok(value) => match value.l() {
            Ok(fd) if !fd.is_null() => fd,
            _ => {
                clear(env);
                return None;
            }
        },
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let bitmap = render_pdf(env, &fd, page);
    close_quiet(env, &fd);
    let (bitmap, count) = bitmap?;
    let data = encode_bitmap(env, &bitmap, page.is_some());
    recycle_quiet(env, &bitmap);
    Some((data?, count))
}

fn render_pdf<'local>(
    env: &mut JNIEnv<'local>,
    fd: &JObject<'local>,
    page: Option<u32>,
) -> Option<(JObject<'local>, i32)> {
    let renderer = match env.new_object(
        "android/graphics/pdf/PdfRenderer",
        "(Landroid/os/ParcelFileDescriptor;)V",
        &[JValue::Object(fd)],
    ) {
        Ok(renderer) => renderer,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let rendered = match render_pdf_page(env, &renderer, page) {
        Ok(bitmap) => bitmap,
        Err(_) => {
            clear(env);
            None
        }
    };
    close_quiet(env, &renderer);
    rendered
}

fn render_pdf_page<'local>(
    env: &mut JNIEnv<'local>,
    renderer: &JObject<'local>,
    index: Option<u32>,
) -> nsh::jni::errors::Result<Option<(JObject<'local>, i32)>> {
    let count = env.call_method(renderer, "getPageCount", "()I", &[])?.i()?;
    if count <= 0 || index.unwrap_or(0) >= count as u32 {
        return Ok(None);
    }
    let page = env
        .call_method(
            renderer,
            "openPage",
            "(I)Landroid/graphics/pdf/PdfRenderer$Page;",
            &[JValue::Int(index.unwrap_or(0) as i32)],
        )?
        .l()?;
    if page.is_null() {
        return Ok(None);
    }
    let rendered = pdf_page_bitmap(env, &page, index.is_some());
    if rendered.is_err() {
        clear(env);
    }
    let closed = env.call_method(&page, "close", "()V", &[]);
    if closed.is_err() {
        clear(env);
    }
    Ok(rendered?.map(|bitmap| (bitmap, count)))
}

fn pdf_page_bitmap<'local>(
    env: &mut JNIEnv<'local>,
    page: &JObject<'local>,
    viewer: bool,
) -> nsh::jni::errors::Result<Option<JObject<'local>>> {
    let page_width = env.call_method(page, "getWidth", "()I", &[])?.i()?;
    let page_height = env.call_method(page, "getHeight", "()I", &[])?.i()?;
    if page_width <= 0 || page_height <= 0 {
        return Ok(None);
    }
    let max_side = page_width.max(page_height) as f32;
    let limit = if viewer { VIEWER_DIM } else { MAX_PDF_DIM };
    let scale = (limit as f32 / max_side).min(if viewer { 3.0 } else { 1.0 });
    let width = ((page_width as f32 * scale).round() as i32).clamp(1, limit);
    let height = ((page_height as f32 * scale).round() as i32).clamp(1, limit);
    let config = env
        .get_static_field(
            "android/graphics/Bitmap$Config",
            "ARGB_8888",
            "Landroid/graphics/Bitmap$Config;",
        )?
        .l()?;
    let bitmap = env
        .call_static_method(
            "android/graphics/Bitmap",
            "createBitmap",
            "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
            &[
                JValue::Int(width),
                JValue::Int(height),
                JValue::Object(&config),
            ],
        )?
        .l()?;
    if bitmap.is_null() {
        return Ok(None);
    }
    env.call_method(&bitmap, "eraseColor", "(I)V", &[JValue::Int(-1)])?;
    let matrix = env.new_object("android/graphics/Matrix", "()V", &[])?;
    env.call_method(
        &matrix,
        "setScale",
        "(FF)V",
        &[
            JValue::Float(width as f32 / page_width as f32),
            JValue::Float(height as f32 / page_height as f32),
        ],
    )?;
    let null = JObject::null();
    env.call_method(
        page,
        "render",
        "(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/Matrix;I)V",
        &[
            JValue::Object(&bitmap),
            JValue::Object(&null),
            JValue::Object(&matrix),
            JValue::Int(1), // PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY
        ],
    )?;
    Ok(Some(bitmap))
}

fn preview_video<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject<'local>,
    _resolver: &JObject<'local>,
    uri: &JObject<'local>,
) -> Option<String> {
    let retriever = match env.new_object("android/media/MediaMetadataRetriever", "()V", &[]) {
        Ok(retriever) => retriever,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let frame = fetch_video_frame(env, &retriever, context, uri);
    let frame = match frame {
        Ok(frame) => frame,
        Err(_) => {
            clear(env);
            None
        }
    };
    let released = env.call_method(&retriever, "release", "()V", &[]);
    if released.is_err() {
        clear(env);
    }
    let frame = frame?;
    let data = bitmap_to_data_uri(env, &frame);
    recycle_quiet(env, &frame);
    data
}

fn fetch_video_frame<'local>(
    env: &mut JNIEnv<'local>,
    retriever: &JObject<'local>,
    context: &JObject<'local>,
    uri: &JObject<'local>,
) -> nsh::jni::errors::Result<Option<JObject<'local>>> {
    env.call_method(
        retriever,
        "setDataSource",
        "(Landroid/content/Context;Landroid/net/Uri;)V",
        &[JValue::Object(context), JValue::Object(uri)],
    )?;

    // A full-resolution fallback can exhaust memory on large videos.
    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .map(|value| value.i().unwrap_or(0))
        .unwrap_or(0);
    if sdk >= 27 {
        let width = metadata_int(env, retriever, 18).unwrap_or(0);
        let height = metadata_int(env, retriever, 19).unwrap_or(0);
        if width > 0 && height > 0 {
            let max_side = width.max(height) as f32;
            let scale = if max_side > MAX_VIDEO_DIM as f32 {
                MAX_VIDEO_DIM as f32 / max_side
            } else {
                1.0
            };
            let dst_width = ((width as f32 * scale).round() as i32).clamp(1, MAX_VIDEO_DIM);
            let dst_height = ((height as f32 * scale).round() as i32).clamp(1, MAX_VIDEO_DIM);
            let scaled = env.call_method(
                retriever,
                "getScaledFrameAtTime",
                "(JIII)Landroid/graphics/Bitmap;",
                &[
                    JValue::Long(0),
                    JValue::Int(1), // OPTION_CLOSEST_SYNC
                    JValue::Int(dst_width),
                    JValue::Int(dst_height),
                ],
            );
            match scaled {
                Ok(value) => {
                    let frame = value.l()?;
                    if !frame.is_null() {
                        return Ok(Some(frame));
                    }
                }
                Err(_) => clear(env),
            }
        }
    }

    Ok(None)
}

fn metadata_int(env: &mut JNIEnv<'_>, retriever: &JObject<'_>, key: i32) -> Option<i32> {
    let value = match env.call_method(
        retriever,
        "extractMetadata",
        "(I)Ljava/lang/String;",
        &[JValue::Int(key)],
    ) {
        Ok(value) => match value.l() {
            Ok(value) if !value.is_null() => value,
            _ => return None,
        },
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let value: JString = value.into();
    let text = match env.get_string(&value) {
        Ok(text) => String::from(text),
        Err(_) => {
            clear(env);
            return None;
        }
    };
    text.trim().parse::<i32>().ok()
}

fn bitmap_to_data_uri(env: &mut JNIEnv<'_>, bitmap: &JObject<'_>) -> Option<String> {
    encode_bitmap(env, bitmap, false)
}

fn encode_bitmap(env: &mut JNIEnv<'_>, bitmap: &JObject<'_>, viewer: bool) -> Option<String> {
    let limit = if viewer {
        PHOTO_BYTES
    } else {
        MAX_PREVIEW_JPEG_BYTES
    };
    for quality in if viewer { [95, 90, 80] } else { [70, 45, 25] } {
        let Some(bytes) = compress_bitmap(env, bitmap, quality) else {
            continue;
        };
        if bytes.len() <= limit {
            return Some(format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&bytes)
            ));
        }
    }
    None
}

fn compress_bitmap(env: &mut JNIEnv<'_>, bitmap: &JObject<'_>, quality: i32) -> Option<Vec<u8>> {
    let output = match env.new_object("java/io/ByteArrayOutputStream", "()V", &[]) {
        Ok(value) => value,
        Err(_) => {
            clear(env);
            return None;
        }
    };
    let result = (|| -> nsh::jni::errors::Result<Option<Vec<u8>>> {
        let format = env
            .get_static_field(
                "android/graphics/Bitmap$CompressFormat",
                "JPEG",
                "Landroid/graphics/Bitmap$CompressFormat;",
            )?
            .l()?;
        let compressed = env
            .call_method(
                bitmap,
                "compress",
                "(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z",
                &[
                    JValue::Object(&format),
                    JValue::Int(quality),
                    JValue::Object(&output),
                ],
            )?
            .z()?;
        if !compressed {
            return Ok(None);
        }
        let bytes = env.call_method(&output, "toByteArray", "()[B", &[])?.l()?;
        if bytes.is_null() {
            return Ok(None);
        }
        let bytes: JByteArray = bytes.into();
        Ok(Some(env.convert_byte_array(&bytes)?))
    })();
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(_) => {
            clear(env);
            None
        }
    };
    close_quiet(env, &output);
    bytes
}

fn close_quiet(env: &mut JNIEnv<'_>, object: &JObject<'_>) {
    clear(env);
    if env.call_method(object, "close", "()V", &[]).is_err() {
        clear(env);
    }
}

fn recycle_quiet(env: &mut JNIEnv<'_>, bitmap: &JObject<'_>) {
    clear(env);
    if env.call_method(bitmap, "recycle", "()V", &[]).is_err() {
        clear(env);
    }
}

fn context_obj(ctx: ndk_context::AndroidContext) -> JObject<'static> {
    // SAFETY: ndk-context holds this global reference for the process life.
    unsafe { JObject::from_raw(ctx.context() as jobject) }
}

fn android_context() -> Option<ndk_context::AndroidContext> {
    std::panic::catch_unwind(ndk_context::android_context).ok()
}

fn with_env_quiet<R>(f: impl FnOnce(&mut JNIEnv<'_>) -> R) -> Option<R> {
    nsh::with_env(|env| {
        let result = f(env);
        clear(env);
        Ok(result)
    })
    .ok()
}

fn clear(env: &mut JNIEnv<'_>) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
}

fn clean_name(name: Option<&str>) -> String {
    let Some(name) = name else {
        return "Без названия".to_string();
    };
    let mut out = String::new();
    for ch in name.chars().take(MAX_NAME_CHARS) {
        out.push(if ch == '\0' || ch.is_control() {
            ' '
        } else {
            ch
        });
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "Без названия".to_string()
    } else {
        trimmed.to_string()
    }
}

fn album_label(authority: &str, parent: Option<&str>) -> String {
    if let Some(parent) = parent {
        let segment = parent.rsplit('/').next().unwrap_or(parent);
        let segment = segment.rsplit(':').next().unwrap_or(segment).trim();
        if !segment.is_empty() {
            let mut out = String::new();
            let mut count = 0usize;
            for ch in segment.chars() {
                if count >= MAX_ALBUM_CHARS {
                    break;
                }
                if !ch.is_control() {
                    out.push(ch);
                    count += 1;
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
    }
    authority.to_string()
}

fn parent_of(document_id: &str) -> Option<&str> {
    let (parent, _) = document_id.rsplit_once('/')?;
    (!parent.is_empty()).then_some(parent)
}

fn album_id_for(authority: &str, parent: Option<&str>) -> String {
    let mut hash = Fnv::new();
    hash.update(b"album\0");
    hash.update(authority.as_bytes());
    if let Some(parent) = parent {
        hash.update(b"\0");
        hash.update(parent.as_bytes());
    }
    format!("saf-{:016x}", hash.finish())
}

fn version_for(
    authority: &str,
    identity: &str,
    size: Option<u64>,
    modified_ms: Option<i64>,
) -> String {
    let mut hash = Fnv::new();
    hash.update(b"saf-v1\0");
    hash.update(authority.as_bytes());
    hash.update(b"\0");
    hash.update(identity.as_bytes());
    hash.update(b"\0");
    match size {
        Some(size) => {
            hash.update(b"s");
            hash.update(&size.to_le_bytes());
        }
        None => hash.update(b"n"),
    }
    match modified_ms {
        Some(ms) => {
            hash.update(b"m");
            hash.update(&ms.to_le_bytes());
        }
        None => hash.update(b"x"),
    }
    format!("saf-{:016x}", hash.finish())
}

struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn update(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}
