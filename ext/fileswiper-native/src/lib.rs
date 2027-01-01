use nsh_core::prelude::*;
use review::Review;
use std::sync::{Arc, Mutex};

#[cfg(target_os = "android")]
mod android;
pub mod catalog;
#[cfg(test)]
mod fixtures;
#[cfg(any(target_os = "android", test))]
mod folder;
pub mod ledger;
pub mod model;
pub mod review;
pub mod store;

#[native_module("fileswiper-native")]
fn native(registry: &mut Registry) {
    registry.class::<Library>();
}

/// The active device or manual selection. Only playback needs a media URI.
#[class]
#[derive(Default)]
pub struct Library {
    state: Arc<Mutex<Review>>,
}

#[class]
impl Library {
    /// Opens an empty session. Loading never launches a permission prompt.
    pub fn new() -> Self {
        Self::default()
    }

    /// Serializes commands against the currently displayed revision.
    pub async fn run(
        this: Instance<Self>,
        revision: u32,
        request: String,
    ) -> Result<String, String> {
        let handle = this.with(|library| library.state.clone());
        #[cfg(target_os = "android")]
        {
            let mut picked = None;
            let mut command = request.as_str();
            let request_device = command == "request";
            if request_device {
                android::device::request().await?;
                command = "load";
            } else if command == "pick" {
                picked = Some(android::pick("document".into()).await?);
                command = "load";
            } else if let Some((action @ ("viewer" | "folder"), id)) = command.split_once(':') {
                let (item, device) = {
                    let state = handle.try_lock().map_err(|_| "busy")?;
                    if revision != state.revision {
                        return Err("stale".into());
                    }
                    (
                        state.item(id.parse().map_err(|_| "index")?)?.clone(),
                        state.device,
                    )
                };
                if action == "folder" {
                    android::open_folder(item, device).await?;
                } else {
                    android::open_in_viewer(item, device).await?;
                }
                command = "load";
            }
            let command = command.to_owned();
            blocking(move || {
                let mut state = handle.lock().map_err(|_| "busy")?;
                let zone = android::zone();
                let db = store::Store::open(
                    &android::private_dir()
                        .ok_or("storage")?
                        .join("fileswiper.db"),
                )?;
                let granted = android::device::granted();
                let mut next;
                if command == "load" {
                    let mut device = state.load_device(
                        granted,
                        request_device,
                        picked.as_ref().is_some_and(|files| !files.is_empty()),
                    );
                    if device && !request_device && state.revision == 0 {
                        let manual = db.read::<Review>("selected")?;
                        if !manual.items.is_empty()
                            && manual.last_used > db.read::<Review>("device")?.last_used
                        {
                            device = false;
                        }
                    }
                    let scope = if device { "device" } else { "selected" };
                    if !granted {
                        db.forget("device")?;
                    }
                    next = db.read::<Review>(scope)?;
                    let files = if device {
                        android::device::scan()?
                    } else {
                        let mut rows = picked.unwrap_or_default();
                        rows.extend(android::refresh_checked(&next.items).ok_or("provider")?);
                        rows
                    };
                    next.replace(files, device, &zone);
                    if !request_device {
                        next.restore_review(&state, &zone);
                    }
                } else {
                    if revision != state.revision {
                        return Err("stale".into());
                    }
                    if state.device && !granted {
                        db.forget("device")?;
                        *state = Review::default();
                        return Err("revoked".into());
                    }
                    next = state.clone();
                    if command == "disconnect" && !state.device {
                        next.replace(Vec::new(), false, &zone);
                    } else {
                        next.apply(
                            serde_json::from_str(&command).map_err(|_| "command")?,
                            &zone,
                        )?;
                    }
                }
                let source = if next.device { "device" } else { "selected" };
                next.last_used = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                save(&db, source, &mut next)?;
                if command == "disconnect" {
                    android::disconnect(&state.items);
                }
                let result = if next.pending() {
                    // The exact reviewed set is durable before the first system write.
                    *state = next.clone();
                    let counts = next.commit_trash(android::device::trash, &zone);
                    save(&db, source, &mut next)?;
                    Some(counts)
                } else {
                    None
                };
                *state = next;
                let mut view = state.view(&zone);
                if let Some((confirmed, failed)) = result {
                    view["confirmed"] = confirmed.into();
                    view["failed"] = failed.into();
                }
                Ok(view.to_string())
            })
            .await
            .map_err(|_| "worker")?
        }
        #[cfg(not(target_os = "android"))]
        {
            let mut state = handle.lock().map_err(|_| "busy")?;
            if request == "load" {
                state.replace(Vec::new(), false, "UTC");
            } else if revision == state.revision {
                return Err("android".into());
            } else {
                return Err("stale".into());
            }
            Ok(state.view("UTC").to_string())
        }
    }

    /// Summarizes each period with revision-scoped preview candidates.
    pub async fn periods(this: Instance<Self>, revision: u32) -> Result<String, String> {
        let handle = this.with(|library| library.state.clone());
        blocking(move || {
            let state = handle.lock().map_err(|_| "busy")?;
            if revision != state.revision {
                return Err("stale".into());
            }
            #[cfg(target_os = "android")]
            let zone = android::zone();
            #[cfg(not(target_os = "android"))]
            let zone = "UTC";
            serde_json::to_string(&state.periods(zone.as_ref())).map_err(|_| "periods".into())
        })
        .await
        .map_err(|_| "worker")?
    }

    /// A bounded thumbnail or text excerpt for the swipe card.
    pub async fn preview(this: Instance<Self>, revision: u32, index: u32) -> Option<String> {
        read_file(this, revision, index, None).await
    }

    /// Plays a manually selected document inside the Android activity.
    pub async fn play_selected(this: Instance<Self>, revision: u32, index: u32) -> bool {
        #[cfg(target_os = "android")]
        {
            let item = this.with(|library| {
                let state = library.state.try_lock().ok()?;
                if state.device || state.revision != revision {
                    return None;
                }
                state.item(index as usize).ok().cloned()
            });
            let Some(item) = item else { return false };
            android::play_selected(item).await
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = (this, revision, index);
            false
        }
    }

    /// Reads a viewer page or validates the current file for native playback.
    pub async fn inspect(
        this: Instance<Self>,
        revision: u32,
        index: u32,
        page: u32,
    ) -> Option<String> {
        read_file(this, revision, index, Some(page)).await
    }
}

async fn read_file(
    this: Instance<Library>,
    revision: u32,
    index: u32,
    page: Option<u32>,
) -> Option<String> {
    let handle = this.with(|library| library.state.clone());
    blocking(move || {
        let (item, device) = {
            let state = handle.lock().ok()?;
            if revision != state.revision {
                return None;
            }
            (state.item(index as usize).ok()?.clone(), state.device)
        };
        #[cfg(target_os = "android")]
        return android::preview(&item, device, page);
        #[cfg(not(target_os = "android"))]
        {
            let _ = (item, device, page);
            None
        }
    })
    .await
    .ok()
    .flatten()
}

#[cfg(target_os = "android")]
fn save(db: &store::Store, scope: &str, state: &mut Review) -> Result<(), String> {
    let old = state.revision;
    state.revision = old.checked_add(1).ok_or("revision")?;
    db.save(scope, old, state)
}
