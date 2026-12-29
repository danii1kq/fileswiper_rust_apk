//! FileSwiper phase 0 Android boundary probe (debug-only, isolated app id).
//!
//! TypeScript sees [`Probe`] and its typed capabilities. Android JNI, NSH permissions
//! and NSH activity helpers live in `android.rs`; the decision table, fixture guards
//! and journal model live in `model.rs` and are unit tested on the host.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::*;

#[allow(dead_code)]
mod model;

#[cfg(target_os = "android")]
#[path = "android.rs"]
mod platform;
#[cfg(not(target_os = "android"))]
#[path = "desktop.rs"]
mod platform;

use model::*;

#[native_module("fileswiper-probe")]
fn native(registry: &mut Registry) {
    registry
        .class::<Probe>()
        .class::<BootstrapInfo>()
        .class::<AccessCapability>()
        .class::<MediaCapability>()
        .class::<DraftReview>()
        .class::<TrashOutcome>()
        .class::<SafCapability>();
}

struct Session {
    selected: Option<ItemDto>,
    draft: Option<ItemDto>,
}

impl Session {
    const EMPTY: Self = Self {
        selected: None,
        draft: None,
    };
}

static SESSION: Mutex<Session> = Mutex::new(Session::EMPTY);
static COUNTER: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn clear_draft() {
    let mut session = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    session.draft = None;
}

fn load_journal() -> Result<Journal, String> {
    let raw = platform::read_journal()?;
    Journal::parse(&raw).map_err(|e| e.to_string())
}

fn save_journal(journal: &Journal) -> Result<(), String> {
    let json = journal.to_json().map_err(|e| e.to_string())?;
    platform::write_journal(&json)
}

fn item_label(item: &ItemDto) -> String {
    format!("{} (MediaStore id {})", item.display_name, item.id)
}

fn item_detail(item: &ItemDto) -> String {
    format!(
        "collection=images, volume={}, id={}, size={} bytes, dateModified={}, generationModified={}, mediaVersion={}, owner={}, mime={}, relativePath={}",
        item.volume,
        item.id,
        item.size,
        item.date_modified,
        item.generation_modified,
        item.media_version,
        item.owner,
        item.mime,
        item.relative_path
    )
}

fn classify_primary(state: &str, name: &str) -> (String, String) {
    match state {
        "default" => (
            "not_requested".to_string(),
            format!("{name} is not granted yet; request it from a user tap"),
        ),
        "denied" => (
            "denied".to_string(),
            format!("{name} is denied; Android may only grant it in system settings"),
        ),
        "undeclared" => (
            "undeclared".to_string(),
            format!("{name} is not declared in the merged manifest"),
        ),
        _ => (
            "unknown".to_string(),
            format!("{name} state is unavailable"),
        ),
    }
}

fn read_access(rt: &RuntimeDto) -> (String, String) {
    if !rt.supported {
        return (
            "unsupported".to_string(),
            "Probe needs the probe app id on Android 11 (API 30) or newer".to_string(),
        );
    }
    if rt.sdk >= 33 {
        let primary = platform::permission_state("android.permission.READ_MEDIA_IMAGES")
            .unwrap_or_else(|_| "unknown".to_string());
        let selected = if rt.sdk >= 34 {
            platform::permission_state("android.permission.READ_MEDIA_VISUAL_USER_SELECTED")
                .unwrap_or_else(|_| "unknown".to_string())
        } else {
            "not_applicable".to_string()
        };
        if primary == "granted" {
            (
                "granted_full".to_string(),
                format!("READ_MEDIA_IMAGES granted (visual user selected: {selected})"),
            )
        } else if rt.sdk >= 34 && selected == "granted" {
            (
                "granted_partial".to_string(),
                "Partial visual access: only user-selected items are visible; re-query on every return"
                    .to_string(),
            )
        } else {
            classify_primary(&primary, "READ_MEDIA_IMAGES")
        }
    } else {
        let primary = platform::permission_state("android.permission.READ_EXTERNAL_STORAGE")
            .unwrap_or_else(|_| "unknown".to_string());
        if primary == "granted" {
            (
                "granted_full".to_string(),
                "READ_EXTERNAL_STORAGE granted".to_string(),
            )
        } else {
            classify_primary(&primary, "READ_EXTERNAL_STORAGE")
        }
    }
}

fn observe_state(id: i64) -> (ObservedState, String) {
    match platform::runtime_info() {
        Ok(rt) if rt.supported => {}
        _ => {
            return (
                ObservedState::Unknown,
                "Probe runtime is unsupported or the helper is unavailable.".to_string(),
            );
        }
    }
    match platform::get_item(id) {
        Ok(item) => {
            let observed = observed_from_item(&item);
            let detail = if item.found && item.owned {
                format!(
                    "Row is owned by {}; trashed={}, pending={}.",
                    item.owner, item.trashed, item.pending
                )
            } else {
                "Frozen row is not visible as a test fixture.".to_string()
            };
            (observed, detail)
        }
        Err(error) => (
            ObservedState::AccessLost,
            format!("MediaStore requery failed: {error}."),
        ),
    }
}

/// Reconciles a persisted pending request using only observable state. It never calls
/// prepareTrash, launch_trash or any coordinator method that could open a prompt.
async fn recover_inner() -> TrashOutcome {
    let mut journal = match load_journal() {
        Ok(journal) => journal,
        Err(error) => {
            return TrashOutcome {
                present: true,
                decision: "unresolved".to_string(),
                callback: "interrupted".to_string(),
                observed: "unknown".to_string(),
                summary: "Journal could not be read; no replay was attempted".to_string(),
                detail: format!("Journal error: {error}."),
                recovered: true,
                request_id: String::new(),
            };
        }
    };
    let Some(pending) = journal.pending.clone() else {
        return match journal.last {
            Some(last) => TrashOutcome {
                present: true,
                decision: last.decision.as_str().to_string(),
                callback: last.callback.as_str().to_string(),
                observed: last.observed.as_str().to_string(),
                summary: format!("No pending request. Last result: {}", last.summary),
                detail: format!(
                    "Last request {} ({}); recovered={}.",
                    last.request_id, last.identity.display_name, last.recovered
                ),
                recovered: last.recovered,
                request_id: last.request_id,
            },
            None => TrashOutcome {
                present: false,
                decision: "unchanged".to_string(),
                callback: "missing".to_string(),
                observed: "unknown".to_string(),
                summary: "No pending or recorded trash request".to_string(),
                detail: "Mark an intent and continue from review to create one.".to_string(),
                recovered: false,
                request_id: String::new(),
            },
        };
    };

    let (observed, observed_detail) = observe_state(pending.identity.id);
    let rec = reconcile(CallbackKind::Interrupted, observed);
    let mut detail = format!(
        "No replay was sent. Frozen request {} was reconciled from observable state {}.",
        pending.request_id,
        observed.as_str()
    );
    if !observed_detail.is_empty() {
        detail.push(' ');
        detail.push_str(&observed_detail);
    }
    let record = FinalRecord {
        request_id: pending.request_id.clone(),
        identity: pending.identity.clone(),
        callback: CallbackKind::Interrupted,
        observed,
        decision: rec.decision,
        recovered: true,
        summary: rec.summary.clone(),
        updated_at_ms: now_ms(),
    };
    journal.pending = None;
    journal.last = Some(record.clone());
    if let Err(error) = save_journal(&journal) {
        detail.push_str(&format!(" Journal update failed: {error}."));
    }
    TrashOutcome {
        present: true,
        decision: rec.decision.as_str().to_string(),
        callback: CallbackKind::Interrupted.as_str().to_string(),
        observed: observed.as_str().to_string(),
        summary: rec.summary,
        detail,
        recovered: true,
        request_id: pending.request_id,
    }
}

async fn continue_trash_inner() -> TrashOutcome {
    let draft = {
        let session = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        session.draft.clone()
    };
    let Some(draft) = draft else {
        return TrashOutcome {
            present: false,
            decision: "unresolved".to_string(),
            callback: "rejected".to_string(),
            observed: "unknown".to_string(),
            summary: "Mark an intent first; nothing was sent".to_string(),
            detail: "No draft intent exists.".to_string(),
            recovered: false,
            request_id: String::new(),
        };
    };

    let rt = match platform::runtime_info() {
        Ok(rt) => rt,
        Err(error) => {
            clear_draft();
            return TrashOutcome::pre_launch(
                "unresolved",
                &format!("Helper unavailable before launch: {error}. Nothing was sent."),
            );
        }
    };
    if !rt.supported {
        clear_draft();
        return TrashOutcome::pre_launch(
            "unsupported",
            "Trash request unsupported: the probe needs Android 11+ and the probe app id. Nothing was sent.",
        );
    }

    // Re-resolve the exact candidate before the system prompt.
    let live = match platform::get_item(draft.id) {
        Ok(item) => item,
        Err(error) => {
            clear_draft();
            return TrashOutcome::pre_launch(
                "unresolved",
                &format!(
                    "Could not re-resolve the fixture before launch ({error}); nothing was sent."
                ),
            );
        }
    };
    if !live.found || !is_eligible_fixture(&live) || live.id != draft.id {
        clear_draft();
        let observed = if !live.found || !live.owned {
            ObservedState::Missing
        } else if live.trashed {
            ObservedState::Trashed
        } else if live.pending {
            ObservedState::Unknown
        } else {
            ObservedState::Present
        };
        let rec = reconcile(CallbackKind::Changed, observed);
        return TrashOutcome {
            present: true,
            decision: rec.decision.as_str().to_string(),
            callback: CallbackKind::Changed.as_str().to_string(),
            observed: observed.as_str().to_string(),
            summary: "Fixture changed or is no longer a live probe fixture; review again, nothing was sent".to_string(),
            detail: "The exact candidate changed before confirmation; no system prompt was opened.".to_string(),
            recovered: false,
            request_id: String::new(),
        };
    }
    let draft_identity = FrozenIdentity::from_item(&draft);
    if !draft_identity.matches_item(&live) {
        clear_draft();
        let rec = reconcile(CallbackKind::Changed, ObservedState::Present);
        return TrashOutcome {
            present: true,
            decision: rec.decision.as_str().to_string(),
            callback: CallbackKind::Changed.as_str().to_string(),
            observed: ObservedState::Present.as_str().to_string(),
            summary: "Fixture name, size, date or version changed after marking; review again, nothing was sent".to_string(),
            detail: "The frozen identity no longer matches MediaStore.".to_string(),
            recovered: false,
            request_id: String::new(),
        };
    }
    if let Err(code) = validate_batch(&[live.id]) {
        clear_draft();
        return TrashOutcome::pre_launch(
            "unresolved",
            &format!("Frozen id failed batch validation ({code}); nothing was sent."),
        );
    }

    let mut journal = match load_journal() {
        Ok(journal) => journal,
        Err(error) => {
            clear_draft();
            return TrashOutcome::pre_launch(
                "unresolved",
                &format!("Journal unreadable ({error}); nothing was sent."),
            );
        }
    };
    if journal.pending.is_some() {
        return TrashOutcome::pre_launch(
            "unresolved",
            "A pending request already exists in the journal; recover it before starting another. Nothing was sent.",
        );
    }

    let identity = FrozenIdentity::from_item(&live);
    let token = make_request_id(now_ms() as u128, COUNTER.fetch_add(1, Ordering::Relaxed));
    if validate_token(&token).is_err() {
        clear_draft();
        return TrashOutcome::pre_launch(
            "unresolved",
            "Could not build a valid request id; nothing was sent.",
        );
    }

    // Pending state is persisted before any coordinator call or prompt.
    journal.pending = Some(PendingRecord {
        request_id: token.clone(),
        identity: identity.clone(),
        frozen_at_ms: now_ms(),
    });
    if let Err(error) = save_journal(&journal) {
        journal.pending = None;
        return TrashOutcome::pre_launch(
            "unresolved",
            &format!("Could not persist pending state ({error}); nothing was sent."),
        );
    }

    let (callback, mut detail) = if let Err(code) = platform::prepare_trash(&token, &[live.id]) {
        (
            CallbackKind::Rejected,
            format!("Request rejected before launching: {code}."),
        )
    } else if let Err(error) = platform::launch_trash(&token).await {
        let callback = match platform::take_trash_outcome(&token) {
            Ok(outcome) => CallbackKind::from_helper_status(&outcome.status),
            Err(_) => CallbackKind::Abandoned,
        };
        (callback, format!("Helper launch failed: {error}."))
    } else {
        match platform::take_trash_outcome(&token) {
            Ok(outcome) => {
                let callback = CallbackKind::from_helper_status(&outcome.status);
                let status = if outcome.status.is_empty() {
                    "unresolved"
                } else {
                    &outcome.status
                };
                let detail = format!(
                    "Helper outcome {} (resultCode {}){}.",
                    status,
                    outcome.result_code,
                    if outcome.detail.is_empty() {
                        String::new()
                    } else {
                        format!(", {}", outcome.detail)
                    }
                );
                (callback, detail)
            }
            Err(error) => (
                CallbackKind::Unresolved,
                format!("Helper outcome unavailable: {error}."),
            ),
        }
    };

    let (observed, observed_detail) = if callback == CallbackKind::Rejected {
        (
            ObservedState::Present,
            "Row was present immediately before the rejected launch.".to_string(),
        )
    } else {
        observe_state(live.id)
    };
    let rec = reconcile(callback, observed);
    detail.push_str(&format!(
        " Reconcile: callback={}, observed={}.",
        callback.as_str(),
        observed.as_str()
    ));
    if !observed_detail.is_empty() {
        detail.push(' ');
        detail.push_str(&observed_detail);
    }

    let record = FinalRecord {
        request_id: token.clone(),
        identity,
        callback,
        observed,
        decision: rec.decision,
        recovered: rec.recovered,
        summary: rec.summary.clone(),
        updated_at_ms: now_ms(),
    };
    journal.pending = None;
    journal.last = Some(record);
    if let Err(error) = save_journal(&journal) {
        detail.push_str(&format!(" Journal update failed: {error}."));
    }
    clear_draft();

    TrashOutcome {
        present: true,
        decision: rec.decision.as_str().to_string(),
        callback: callback.as_str().to_string(),
        observed: observed.as_str().to_string(),
        summary: rec.summary,
        detail,
        recovered: rec.recovered,
        request_id: token,
    }
}

// ---------------------------------------------------------------------------
// Typed capabilities returned to TSX
// ---------------------------------------------------------------------------

/// Result of a probe method shown on the two-button test surface.
#[class]
#[derive(Default)]
pub struct Probe;

#[class]
impl Probe {
    /// Creates the isolated integration probe.
    pub fn new() -> Self {
        Probe
    }

    /// Reads runtime, access and journal status. Recovers an interrupted pending request
    /// from observable state without replaying it.
    pub async fn bootstrap(this: Instance<Self>) -> Result<BootstrapInfo, String> {
        let _ = &this;
        let rt = match platform::runtime_info() {
            Ok(rt) => rt,
            Err(error) => {
                return Ok(BootstrapInfo {
                    runtime_summary: format!("Helper AAR unavailable: {error}"),
                    supported: false,
                    sdk: 0,
                    package_matches_probe: false,
                    fixture_owner: String::new(),
                    access_status: "helper_unavailable".to_string(),
                    access_detail: "ProbeInitProvider or ProbeBridge is not ready".to_string(),
                    recovery_present: false,
                    recovery_decision: "unsupported".to_string(),
                    recovery_callback: "missing".to_string(),
                    recovery_observed: "unknown".to_string(),
                    recovery_summary: "No probe operations".to_string(),
                });
            }
        };
        if !rt.supported {
            let summary = if !rt.package_matches_probe {
                format!(
                    "Refusing to run: package {} is not the probe id {}",
                    rt.package, PROBE_PACKAGE
                )
            } else {
                format!(
                    "Probe requires Android 11 (API 30) or newer; this device reports API {}",
                    rt.sdk
                )
            };
            return Ok(BootstrapInfo {
                runtime_summary: summary,
                supported: false,
                sdk: rt.sdk,
                package_matches_probe: rt.package_matches_probe,
                fixture_owner: FIXTURE_OWNER.to_string(),
                access_status: "unsupported".to_string(),
                access_detail: "Not the probe package or API below 30".to_string(),
                recovery_present: false,
                recovery_decision: "unsupported".to_string(),
                recovery_callback: "missing".to_string(),
                recovery_observed: "unknown".to_string(),
                recovery_summary: "No probe operations".to_string(),
            });
        }
        let (access_status, access_detail) = read_access(&rt);
        let recovery = recover_inner().await;
        let runtime_summary = format!(
            "Android {} (API {}) on {}; package {}; fixture owner {}; fixture folder {}; batch limit {}; thumbnail bound {} px",
            rt.release,
            rt.sdk,
            rt.device,
            rt.package,
            FIXTURE_OWNER,
            FIXTURE_DIR,
            rt.max_batch,
            rt.thumb_bound_px
        );
        Ok(BootstrapInfo {
            runtime_summary,
            supported: true,
            sdk: rt.sdk,
            package_matches_probe: rt.package_matches_probe,
            fixture_owner: FIXTURE_OWNER.to_string(),
            access_status,
            access_detail,
            recovery_present: recovery.present,
            recovery_decision: recovery.decision,
            recovery_callback: recovery.callback,
            recovery_observed: recovery.observed,
            recovery_summary: recovery.summary,
        })
    }

    /// Re-reads the actual permission state without prompting.
    pub async fn refresh_access(this: Instance<Self>) -> AccessCapability {
        let _ = &this;
        match platform::runtime_info() {
            Ok(rt) => {
                let (status, detail) = read_access(&rt);
                AccessCapability {
                    status,
                    detail,
                    permission: if rt.sdk >= 33 {
                        "READ_MEDIA_IMAGES".to_string()
                    } else {
                        "READ_EXTERNAL_STORAGE".to_string()
                    },
                    sdk: rt.sdk,
                }
            }
            Err(error) => AccessCapability {
                status: "helper_unavailable".to_string(),
                detail: format!("Helper AAR unavailable: {error}"),
                permission: String::new(),
                sdk: 0,
            },
        }
    }

    /// Requests only the minimum media read permission from a user tap and re-reads the
    /// actual state afterwards (full, partial, denied or not requested).
    pub async fn grant_access(this: Instance<Self>) -> Result<AccessCapability, String> {
        let _ = &this;
        let rt = platform::runtime_info()?;
        if !rt.supported {
            return Ok(AccessCapability {
                status: "unsupported".to_string(),
                detail: "Probe needs the probe app id on Android 11+".to_string(),
                permission: String::new(),
                sdk: rt.sdk,
            });
        }
        let names: &[&'static str] = if rt.sdk >= 34 {
            &[
                "android.permission.READ_MEDIA_IMAGES",
                "android.permission.READ_MEDIA_VISUAL_USER_SELECTED",
            ]
        } else if rt.sdk >= 33 {
            &["android.permission.READ_MEDIA_IMAGES"]
        } else {
            &["android.permission.READ_EXTERNAL_STORAGE"]
        };
        let _ = platform::request_permissions(names).await?;
        let (status, detail) = read_access(&rt);
        Ok(AccessCapability {
            status,
            detail,
            permission: if rt.sdk >= 33 {
                "READ_MEDIA_IMAGES".to_string()
            } else {
                "READ_EXTERNAL_STORAGE".to_string()
            },
            sdk: rt.sdk,
        })
    }

    /// Finds synthetic PNG fixtures from the fixture app in
    /// Pictures/FileSwiperProbe/, selects one original MediaStore item, reads its identity
    /// and version evidence, and renders a bounded thumbnail as a data URL.
    pub async fn prepare_fixture(this: Instance<Self>) -> Result<MediaCapability, String> {
        let _ = &this;
        let rt = platform::runtime_info()?;
        if !rt.supported {
            return Ok(MediaCapability {
                ready: false,
                item_label: String::new(),
                summary: "Probe fixture unsupported".to_string(),
                detail: "Probe needs the probe app id on Android 11+".to_string(),
                thumb_data_url: String::new(),
                thumb_width: 0,
                thumb_height: 0,
                thumb_bytes: 0,
                trash_supported: false,
            });
        }
        let items = platform::list_fixtures()?;
        let Some(candidate) = items.into_iter().find(is_eligible_fixture) else {
            return Ok(MediaCapability::not_ready(
                "No eligible probe fixture row was returned; nothing else was selected.",
            ));
        };
        let live = match platform::get_item(candidate.id) {
            Ok(item) => item,
            Err(error) => {
                return Ok(MediaCapability::not_ready(&format!(
                    "Could not re-query the fixture original: {error}"
                )));
            }
        };
        if !live.found || !is_eligible_fixture(&live) {
            return Ok(MediaCapability::not_ready(
                "Fixture row changed while preparing; tap again.",
            ));
        }
        let (thumb_data_url, thumb_width, thumb_height, thumb_bytes, thumb_note) =
            match platform::thumbnail_for_media(live.id, THUMB_BOUND_PX) {
                Ok(thumb) if thumb.ok => (
                    thumb.data_url,
                    thumb.width,
                    thumb.height,
                    thumb.bytes,
                    String::new(),
                ),
                Ok(_) => (
                    String::new(),
                    0,
                    0,
                    0,
                    " Thumbnail unavailable.".to_string(),
                ),
                Err(error) => (
                    String::new(),
                    0,
                    0,
                    0,
                    format!(" Thumbnail unavailable ({error})."),
                ),
            };
        {
            let mut session = SESSION.lock().unwrap_or_else(|e| e.into_inner());
            session.selected = Some(live.clone());
            session.draft = None;
        }
        Ok(MediaCapability {
            ready: true,
            item_label: item_label(&live),
            summary: format!(
                "Probe fixture {} is live and owned by {}",
                item_label(&live),
                live.owner
            ),
            detail: format!(
                "{}. Thumbnail bounded to {} px ({} bytes).{}",
                item_detail(&live),
                THUMB_BOUND_PX,
                thumb_bytes,
                thumb_note
            ),
            thumb_data_url,
            thumb_width,
            thumb_height,
            thumb_bytes,
            trash_supported: true,
        })
    }

    /// Records a local intent only. No system request is prepared or launched.
    pub fn mark_intent(&mut self) -> DraftReview {
        let mut session = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = session.selected.clone() else {
            return DraftReview {
                ready: false,
                headline: "No probe fixture selected".to_string(),
                detail: "Tap Prepare probe fixture first.".to_string(),
                can_continue: false,
            };
        };
        session.draft = Some(item.clone());
        DraftReview {
            ready: true,
            headline: format!("Marked locally: {}", item_label(&item)),
            detail: format!(
                "Local intent only; no system request yet. Exact file: {}.",
                item_detail(&item)
            ),
            can_continue: true,
        }
    }

    /// Clears the local draft; nothing system-side is touched.
    pub fn cancel_draft(&mut self) -> DraftReview {
        clear_draft();
        DraftReview {
            ready: false,
            headline: "Draft cleared".to_string(),
            detail: "No system request was sent.".to_string(),
            can_continue: false,
        }
    }

    /// Freezes the reviewed fixture, persists the pending journal record, launches the
    /// MediaStore trash PendingIntent through the non-exported helper AAR activity via
    /// NSH's activity helper, then reconciles the callback with observed MediaStore state.
    pub async fn continue_trash(this: Instance<Self>) -> TrashOutcome {
        let _ = &this;
        continue_trash_inner().await
    }

    /// Reconciles any interrupted pending request from observable state without replay.
    pub async fn recover_pending(this: Instance<Self>) -> TrashOutcome {
        let _ = &this;
        recover_inner().await
    }

    /// Opens ACTION_OPEN_DOCUMENT (read-only, no persistable grant) and reports document
    /// capability flags. Removal is always disabled for SAF in this probe.
    pub async fn pick_document_view_only(this: Instance<Self>) -> SafCapability {
        let _ = &this;
        let rt = match platform::runtime_info() {
            Ok(rt) => rt,
            Err(error) => {
                return SafCapability::refused(
                    "unsupported",
                    "SAF helper unavailable",
                    &format!("Helper AAR unavailable: {error}"),
                );
            }
        };
        if !rt.supported {
            return SafCapability::refused(
                "unsupported",
                "SAF probe unsupported",
                "Probe needs the probe app id on Android 11+",
            );
        }
        let pick = match platform::pick_document().await {
            Ok(pick) => pick,
            Err(error) => {
                return SafCapability::refused(
                    "failed",
                    "SAF picker failed",
                    &format!("Could not launch or read the document picker: {error}"),
                );
            }
        };
        if pick.cancelled {
            return SafCapability::refused(
                "cancelled",
                "Document selection cancelled",
                "No document grant was taken and nothing was read or removed.",
            );
        }
        if let Some(error) = pick.error {
            return SafCapability::refused(
                "error",
                "Document not readable",
                &format!("SAF helper reported: {error}"),
            );
        }
        let Some(doc) = pick.document else {
            return SafCapability::refused(
                "unsupported_uri",
                "Document not accepted",
                "The picker returned no document.",
            );
        };
        if !doc.accepted {
            let decision = if doc.decision.is_empty() {
                "unsupported_uri".to_string()
            } else {
                doc.decision.clone()
            };
            return SafCapability {
                accepted: false,
                decision: decision.clone(),
                title: "Document not accepted".to_string(),
                detail: format!(
                    "View-only inspection refused the selection ({decision}). No write or persistable grant was taken."
                ),
                removal_enabled: false,
                provider_allows_delete: false,
                read_only: true,
                virtual_doc: doc.virtual_doc,
                persistable_grant_taken: false,
                thumb_data_url: String::new(),
                thumb_width: 0,
                thumb_height: 0,
            };
        }
        let (thumb_data_url, thumb_width, thumb_height, thumb_note) = match pick.thumb {
            Some(thumb) if thumb.ok => (thumb.data_url, thumb.width, thumb.height, String::new()),
            Some(_) => (
                String::new(),
                0,
                0,
                " Thumbnail unavailable for this provider.".to_string(),
            ),
            None => (
                String::new(),
                0,
                0,
                if doc.mime.starts_with("image/") {
                    " Thumbnail unavailable for this provider.".to_string()
                } else {
                    " No image thumbnail for this MIME type.".to_string()
                },
            ),
        };
        let title = format!(
            "{} (view-only)",
            if doc.display_name.is_empty() {
                "Document"
            } else {
                &doc.display_name
            }
        );
        let detail = format!(
            "Provider authority={}, mime={}, size={}, documentFlags=0x{:x}, supportsWrite={}, supportsDelete={}, virtual={}, providerWouldAllowPermanentDelete={}, providerReadOnly={}, grantRead={}, grantWrite={}, grantPersistableOffered={}, persistableGrantTaken={}, removalEnabled=false (saf_view_only).{}",
            doc.authority,
            doc.mime,
            doc.size,
            doc.document_flags,
            doc.supports_write,
            doc.supports_delete,
            doc.virtual_doc,
            doc.provider_writable,
            doc.read_only,
            doc.grant_read,
            doc.grant_write,
            doc.grant_persistable_offered,
            doc.persistable_grant_taken,
            thumb_note
        );
        SafCapability {
            accepted: true,
            decision: "view_only".to_string(),
            title,
            detail,
            removal_enabled: false,
            provider_allows_delete: doc.provider_writable,
            read_only: doc.read_only,
            virtual_doc: doc.virtual_doc,
            persistable_grant_taken: false,
            thumb_data_url,
            thumb_width,
            thumb_height,
        }
    }
}

impl TrashOutcome {
    fn pre_launch(decision: &str, detail: &str) -> Self {
        Self {
            present: true,
            decision: decision.to_string(),
            callback: CallbackKind::Missing.as_str().to_string(),
            observed: ObservedState::Unknown.as_str().to_string(),
            summary: "No system request was sent".to_string(),
            detail: detail.to_string(),
            recovered: false,
            request_id: String::new(),
        }
    }
}

impl MediaCapability {
    fn not_ready(detail: &str) -> Self {
        Self {
            ready: false,
            item_label: String::new(),
            summary: "Probe fixture not ready".to_string(),
            detail: detail.to_string(),
            thumb_data_url: String::new(),
            thumb_width: 0,
            thumb_height: 0,
            thumb_bytes: 0,
            trash_supported: false,
        }
    }
}

impl SafCapability {
    fn refused(decision: &str, title: &str, detail: &str) -> Self {
        Self {
            accepted: false,
            decision: decision.to_string(),
            title: title.to_string(),
            detail: detail.to_string(),
            removal_enabled: false,
            provider_allows_delete: false,
            read_only: true,
            virtual_doc: false,
            persistable_grant_taken: false,
            thumb_data_url: String::new(),
            thumb_width: 0,
            thumb_height: 0,
        }
    }
}

/// Startup summary and recovered journal state.
#[class]
pub struct BootstrapInfo {
    runtime_summary: String,
    supported: bool,
    sdk: i32,
    package_matches_probe: bool,
    fixture_owner: String,
    access_status: String,
    access_detail: String,
    recovery_present: bool,
    recovery_decision: String,
    recovery_callback: String,
    recovery_observed: String,
    recovery_summary: String,
}

#[class]
impl BootstrapInfo {
    /// Runtime, package and fixture-owner facts.
    #[getter]
    pub fn runtime_summary(&self) -> String {
        self.runtime_summary.clone()
    }
    /// Probe package and API 30+ checks passed.
    #[getter]
    pub fn supported(&self) -> bool {
        self.supported
    }
    /// Android API level reported by the device.
    #[getter]
    pub fn sdk(&self) -> i32 {
        self.sdk
    }
    /// Helper AAR refused to run outside the probe package.
    #[getter]
    pub fn package_matches_probe(&self) -> bool {
        self.package_matches_probe
    }
    /// Package that owns disposable fixtures (the probe app id).
    #[getter]
    pub fn fixture_owner(&self) -> String {
        self.fixture_owner.clone()
    }
    /// Actual permission classification: granted_full, granted_partial, not_requested, denied, undeclared, unsupported or helper_unavailable.
    #[getter]
    pub fn access_status(&self) -> String {
        self.access_status.clone()
    }
    /// Permission detail after recomputing the real grant.
    #[getter]
    pub fn access_detail(&self) -> String {
        self.access_detail.clone()
    }
    /// A pending or recorded journal entry exists.
    #[getter]
    pub fn recovery_present(&self) -> bool {
        self.recovery_present
    }
    /// Decision of the recovered/last journal record.
    #[getter]
    pub fn recovery_decision(&self) -> String {
        self.recovery_decision.clone()
    }
    /// Callback recorded in the recovered/last journal record.
    #[getter]
    pub fn recovery_callback(&self) -> String {
        self.recovery_callback.clone()
    }
    /// Observed MediaStore state of the recovered/last journal record.
    #[getter]
    pub fn recovery_observed(&self) -> String {
        self.recovery_observed.clone()
    }
    /// One-line recovery result.
    #[getter]
    pub fn recovery_summary(&self) -> String {
        self.recovery_summary.clone()
    }
}

/// Media permission capability after a user tap or refresh.
#[class]
pub struct AccessCapability {
    status: String,
    detail: String,
    permission: String,
    sdk: i32,
}

#[class]
impl AccessCapability {
    /// granted_full, granted_partial, not_requested, denied, undeclared, unsupported or helper_unavailable.
    #[getter]
    pub fn status(&self) -> String {
        self.status.clone()
    }
    /// Describes the current Android grant.
    #[getter]
    pub fn detail(&self) -> String {
        self.detail.clone()
    }
    /// Minimum permission requested for the running API.
    #[getter]
    pub fn permission(&self) -> String {
        self.permission.clone()
    }
    /// Android API level.
    #[getter]
    pub fn sdk(&self) -> i32 {
        self.sdk
    }
}

/// One original MediaStore fixture with a bounded thumbnail.
#[class]
pub struct MediaCapability {
    ready: bool,
    item_label: String,
    summary: String,
    detail: String,
    thumb_data_url: String,
    thumb_width: i32,
    thumb_height: i32,
    thumb_bytes: i32,
    trash_supported: bool,
}

#[class]
impl MediaCapability {
    /// A live probe fixture was selected.
    #[getter]
    pub fn ready(&self) -> bool {
        self.ready
    }
    /// Display name and MediaStore id (never a raw content URI).
    #[getter]
    pub fn item_label(&self) -> String {
        self.item_label.clone()
    }
    /// Fixture identity for review.
    #[getter]
    pub fn summary(&self) -> String {
        self.summary.clone()
    }
    /// Collection, volume, id, size, modified time, generation, media version, owner and bound.
    #[getter]
    pub fn detail(&self) -> String {
        self.detail.clone()
    }
    /// Bounded JPEG thumbnail as a data URL (max 256 px, max 128 KiB).
    #[getter]
    pub fn thumb_data_url(&self) -> String {
        self.thumb_data_url.clone()
    }
    /// Thumbnail width in pixels.
    #[getter]
    pub fn thumb_width(&self) -> i32 {
        self.thumb_width
    }
    /// Thumbnail height in pixels.
    #[getter]
    pub fn thumb_height(&self) -> i32 {
        self.thumb_height
    }
    /// Encoded thumbnail size in bytes.
    #[getter]
    pub fn thumb_bytes(&self) -> i32 {
        self.thumb_bytes
    }
    /// System trash can be requested on this API level.
    #[getter]
    pub fn trash_supported(&self) -> bool {
        self.trash_supported
    }
}

/// Local draft review after Mark. No system request exists yet.
#[class]
pub struct DraftReview {
    ready: bool,
    headline: String,
    detail: String,
    can_continue: bool,
}

#[class]
impl DraftReview {
    /// A local mark is available for review.
    #[getter]
    pub fn ready(&self) -> bool {
        self.ready
    }
    /// Review heading.
    #[getter]
    pub fn headline(&self) -> String {
        self.headline.clone()
    }
    /// Scope of the pending action.
    #[getter]
    pub fn detail(&self) -> String {
        self.detail.clone()
    }
    /// Continue may launch the system trash request.
    #[getter]
    pub fn can_continue(&self) -> bool {
        self.can_continue
    }
}

/// Reconciled outcome of a trash request or an interrupted journal entry.
#[class]
pub struct TrashOutcome {
    present: bool,
    decision: String,
    callback: String,
    observed: String,
    summary: String,
    detail: String,
    recovered: bool,
    request_id: String,
}

#[class]
impl TrashOutcome {
    /// A request or journal record exists to show.
    #[getter]
    pub fn present(&self) -> bool {
        self.present
    }
    /// verified_trashed, unchanged, unresolved or unsupported.
    #[getter]
    pub fn decision(&self) -> String {
        self.decision.clone()
    }
    /// approved, cancelled, unexpected_result, send_failed, rejected, changed, abandoned, missing, unresolved or interrupted.
    #[getter]
    pub fn callback(&self) -> String {
        self.callback.clone()
    }
    /// present, trashed, missing, access_lost or unknown.
    #[getter]
    pub fn observed(&self) -> String {
        self.observed.clone()
    }
    /// Reconciliation result.
    #[getter]
    pub fn summary(&self) -> String {
        self.summary.clone()
    }
    /// Observed evidence for this result.
    #[getter]
    pub fn detail(&self) -> String {
        self.detail.clone()
    }
    /// Result came from journal/state recovery without a callback and without replay.
    #[getter]
    pub fn recovered(&self) -> bool {
        self.recovered
    }
    /// Opaque local request id, never a URI.
    #[getter]
    pub fn request_id(&self) -> String {
        self.request_id.clone()
    }
}

/// SAF document capability in view-only mode.
#[class]
pub struct SafCapability {
    accepted: bool,
    decision: String,
    title: String,
    detail: String,
    removal_enabled: bool,
    provider_allows_delete: bool,
    read_only: bool,
    virtual_doc: bool,
    persistable_grant_taken: bool,
    thumb_data_url: String,
    thumb_width: i32,
    thumb_height: i32,
}

#[class]
impl SafCapability {
    /// A document URI was readable through the temporary grant.
    #[getter]
    pub fn accepted(&self) -> bool {
        self.accepted
    }
    /// view_only, cancelled, unsupported, unsupported_uri, no_read_grant, unreadable, error or failed.
    #[getter]
    pub fn decision(&self) -> String {
        self.decision.clone()
    }
    /// Label of the selected document.
    #[getter]
    pub fn title(&self) -> String {
        self.title.clone()
    }
    /// Provider authority, MIME, flags, grant flags and why removal is disabled.
    #[getter]
    pub fn detail(&self) -> String {
        self.detail.clone()
    }
    /// Always false: SAF removal is disabled in this probe.
    #[getter]
    pub fn removal_enabled(&self) -> bool {
        self.removal_enabled
    }
    /// Provider reports write + delete + not virtual (the probe still disables removal).
    #[getter]
    pub fn provider_allows_delete(&self) -> bool {
        self.provider_allows_delete
    }
    /// Provider has no usable delete capability or is virtual.
    #[getter]
    pub fn read_only(&self) -> bool {
        self.read_only
    }
    /// Whether the provider marks this document as virtual.
    #[getter]
    pub fn virtual_doc(&self) -> bool {
        self.virtual_doc
    }
    /// Always false: the probe never calls takePersistableUriPermission.
    #[getter]
    pub fn persistable_grant_taken(&self) -> bool {
        self.persistable_grant_taken
    }
    /// Bounded image preview, empty when unavailable.
    #[getter]
    pub fn thumb_data_url(&self) -> String {
        self.thumb_data_url.clone()
    }
    /// Thumbnail width in pixels.
    #[getter]
    pub fn thumb_width(&self) -> i32 {
        self.thumb_width
    }
    /// Thumbnail height in pixels.
    #[getter]
    pub fn thumb_height(&self) -> i32 {
        self.thumb_height
    }
}
