use nsh_core::prelude::*;
use review::Review;
use std::sync::{Arc, Mutex};

#[cfg(target_os = "android")]
mod android;

pub mod catalog;
pub mod fixtures;
pub mod ledger;
pub mod model;
pub mod review;
pub mod store;

#[native_module("fileswiper-native")]
fn native(registry: &mut Registry) {
    registry.class::<Library>();
}

/// One isolated review library. Only display metadata crosses the bridge.
#[class]
pub struct Library {
    state: Arc<Mutex<Review>>,
    #[cfg(target_os = "android")]
    mode: String,
}

#[class]
impl Library {
    /// Creates a three-card exercise, a sample library, or the selected files library.
    pub fn new(mode: String) -> Self {
        let state = match mode.as_str() {
            "practice" => Review::samples(3),
            "demo" => Review::samples(20),
            _ => Review::default(),
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            #[cfg(target_os = "android")]
            mode,
        }
    }

    /// Applies one command to the displayed revision and returns a sanitized view.
    pub async fn run(
        this: Instance<Self>,
        revision: u32,
        request: String,
    ) -> Result<String, String> {
        let handle = this.with(|library| library.state.clone());
        #[cfg(target_os = "android")]
        let mode = this.with(|library| library.mode.clone());
        #[cfg(target_os = "android")]
        let request = if let Some(id) = request.strip_prefix("viewer:") {
            if mode != "selected" {
                return Err("source".into());
            }
            let index: usize = id.parse().map_err(|_| "index")?;
            let item = {
                let state = handle.try_lock().map_err(|_| "busy")?;
                if revision != state.revision {
                    return Err("stale".into());
                }
                state.items.get(index).ok_or("missing")?.clone()
            };
            android::open_in_viewer(item).await?;
            "load".to_owned()
        } else {
            request
        };
        #[cfg(target_os = "android")]
        let picked = match request.strip_prefix("pick:") {
            Some(family) if mode == "selected" => Some(android::pick(family.into()).await?),
            _ => None,
        };
        blocking(move || {
            let mut state = handle.lock().map_err(|_| "storage")?;
            #[cfg(target_os = "android")]
            let zone = android::zone();
            #[cfg(not(target_os = "android"))]
            let zone = String::from("UTC");
            #[cfg(target_os = "android")]
            let db = if mode == "practice" {
                None
            } else {
                let path = android::private_dir()
                    .ok_or("storage")?
                    .join("fileswiper.db");
                Some(store::Store::open(&path)?)
            };
            if request == "load" {
                #[cfg(target_os = "android")]
                if let Some(db) = &db {
                    let mut loaded: Review = db.read(&mode)?;
                    if mode == "demo" && loaded.revision == 0 {
                        loaded = Review::samples(20);
                    }
                    loaded.recover();
                    if mode == "selected" {
                        let rows = android::refresh(&loaded.items);
                        if rows != loaded.items {
                            let old = loaded.revision;
                            loaded.replace_selected(rows);
                            loaded.revision = old.checked_add(1).ok_or("revision")?;
                            db.save(&mode, old, &loaded)?;
                        }
                    }
                    *state = loaded;
                }
                return Ok(state.view(&zone).to_string());
            }
            if revision != state.revision {
                return Err("stale".into());
            }
            let mut next = state.clone();
            let updated = revision.checked_add(1).ok_or("revision")?;
            match request.as_str() {
                #[cfg(target_os = "android")]
                "disconnect" if mode == "selected" => next = Review::default(),
                #[cfg(target_os = "android")]
                _ if picked.is_some() => {
                    let mut rows = picked.unwrap_or_default();
                    rows.extend(android::refresh(&state.items));
                    next.replace_selected(rows);
                }
                _ => {
                    next.revision = updated;
                    next.apply(
                        serde_json::from_str(&request).map_err(|_| "command")?,
                        &zone,
                    )?;
                }
            }
            next.revision = updated;
            #[cfg(target_os = "android")]
            if let Some(db) = db {
                db.save(&mode, revision, &next)?;
                if request == "disconnect" {
                    android::disconnect(&state.items);
                }
            }
            *state = next;
            Ok(state.view(&zone).to_string())
        })
        .await
        .map_err(|_| "worker")?
    }

    /// Returns a bounded preview for the card at this revision, never the original URI.
    pub async fn preview(this: Instance<Self>, revision: u32, index: u32) -> Option<String> {
        let handle = this.with(|library| library.state.clone());
        blocking(move || {
            let item = {
                let state = handle.lock().ok()?;
                if state.revision != revision {
                    return None;
                }
                state.items.get(index as usize)?.clone()
            };
            if item.capability != model::Capability::ViewOnly {
                return None;
            }
            #[cfg(target_os = "android")]
            return android::preview(&item);
            #[cfg(not(target_os = "android"))]
            None
        })
        .await
        .ok()
        .flatten()
    }
}
