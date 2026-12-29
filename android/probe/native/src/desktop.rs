//! Non-Android stubs so the probe crate and its pure unit tests compile on the host.

use crate::model::*;

const ONLY_ANDROID: &str = "android_only";

pub fn runtime_info() -> Result<RuntimeDto, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn permission_state(_permission: &str) -> Result<String, String> {
    Err(ONLY_ANDROID.to_string())
}

pub async fn request_permissions(_permissions: &[&'static str]) -> Result<Vec<String>, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn list_fixtures() -> Result<Vec<ItemDto>, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn get_item(_id: i64) -> Result<ItemDto, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn thumbnail_for_media(_id: i64, _max_px: i32) -> Result<ThumbDto, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn prepare_trash(_token: &str, _ids: &[i64]) -> Result<(), String> {
    Err(ONLY_ANDROID.to_string())
}

#[allow(dead_code)]
pub fn abandon_trash(_token: &str) {}

pub async fn launch_trash(_token: &str) -> Result<(), String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn take_trash_outcome(_token: &str) -> Result<OutcomeDto, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn read_journal() -> Result<String, String> {
    Err(ONLY_ANDROID.to_string())
}

pub fn write_journal(_json: &str) -> Result<(), String> {
    Err(ONLY_ANDROID.to_string())
}

pub async fn pick_document() -> Result<DocPick, String> {
    Err(ONLY_ANDROID.to_string())
}
