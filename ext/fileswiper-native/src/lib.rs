use nsh_core::prelude::*;
use review::Review;
use std::sync::{Arc, Mutex};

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
        }
    }

    /// Applies one command to the displayed revision and returns a sanitized view.
    pub async fn run(
        this: Instance<Self>,
        revision: u32,
        request: String,
    ) -> Result<String, String> {
        let handle = this.with(|library| library.state.clone());
        blocking(move || {
            let mut state = handle.lock().map_err(|_| "storage")?;
            let zone = "UTC";
            if request != "load" {
                if revision != state.revision {
                    return Err("stale".into());
                }
                let mut next = state.clone();
                next.revision = revision.checked_add(1).ok_or("revision")?;
                next.apply(serde_json::from_str(&request).map_err(|_| "command")?, zone)?;
                *state = next;
            }
            Ok(state.view(zone).to_string())
        })
        .await
        .map_err(|_| "worker")?
    }
}
