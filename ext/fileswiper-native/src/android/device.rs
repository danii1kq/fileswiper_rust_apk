//! Direct access to shared user files through MediaStore.
//!
//! `scan` reads one MediaStore.Files external query. `trash` only performs
//! an atomic MediaStore `IS_TRASHED=1` update after revalidation and checks
//! the trashed row with MATCH_INCLUDE. No raw filesystem path is returned to
//! callers, and no delete, move, permanent or cloud operation is used.
use super::*;

const SETTINGS_APP_ALL_FILES: &str = "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION";
const SETTINGS_ALL_FILES: &str = "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION";
const SETTINGS_APP_DETAILS: &str = "android.settings.APPLICATION_DETAILS_SETTINGS";
const READ_EXTERNAL_STORAGE: &str = "android.permission.READ_EXTERNAL_STORAGE";
const MEDIA_AUTHORITY: &str = "media";
const MEDIA_FILES_URI: &str = "content://media/external/file";
const UPDATE_SIG: &str =
    "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I";
const QUERY_BUNDLE_SIG: &str = "(Landroid/net/Uri;[Ljava/lang/String;Landroid/os/Bundle;Landroid/os/CancellationSignal;)Landroid/database/Cursor;";

fn sdk_int(env: &mut JNIEnv<'_>) -> i32 {
    match env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I") {
        Ok(value) => value.i().unwrap_or(0),
        Err(_) => {
            clear(env);
            0
        }
    }
}

fn is_external_storage_manager(env: &mut JNIEnv<'_>) -> bool {
    match env.call_static_method(
        "android/os/Environment",
        "isExternalStorageManager",
        "()Z",
        &[],
    ) {
        Ok(value) => value.z().unwrap_or(false),
        Err(_) => {
            clear(env);
            false
        }
    }
}

/// Whether the app currently has access to shared files.
///
/// API 30+ checks `Environment.isExternalStorageManager()`. Older versions
/// check the legacy `READ_EXTERNAL_STORAGE` runtime permission.
pub fn granted() -> bool {
    let sdk = with_env_quiet(sdk_int).unwrap_or(0);
    if sdk >= 30 {
        return with_env_quiet(is_external_storage_manager).unwrap_or(false);
    }
    let Some(ctx) = android_context() else {
        return false;
    };
    with_env_quiet(|env| {
        let context = context_obj(ctx);
        let permission = match env.new_string(READ_EXTERNAL_STORAGE) {
            Ok(value) => value,
            Err(_) => {
                clear(env);
                return false;
            }
        };
        match env.call_method(
            &context,
            "checkSelfPermission",
            "(Ljava/lang/String;)I",
            &[JValue::Object(&permission)],
        ) {
            Ok(value) => value
                .i()
                .map(|code| code == PERMISSION_GRANTED)
                .unwrap_or(false),
            Err(_) => {
                clear(env);
                false
            }
        }
    })
    .unwrap_or(false)
}

fn settings_started(env: &mut JNIEnv<'_>, action: &str, package_data: bool) -> Option<Started> {
    let action_string = env.new_string(action).ok()?;
    let intent = env
        .new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action_string)],
        )
        .ok()?;
    if package_data {
        let ctx = android_context()?;
        let context = context_obj(ctx);
        let package = string_call(env, &context, "getPackageName")?;
        if package.is_empty()
            || package.len() > 256
            || package
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace())
        {
            return None;
        }
        let raw = format!("package:{package}");
        let input = env.new_string(raw).ok()?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&input)],
            )
            .ok()?
            .l()
            .ok()?;
        if uri.is_null() {
            return None;
        }
        if env
            .call_method(
                &intent,
                "setData",
                "(Landroid/net/Uri;)Landroid/content/Intent;",
                &[JValue::Object(&uri)],
            )
            .is_err()
        {
            clear(env);
            return None;
        }
    }
    if !activity::can_start(env, &intent) {
        return None;
    }
    Some(Box::pin(activity::start_for_result(env, &intent)) as Started)
}

fn settings_fallback() -> Option<Started> {
    with_env_quiet(|env| settings_started(env, SETTINGS_ALL_FILES, false)).flatten()
}

/// Opens the system all-files access screen (API 30+) or asks for the legacy
/// storage permission (API 26-29), opening app settings after a permanent
/// denial. Call this only from an explicit user action.
pub async fn request() -> Result<(), String> {
    let sdk = with_env_quiet(sdk_int).unwrap_or(0);
    if sdk >= 30 {
        if granted() {
            return Ok(());
        }
        let primary =
            with_env_quiet(|env| settings_started(env, SETTINGS_APP_ALL_FILES, true)).flatten();
        let mut opened = false;
        if let Some(started) = primary {
            match started.await {
                Ok(_) => opened = true,
                Err(_) => {
                    if let Some(fallback) = settings_fallback() {
                        fallback
                            .await
                            .map_err(|_| "Could not open all files access settings.".to_string())?;
                        opened = true;
                    }
                }
            }
        } else if let Some(fallback) = settings_fallback() {
            fallback
                .await
                .map_err(|_| "Could not open all files access settings.".to_string())?;
            opened = true;
        }
        if !opened {
            return Err("Could not open all files access settings.".to_string());
        }
        // The caller rechecks the grant after returning from Settings.
        return Ok(());
    }
    if sdk < 26 {
        return Err("File access requires Android 8.0 or newer.".to_string());
    }
    if granted() {
        return Ok(());
    }
    let answers = nsh::permissions::request(&[READ_EXTERNAL_STORAGE])
        .await
        .map_err(|_| "Could not request file access.".to_string())?;
    match answers.first().copied() {
        Some(nsh::permissions::Permission::Granted) => Ok(()),
        Some(nsh::permissions::Permission::Denied) => {
            if let Some(started) =
                with_env_quiet(|env| settings_started(env, SETTINGS_APP_DETAILS, true)).flatten()
            {
                let _ = started.await;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[derive(Clone, Copy)]
struct ColumnIndexes {
    id: i32,
    name: i32,
    size: i32,
    mime: i32,
    taken: i32,
    modified: i32,
    added: i32,
    location: i32,
    generation_modified: i32,
    is_trashed: i32,
    is_pending: i32,
}

fn projection_for(sdk: i32) -> Vec<&'static str> {
    let mut columns = vec![
        "_id",
        "_display_name",
        "_size",
        "mime_type",
        "date_modified",
        "date_added",
    ];
    if sdk >= 29 {
        columns.push("relative_path");
        columns.push("datetaken");
    } else {
        columns.push("_data");
    }
    if sdk >= 30 {
        columns.push("generation_modified");
        columns.push("is_trashed");
        columns.push("is_pending");
    } else if sdk >= 29 {
        columns.push("is_pending");
    }
    columns
}

fn column_indexes(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    sdk: i32,
) -> nsh::jni::errors::Result<ColumnIndexes> {
    let location = if sdk >= 29 { "relative_path" } else { "_data" };
    Ok(ColumnIndexes {
        id: column_index(env, cursor, "_id")?,
        name: column_index(env, cursor, "_display_name")?,
        size: column_index(env, cursor, "_size")?,
        mime: column_index(env, cursor, "mime_type")?,
        taken: if sdk >= 29 {
            column_index(env, cursor, "datetaken")?
        } else {
            -1
        },
        modified: column_index(env, cursor, "date_modified")?,
        added: column_index(env, cursor, "date_added")?,
        location: column_index(env, cursor, location)?,
        generation_modified: if sdk >= 30 {
            column_index(env, cursor, "generation_modified")?
        } else {
            -1
        },
        is_trashed: if sdk >= 30 {
            column_index(env, cursor, "is_trashed")?
        } else {
            -1
        },
        is_pending: if sdk >= 29 {
            column_index(env, cursor, "is_pending")?
        } else {
            -1
        },
    })
}

fn optional_cursor_string(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    column: i32,
) -> nsh::jni::errors::Result<Option<String>> {
    if column < 0 || cursor_is_null(env, cursor, column)? {
        return Ok(None);
    }
    cursor_string(env, cursor, column)
}

fn cursor_i64(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    column: i32,
) -> nsh::jni::errors::Result<Option<i64>> {
    if column < 0 || cursor_is_null(env, cursor, column)? {
        return Ok(None);
    }
    Ok(Some(
        env.call_method(cursor, "getLong", "(I)J", &[JValue::Int(column)])?
            .j()?,
    ))
}

fn cursor_flag(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    column: i32,
) -> nsh::jni::errors::Result<bool> {
    Ok(cursor_i64(env, cursor, column)?.is_some_and(|value| value != 0))
}

fn media_collection_uri<'local>(
    env: &mut JNIEnv<'local>,
) -> nsh::jni::errors::Result<JObject<'local>> {
    let volume = env.new_string("external")?;
    env.call_static_method(
        "android/provider/MediaStore$Files",
        "getContentUri",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[JValue::Object(&volume)],
    )?
    .l()
}

fn content_uri_for_id(
    env: &mut JNIEnv<'_>,
    base_uri: &JObject<'_>,
    id: i64,
) -> nsh::jni::errors::Result<Option<String>> {
    let uri = env
        .call_static_method(
            "android/content/ContentUris",
            "withAppendedId",
            "(Landroid/net/Uri;J)Landroid/net/Uri;",
            &[JValue::Object(base_uri), JValue::Long(id)],
        )?
        .l()?;
    if uri.is_null() {
        return Ok(None);
    }
    Ok(string_call(env, &uri, "toString")
        .filter(|text| text.starts_with(MEDIA_FILES_URI) && text.len() <= MAX_URI_CHARS))
}

fn media_id_from_uri(raw: &str) -> Option<i64> {
    if raw.len() > MAX_URI_CHARS {
        return None;
    }
    let rest = raw.strip_prefix("content://media/external/file/")?;
    if rest.is_empty()
        || rest.len() > 19
        || rest.starts_with('0')
        || !rest.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let id = rest.parse::<i64>().ok()?;
    (id > 0).then_some(id)
}

fn seconds_to_ms(seconds: Option<i64>) -> Option<i64> {
    let seconds = seconds?;
    if seconds <= 0 {
        return None;
    }
    let ms = seconds.checked_mul(1000)?;
    (ms > 0 && ms <= MAX_DATE_MS).then_some(ms)
}

fn family_for_mime(mime: Option<&str>) -> &'static str {
    let mime = mime.unwrap_or("").trim().to_ascii_lowercase();
    if mime.starts_with("image/") {
        "photo"
    } else if mime.starts_with("video/") {
        "video"
    } else if mime.starts_with("audio/") {
        "audio"
    } else {
        "document"
    }
}

fn path_allowed(location: &str) -> bool {
    let mut previous_android = false;
    for raw in location.split(['/', '\\']) {
        let segment = raw.trim();
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment.starts_with('.') {
            return false;
        }
        let lower = segment.to_ascii_lowercase();
        if previous_android && (lower == "data" || lower == "obb") {
            return false;
        }
        previous_android = lower == "android";
    }
    true
}

fn sanitize_album(segment: &str) -> String {
    let mut out = String::new();
    for ch in segment.chars() {
        if out.chars().count() >= MAX_ALBUM_CHARS {
            break;
        }
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn album_for_location(location: &str, sdk: i32) -> (Option<String>, String) {
    let normalized = location.replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    let parent = if sdk >= 29 {
        trimmed.to_string()
    } else {
        match trimmed.rsplit_once('/') {
            Some((parent, _)) => parent.to_string(),
            None => String::new(),
        }
    };
    let parent = (!parent.is_empty()).then_some(parent);
    let label = parent
        .as_deref()
        .and_then(|path| path.rsplit('/').find(|part| !part.is_empty()))
        .map(sanitize_album)
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| "Внутренняя память".to_string());
    (parent, label)
}

fn album_id_from_parent(parent: Option<&str>) -> String {
    let mut hash = Fnv::new();
    hash.update(b"ms-album-v1\0media\0");
    if let Some(parent) = parent {
        hash.update(parent.as_bytes());
    }
    format!("ms-album-{:016x}", hash.finish())
}

fn hash_optional_str(hash: &mut Fnv, tag: &[u8], value: Option<&str>) {
    hash.update(tag);
    match value {
        Some(value) => {
            hash.update(b"1");
            hash.update(&(value.len() as u64).to_le_bytes());
            hash.update(value.as_bytes());
        }
        None => hash.update(b"0"),
    }
}

fn media_version(
    uri: &str,
    raw_name: Option<&str>,
    mime: Option<&str>,
    size: Option<u64>,
    (modified_ms, added_ms): (Option<i64>, Option<i64>),
    generation_modified: Option<i64>,
    location: &str,
) -> String {
    let mut hash = Fnv::new();
    hash.update(b"ms-v1\0");
    hash_optional_str(&mut hash, b"u", Some(uri));
    hash_optional_str(&mut hash, b"n", raw_name);
    hash_optional_str(&mut hash, b"m", mime);
    hash_optional_str(&mut hash, b"l", Some(location));
    match size {
        Some(size) => {
            hash.update(b"s");
            hash.update(&size.to_le_bytes());
        }
        None => hash.update(b"S"),
    }
    match modified_ms {
        Some(ms) => {
            hash.update(b"d");
            hash.update(&ms.to_le_bytes());
        }
        None => hash.update(b"D"),
    }
    match added_ms {
        Some(ms) => {
            hash.update(b"a");
            hash.update(&ms.to_le_bytes());
        }
        None => hash.update(b"A"),
    }
    match generation_modified {
        Some(generation) => {
            hash.update(b"g");
            hash.update(&generation.to_le_bytes());
        }
        None => hash.update(b"G"),
    }
    format!("ms-{:016x}", hash.finish())
}

struct Row {
    uri: String,
    raw_name: Option<String>,
    name: String,
    family: String,
    mime: Option<String>,
    size: Option<u64>,
    taken_ms: Option<i64>,
    modified_ms: Option<i64>,
    added_ms: Option<i64>,
    generation_modified: Option<i64>,
    location: String,
    album: String,
    album_id: String,
    is_trashed: bool,
    is_pending: bool,
    version: String,
}

impl Row {
    fn capability(&self, sdk: i32) -> Capability {
        let trusted = sdk >= 30
            && self.generation_modified.is_some()
            && self.size.is_some()
            && self.modified_ms.is_some()
            && self
                .raw_name
                .as_deref()
                .is_some_and(|name| !name.trim().is_empty());
        if trusted {
            Capability::Trash
        } else {
            Capability::ViewOnly
        }
    }

    fn to_item(&self, sdk: i32) -> Item {
        Item {
            id: self.uri.clone(),
            version: self.version.clone(),
            name: self.name.clone(),
            family: self.family.clone(),
            album_id: self.album_id.clone(),
            album: self.album.clone(),
            size: self.size,
            taken_ms: self.taken_ms,
            modified_ms: self.modified_ms,
            added_ms: self.added_ms,
            capability: self.capability(sdk),
            protected: false,
        }
    }
}

fn read_row_with_uri(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    columns: &ColumnIndexes,
    sdk: i32,
    expected_id: i64,
    uri: String,
) -> nsh::jni::errors::Result<Option<Row>> {
    let Some(id) = cursor_i64(env, cursor, columns.id)? else {
        return Ok(None);
    };
    if id <= 0 || id != expected_id {
        return Ok(None);
    }
    let is_trashed = cursor_flag(env, cursor, columns.is_trashed)?;
    let is_pending = cursor_flag(env, cursor, columns.is_pending)?;
    let raw_name = optional_cursor_string(env, cursor, columns.name)?;
    let trimmed_name = raw_name.as_deref().unwrap_or("").trim();
    if trimmed_name.is_empty() || trimmed_name.starts_with('.') {
        return Ok(None);
    }
    let Some(location) = optional_cursor_string(env, cursor, columns.location)? else {
        return Ok(None);
    };
    if !path_allowed(&location) {
        return Ok(None);
    }
    let size = cursor_i64(env, cursor, columns.size)?
        .filter(|&value| value >= 0)
        .map(|value| value as u64);
    let mime =
        optional_cursor_string(env, cursor, columns.mime)?.filter(|value| !value.trim().is_empty());
    // MediaStore.Files can also return directory entries. These have no file
    // MIME type; never offer a directory as a cleanup candidate.
    if mime
        .as_deref()
        .is_none_or(|m| matches!(m, "inode/directory" | "vnd.android.document/directory"))
    {
        return Ok(None);
    }
    // MediaStore reports the capture time in milliseconds; the other two are seconds.
    let taken_ms = cursor_i64(env, cursor, columns.taken)?;
    let modified_ms = seconds_to_ms(cursor_i64(env, cursor, columns.modified)?);
    let added_ms = seconds_to_ms(cursor_i64(env, cursor, columns.added)?);
    let generation_modified = if columns.generation_modified >= 0 {
        optional_cursor_string(env, cursor, columns.generation_modified)?
            .and_then(|value| value.trim().parse::<i64>().ok())
    } else {
        None
    };
    let family = family_for_mime(mime.as_deref());
    let display = raw_name
        .as_deref()
        .map(|value| value.rsplit(['/', '\\']).next().unwrap_or(value));
    let name = clean_name(display);
    let (parent, album) = album_for_location(&location, sdk);
    let album_id = album_id_from_parent(parent.as_deref());
    let version = media_version(
        &uri,
        raw_name.as_deref(),
        mime.as_deref(),
        size,
        (modified_ms, added_ms),
        generation_modified,
        &location,
    );
    Ok(Some(Row {
        uri,
        raw_name,
        name,
        family: family.to_string(),
        mime,
        size,
        taken_ms,
        modified_ms,
        added_ms,
        generation_modified,
        location,
        album,
        album_id,
        is_trashed,
        is_pending,
        version,
    }))
}

fn scan_inner(env: &mut JNIEnv<'_>, ctx: ndk_context::AndroidContext) -> Result<Vec<Item>, String> {
    let sdk = sdk_int(env);
    if sdk < 26 {
        return Err("File access requires Android 8.0 or newer.".to_string());
    }
    let context = context_obj(ctx);
    let Some(resolver) = resolver_for(env, &context) else {
        return Err("Files are unavailable.".to_string());
    };
    let base_uri = media_collection_uri(env).map_err(|_| {
        clear(env);
        "Files are unavailable.".to_string()
    })?;
    if base_uri.is_null() {
        return Err("Files are unavailable.".to_string());
    }
    let columns = projection_for(sdk);
    let projection = string_array(env, &columns).map_err(|_| {
        clear(env);
        "Files are unavailable.".to_string()
    })?;
    let selection_source = if sdk >= 30 {
        Some("is_trashed = 0 AND is_pending = 0")
    } else if sdk == 29 {
        Some("is_pending = 0")
    } else {
        None
    };
    let selection = match selection_source {
        Some(selection) => Some(env.new_string(selection).map_err(|_| {
            clear(env);
            "Files are unavailable.".to_string()
        })?),
        None => None,
    };
    let sort = env
        .new_string("date_modified DESC, _id DESC")
        .map_err(|_| {
            clear(env);
            "Files are unavailable.".to_string()
        })?;
    let null = JObject::null();
    let selection_ref: &JObject = match &selection {
        Some(value) => value,
        None => &null,
    };
    let cursor = env
        .call_method(
            &resolver,
            "query",
            QUERY_SIG,
            &[
                JValue::Object(&base_uri),
                JValue::Object(&projection),
                JValue::Object(selection_ref),
                JValue::Object(&null),
                JValue::Object(&sort),
            ],
        )
        .map_err(|_| {
            clear(env);
            "Files are unavailable.".to_string()
        })?
        .l()
        .map_err(|_| {
            clear(env);
            "Files are unavailable.".to_string()
        })?;
    if cursor.is_null() {
        return Err("Files are unavailable.".to_string());
    }
    let indexes = match column_indexes(env, &cursor, sdk) {
        Ok(indexes) if indexes.id >= 0 && indexes.name >= 0 && indexes.location >= 0 => indexes,
        _ => {
            clear(env);
            let _ = env.call_method(&cursor, "close", "()V", &[]);
            return Err("Files are unavailable.".to_string());
        }
    };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let read = (|| -> nsh::jni::errors::Result<()> {
        while env.call_method(&cursor, "moveToNext", "()Z", &[])?.z()? {
            let row = env.with_local_frame(32, |env| -> nsh::jni::errors::Result<Option<Row>> {
                let Some(id) = cursor_i64(env, &cursor, indexes.id)? else {
                    return Ok(None);
                };
                if id <= 0 {
                    return Ok(None);
                }
                let Some(uri) = content_uri_for_id(env, &base_uri, id)? else {
                    return Ok(None);
                };
                read_row_with_uri(env, &cursor, &indexes, sdk, id, uri)
            })?;
            let Some(row) = row else {
                continue;
            };
            if row.is_trashed || row.is_pending {
                continue;
            }
            let item = row.to_item(sdk);
            if seen.insert(item.id.clone()) {
                items.push(item);
            }
        }
        Ok(())
    })();
    if read.is_err() {
        clear(env);
    }
    let closed = env.call_method(&cursor, "close", "()V", &[]);
    if read.is_err() || closed.is_err() {
        clear(env);
        return Err("Files could not be read.".to_string());
    }
    Ok(items)
}

/// Scans visible shared user files from MediaStore.Files external in one
/// query. Call this from a worker thread.
pub fn scan() -> Result<Vec<Item>, String> {
    if !granted() {
        return Err("File access is not granted.".to_string());
    }
    let Some(ctx) = android_context() else {
        return Err("Files are unavailable.".to_string());
    };
    with_env_quiet(|env| -> Result<Vec<Item>, String> {
        match env.with_local_frame(
            64,
            |env| -> nsh::jni::errors::Result<Result<Vec<Item>, String>> {
                Ok(scan_inner(env, ctx))
            },
        ) {
            Ok(result) => result,
            Err(_) => {
                clear(env);
                Err("Files are unavailable.".to_string())
            }
        }
    })
    .unwrap_or_else(|| Err("Files are unavailable.".to_string()))
}

struct Verified {
    row: Row,
    sdk: i32,
    volume: Option<String>,
}

fn verified_inner(
    env: &mut JNIEnv<'_>,
    ctx: ndk_context::AndroidContext,
    item: &Item,
    expected_id: i64,
    include_volume: bool,
) -> nsh::jni::errors::Result<Option<Verified>> {
    let sdk = sdk_int(env);
    if sdk < 26 {
        return Ok(None);
    }
    let context = context_obj(ctx);
    let Some(resolver) = resolver_for(env, &context) else {
        return Ok(None);
    };
    let Some((uri, authority)) = parse_content_uri(env, &item.id) else {
        return Ok(None);
    };
    if authority != MEDIA_AUTHORITY {
        return Ok(None);
    }
    let mut columns = projection_for(sdk);
    let read_volume = include_volume && sdk >= 29;
    if read_volume {
        columns.push("volume_name");
    }
    let projection = string_array(env, &columns)?;
    let null = JObject::null();
    let cursor = env
        .call_method(
            &resolver,
            "query",
            QUERY_SIG,
            &[
                JValue::Object(&uri),
                JValue::Object(&projection),
                JValue::Object(&null),
                JValue::Object(&null),
                JValue::Object(&null),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(None);
    }
    let read = (|| -> nsh::jni::errors::Result<Option<Verified>> {
        let indexes = column_indexes(env, &cursor, sdk)?;
        if indexes.id < 0 || indexes.name < 0 || indexes.location < 0 {
            return Ok(None);
        }
        if !env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()? {
            return Ok(None);
        }
        let row = env.with_local_frame(32, |env| {
            read_row_with_uri(env, &cursor, &indexes, sdk, expected_id, item.id.clone())
        })?;
        let Some(row) = row else { return Ok(None) };
        let volume = if read_volume {
            let column = column_index(env, &cursor, "volume_name")?;
            optional_cursor_string(env, &cursor, column)?
        } else {
            None
        };
        if env.call_method(&cursor, "moveToNext", "()Z", &[])?.z()? {
            return Ok(None);
        }
        Ok(Some(Verified { row, sdk, volume }))
    })();
    if read.is_err() {
        clear(env);
    }
    if env.call_method(&cursor, "close", "()V", &[]).is_err() {
        clear(env);
    }
    Ok(read?.filter(|found| {
        !found.row.is_trashed && !found.row.is_pending && found.row.to_item(sdk) == *item
    }))
}

fn verified(item: &Item, include_volume: bool) -> Option<Verified> {
    let expected_id = media_id_from_uri(&item.id)?;
    if !granted() {
        return None;
    }
    let ctx = android_context()?;
    with_env_quiet(|env| {
        match env.with_local_frame(64, |env| {
            verified_inner(env, ctx, item, expected_id, include_volume)
        }) {
            Ok(value) => value,
            Err(_) => {
                clear(env);
                None
            }
        }
    })
    .flatten()
}

pub fn matches(item: &Item) -> bool {
    verified(item, false).is_some()
}

pub fn parent_id(item: &Item) -> Option<String> {
    let found = verified(item, true)?;
    crate::folder::media_parent(found.sdk, &found.row.location, found.volume.as_deref())
}

fn trash_where(row: &Row, expected_id: i64) -> Option<(String, Vec<String>)> {
    let generation = row.generation_modified?;
    let size = row.size?;
    let modified_ms = row.modified_ms?;
    if modified_ms <= 0 || modified_ms % 1000 != 0 {
        return None;
    }
    let mut selection = String::from(
        "_id = ? AND generation_modified = ? AND _size = ? AND date_modified = ? AND is_trashed = 0 AND is_pending = 0",
    );
    let mut args = vec![
        expected_id.to_string(),
        generation.to_string(),
        size.to_string(),
        (modified_ms / 1000).to_string(),
    ];
    if let Some(added_ms) = row.added_ms {
        if added_ms <= 0 || added_ms % 1000 != 0 {
            return None;
        }
        selection.push_str(" AND date_added = ?");
        args.push((added_ms / 1000).to_string());
    } else {
        selection.push_str(" AND date_added IS NULL");
    }
    if let Some(name) = &row.raw_name {
        selection.push_str(" AND _display_name = ?");
        args.push(name.clone());
    } else {
        selection.push_str(" AND _display_name IS NULL");
    }
    if let Some(mime) = &row.mime {
        selection.push_str(" AND mime_type = ?");
        args.push(mime.clone());
    } else {
        selection.push_str(" AND mime_type IS NULL");
    }
    selection.push_str(" AND relative_path = ?");
    args.push(row.location.clone());
    Some((selection, args))
}

fn verify_trashed(
    env: &mut JNIEnv<'_>,
    resolver: &JObject<'_>,
    expected_id: i64,
) -> nsh::jni::errors::Result<bool> {
    let collection = media_collection_uri(env)?;
    if collection.is_null() {
        return Ok(false);
    }
    let projection = string_array(env, &["_id", "is_trashed", "is_pending"])?;
    let bundle = env.new_object("android/os/Bundle", "()V", &[])?;
    let key_trashed = env
        .get_static_field(
            "android/provider/MediaStore",
            "QUERY_ARG_MATCH_TRASHED",
            "Ljava/lang/String;",
        )?
        .l()?;
    let match_include = env
        .get_static_field("android/provider/MediaStore", "MATCH_INCLUDE", "I")?
        .i()?;
    if key_trashed.is_null() {
        return Ok(false);
    }
    env.call_method(
        &bundle,
        "putInt",
        "(Ljava/lang/String;I)V",
        &[JValue::Object(&key_trashed), JValue::Int(match_include)],
    )?;
    let key_selection = env
        .get_static_field(
            "android/content/ContentResolver",
            "QUERY_ARG_SQL_SELECTION",
            "Ljava/lang/String;",
        )?
        .l()?;
    let key_selection_args = env
        .get_static_field(
            "android/content/ContentResolver",
            "QUERY_ARG_SQL_SELECTION_ARGS",
            "Ljava/lang/String;",
        )?
        .l()?;
    if key_selection.is_null() || key_selection_args.is_null() {
        return Ok(false);
    }
    let selection = env.new_string("_id = ?")?;
    let id_text = expected_id.to_string();
    let selection_args = string_array(env, &[id_text.as_str()])?;
    env.call_method(
        &bundle,
        "putString",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        &[JValue::Object(&key_selection), JValue::Object(&selection)],
    )?;
    env.call_method(
        &bundle,
        "putStringArray",
        "(Ljava/lang/String;[Ljava/lang/String;)V",
        &[
            JValue::Object(&key_selection_args),
            JValue::Object(&selection_args),
        ],
    )?;
    let null = JObject::null();
    let cursor = env
        .call_method(
            resolver,
            "query",
            QUERY_BUNDLE_SIG,
            &[
                JValue::Object(&collection),
                JValue::Object(&projection),
                JValue::Object(&bundle),
                JValue::Object(&null),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(false);
    }
    let read = (|| -> nsh::jni::errors::Result<bool> {
        if !env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()? {
            return Ok(false);
        }
        let id_column = column_index(env, &cursor, "_id")?;
        let trashed_column = column_index(env, &cursor, "is_trashed")?;
        let pending_column = column_index(env, &cursor, "is_pending")?;
        if id_column < 0 || trashed_column < 0 || pending_column < 0 {
            return Ok(false);
        }
        let id = cursor_i64(env, &cursor, id_column)?;
        let trashed = cursor_flag(env, &cursor, trashed_column)?;
        let pending = cursor_flag(env, &cursor, pending_column)?;
        let extra = env.call_method(&cursor, "moveToNext", "()Z", &[])?.z()?;
        Ok(id == Some(expected_id) && trashed && !pending && !extra)
    })();
    if read.is_err() {
        clear(env);
    }
    if env.call_method(&cursor, "close", "()V", &[]).is_err() {
        clear(env);
    }
    read
}

fn trash_inner(
    env: &mut JNIEnv<'_>,
    ctx: ndk_context::AndroidContext,
    item: &Item,
    expected_id: i64,
) -> nsh::jni::errors::Result<bool> {
    let sdk = sdk_int(env);
    if sdk < 30 || !is_external_storage_manager(env) {
        return Ok(false);
    }
    let context = context_obj(ctx);
    let Some(resolver) = resolver_for(env, &context) else {
        return Ok(false);
    };
    let Some((uri, authority)) = parse_content_uri(env, &item.id) else {
        return Ok(false);
    };
    if authority != MEDIA_AUTHORITY {
        return Ok(false);
    }
    let columns = projection_for(sdk);
    let projection = string_array(env, &columns)?;
    let null = JObject::null();
    let cursor = env
        .call_method(
            &resolver,
            "query",
            QUERY_SIG,
            &[
                JValue::Object(&uri),
                JValue::Object(&projection),
                JValue::Object(&null),
                JValue::Object(&null),
                JValue::Object(&null),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(false);
    }
    let read = (|| -> nsh::jni::errors::Result<Option<Row>> {
        let indexes = column_indexes(env, &cursor, sdk)?;
        if indexes.id < 0
            || indexes.name < 0
            || indexes.location < 0
            || indexes.generation_modified < 0
        {
            return Ok(None);
        }
        if !env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()? {
            return Ok(None);
        }
        let row = env.with_local_frame(32, |env| {
            read_row_with_uri(env, &cursor, &indexes, sdk, expected_id, item.id.clone())
        })?;
        if row.is_some() && env.call_method(&cursor, "moveToNext", "()Z", &[])?.z()? {
            return Ok(None);
        }
        Ok(row)
    })();
    if read.is_err() {
        clear(env);
    }
    if env.call_method(&cursor, "close", "()V", &[]).is_err() {
        clear(env);
    }
    let Some(row) = read? else {
        return Ok(false);
    };
    if row.is_trashed || row.is_pending {
        return Ok(false);
    }
    if row.to_item(sdk) != *item {
        return Ok(false);
    }
    let Some((selection, args)) = trash_where(&row, expected_id) else {
        return Ok(false);
    };
    let values = env.new_object("android/content/ContentValues", "()V", &[])?;
    let key = env.new_string("is_trashed")?;
    let one = env
        .call_static_method(
            "java/lang/Integer",
            "valueOf",
            "(I)Ljava/lang/Integer;",
            &[JValue::Int(1)],
        )?
        .l()?;
    env.call_method(
        &values,
        "put",
        "(Ljava/lang/String;Ljava/lang/Integer;)V",
        &[JValue::Object(&key), JValue::Object(&one)],
    )?;
    let selection_value = env.new_string(selection)?;
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let arg_array = string_array(env, &arg_refs)?;
    let updated = env
        .call_method(
            &resolver,
            "update",
            UPDATE_SIG,
            &[
                JValue::Object(&uri),
                JValue::Object(&values),
                JValue::Object(&selection_value),
                JValue::Object(&arg_array),
            ],
        )?
        .i()?;
    if updated != 1 {
        return Ok(false);
    }
    verify_trashed(env, &resolver, expected_id)
}

/// Moves one exact scanned item to the system MediaStore trash on API 30+
/// with all-files access. Returns false without changing anything unless the
/// item still matches, the atomic conditional update affects one row, and
/// a MATCH_INCLUDE query confirms that row is trashed and not pending.
pub fn trash(item: &Item) -> bool {
    let Some(expected_id) = media_id_from_uri(&item.id) else {
        return false;
    };
    if item.capability != Capability::Trash {
        return false;
    }
    let sdk = with_env_quiet(sdk_int).unwrap_or(0);
    if sdk < 30 || !granted() {
        return false;
    }
    let Some(ctx) = android_context() else {
        return false;
    };
    with_env_quiet(|env| {
        match env.with_local_frame(128, |env| -> nsh::jni::errors::Result<bool> {
            trash_inner(env, ctx, item, expected_id)
        }) {
            Ok(value) => value,
            Err(_) => {
                clear(env);
                false
            }
        }
    })
    .unwrap_or(false)
}
