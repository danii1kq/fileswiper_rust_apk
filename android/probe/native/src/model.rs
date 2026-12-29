//! Pure data and decisions for the FileSwiper Android phase 0 probe.
//!
//! Everything in this module is independent of JNI so it can be unit tested on the
//! host. The Android helper AAR returns JSON with camelCase keys; these structs are
//! its typed form. None of them carries a raw content URI.

use serde::{Deserialize, Serialize};

pub const PROBE_PACKAGE: &str = "io.github.danii1kq.fileswiper.probe";
pub const FIXTURE_OWNER: &str = "io.github.danii1kq.fileswiper.fixtures";
pub const FIXTURE_DIR: &str = "Pictures/FileSwiperProbe/";
pub const MAX_BATCH: usize = 100;
pub const THUMB_BOUND_PX: i32 = 256;

// ---------------------------------------------------------------------------
// Helper JSON DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RuntimeDto {
    pub ok: bool,
    pub error: String,
    pub sdk: i32,
    pub package: String,
    pub package_matches_probe: bool,
    pub supported: bool,
    pub max_batch: i32,
    pub thumb_bound_px: i32,
    pub device: String,
    pub release: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemDto {
    pub ok: bool,
    pub error: String,
    pub found: bool,
    pub foreign: bool,
    pub id: i64,
    pub display_name: String,
    pub size: i64,
    pub date_modified: i64,
    pub generation_modified: String,
    pub relative_path: String,
    pub owner: String,
    pub mime: String,
    pub pending: bool,
    pub trashed: bool,
    pub owned: bool,
    pub fixture: bool,
    pub volume: String,
    pub media_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListDto {
    pub ok: bool,
    pub error: String,
    pub created: i32,
    pub items: Vec<ItemDto>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThumbDto {
    pub ok: bool,
    pub error: String,
    pub data_url: String,
    pub width: i32,
    pub height: i32,
    pub bytes: i32,
    pub max_px: i32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AckDto {
    pub ok: bool,
    pub error: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OutcomeDto {
    pub status: String,
    pub detail: String,
    pub result_code: i32,
    pub ok: Option<bool>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DocumentDto {
    pub ok: bool,
    pub error: String,
    pub accepted: bool,
    pub decision: String,
    pub authority: String,
    pub mime: String,
    pub display_name: String,
    pub size: i64,
    pub last_modified: i64,
    pub document_flags: i32,
    pub supports_write: bool,
    pub supports_delete: bool,
    #[serde(rename = "virtual")]
    pub virtual_doc: bool,
    pub provider_writable: bool,
    pub read_only: bool,
    pub removal_enabled: bool,
    pub removal_reason: String,
    pub grant_read: bool,
    pub grant_write: bool,
    pub grant_persistable_offered: bool,
    pub persistable_grant_taken: bool,
    pub has_document_id: bool,
}

/// What the Android platform layer returns for one SAF pick.
#[derive(Debug, Clone, Default)]
pub struct DocPick {
    pub cancelled: bool,
    pub document: Option<DocumentDto>,
    pub thumb: Option<ThumbDto>,
    pub error: Option<String>,
}

// ---------------------------------------------------------------------------
// Decision model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallbackKind {
    Approved,
    Cancelled,
    UnexpectedResult,
    SendFailed,
    Rejected,
    Changed,
    Abandoned,
    Missing,
    Unresolved,
    Interrupted,
}

impl CallbackKind {
    pub fn from_helper_status(status: &str) -> Self {
        match status {
            "approved" => Self::Approved,
            "cancelled" => Self::Cancelled,
            "unexpected_result" => Self::UnexpectedResult,
            "send_failed" => Self::SendFailed,
            "rejected" => Self::Rejected,
            "changed" => Self::Changed,
            "abandoned" => Self::Abandoned,
            "missing" => Self::Missing,
            "unresolved" => Self::Unresolved,
            _ => Self::Unresolved,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Cancelled => "cancelled",
            Self::UnexpectedResult => "unexpected_result",
            Self::SendFailed => "send_failed",
            Self::Rejected => "rejected",
            Self::Changed => "changed",
            Self::Abandoned => "abandoned",
            Self::Missing => "missing",
            Self::Unresolved => "unresolved",
            Self::Interrupted => "interrupted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedState {
    Present,
    Trashed,
    Missing,
    AccessLost,
    Unknown,
}

impl ObservedState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Trashed => "trashed",
            Self::Missing => "missing",
            Self::AccessLost => "access_lost",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    VerifiedTrashed,
    Unchanged,
    Unresolved,
    Unsupported,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedTrashed => "verified_trashed",
            Self::Unchanged => "unchanged",
            Self::Unresolved => "unresolved",
            Self::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reconciliation {
    pub decision: Decision,
    pub callback: CallbackKind,
    pub observed: ObservedState,
    pub recovered: bool,
    pub summary: String,
}

/// Exact consent/cancel/reconciliation table.
///
/// * Observable trashed state is strong evidence of trash, even when the callback was
///   lost (interrupted) or disagreed (for example cancelled after the row was trashed).
/// * An approved callback with a still-present row is a contradiction: unresolved.
/// * An unexpected result, abandoned activity, missing row, lost access or unknown state
///   with no observable trash is never treated as verified trash and never replayed.
/// * A cancelled request whose row is still present is unchanged.
/// * A pending journal entry recovered with the row still present is unchanged and
///   flagged recovered: the callback was lost, so the operation is not replayed.
pub fn reconcile(callback: CallbackKind, observed: ObservedState) -> Reconciliation {
    let interrupted = matches!(callback, CallbackKind::Interrupted | CallbackKind::Missing);
    let (decision, recovered, summary) = match (observed, callback) {
        (ObservedState::Trashed, _) => {
            let summary = if interrupted {
                "Recovered without replay: the frozen fixture is observably trashed"
            } else {
                "System trash is observable for the frozen fixture"
            };
            (Decision::VerifiedTrashed, interrupted, summary.to_string())
        }
        (ObservedState::Present, CallbackKind::Approved) => (
            Decision::Unresolved,
            false,
            "System approved the request but the fixture is not trashed; not replaying".to_string(),
        ),
        (ObservedState::Present, CallbackKind::Cancelled) => (
            Decision::Unchanged,
            false,
            "User cancelled and the fixture is unchanged".to_string(),
        ),
        (
            ObservedState::Present,
            CallbackKind::Rejected | CallbackKind::SendFailed | CallbackKind::Changed,
        ) => (
            Decision::Unchanged,
            false,
            "Request did not complete and the fixture is unchanged".to_string(),
        ),
        (ObservedState::Present, CallbackKind::Interrupted | CallbackKind::Missing) => (
            Decision::Unchanged,
            true,
            "Recovered from journal: the frozen fixture is still present; no replay".to_string(),
        ),
        (ObservedState::Present, CallbackKind::UnexpectedResult | CallbackKind::Abandoned) => (
            Decision::Unresolved,
            false,
            "Result was ambiguous and the fixture is present; not replaying".to_string(),
        ),
        (ObservedState::Present, CallbackKind::Unresolved) => (
            Decision::Unresolved,
            false,
            "Result unresolved; fixture still present; not replaying".to_string(),
        ),
        (ObservedState::Missing, _) => (
            Decision::Unresolved,
            interrupted,
            "Fixture row is not visible; cannot distinguish trash, deletion, revoked access or volume removal".to_string(),
        ),
        (ObservedState::AccessLost, _) => (
            Decision::Unresolved,
            interrupted,
            "Access was lost while reconciling; result unresolved".to_string(),
        ),
        (ObservedState::Unknown, _) => (
            Decision::Unresolved,
            interrupted,
            "Item state could not be observed; result unresolved".to_string(),
        ),
    };
    Reconciliation {
        decision,
        callback,
        observed,
        recovered,
        summary,
    }
}

pub fn observed_from_item(item: &ItemDto) -> ObservedState {
    if !item.ok || !item.found || item.foreign || !item.owned || item.owner != FIXTURE_OWNER {
        return ObservedState::Missing;
    }
    if item.pending {
        return ObservedState::Unknown;
    }
    if item.trashed {
        ObservedState::Trashed
    } else {
        ObservedState::Present
    }
}

// ---------------------------------------------------------------------------
// Fixture guards and request validation (mirrored in Java)
// ---------------------------------------------------------------------------

pub fn is_fixture_name(name: &str) -> bool {
    matches!(
        name,
        "fileswiper-probe-01.png" | "fileswiper-probe-02.png" | "fileswiper-probe-03.png"
    )
}

pub fn is_eligible_fixture(item: &ItemDto) -> bool {
    item.id > 0
        && item.fixture
        && item.owned
        && item.owner == FIXTURE_OWNER
        && !item.trashed
        && !item.pending
        && item.relative_path == FIXTURE_DIR
        && is_fixture_name(&item.display_name)
}

pub fn validate_batch(ids: &[i64]) -> Result<(), &'static str> {
    if ids.is_empty() {
        return Err("empty_batch");
    }
    if ids.len() > MAX_BATCH {
        return Err("batch_too_large");
    }
    let mut seen = std::collections::HashSet::with_capacity(ids.len());
    for &id in ids {
        if id <= 0 || !seen.insert(id) {
            return Err("invalid_ids");
        }
    }
    Ok(())
}

pub fn validate_token(token: &str) -> Result<(), &'static str> {
    if token.len() < 8 || token.len() > 80 {
        return Err("invalid_token");
    }
    if !token
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("invalid_token");
    }
    Ok(())
}

pub fn make_request_id(now_ms: u128, counter: u64) -> String {
    format!("trash-{now_ms}-{counter}")
}

// ---------------------------------------------------------------------------
// Journal (persisted privately by the helper via SharedPreferences)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenIdentity {
    pub id: i64,
    pub display_name: String,
    pub size: i64,
    pub date_modified: i64,
    pub generation_modified: String,
    pub media_version: String,
    pub owner: String,
}

impl FrozenIdentity {
    pub fn from_item(item: &ItemDto) -> Self {
        Self {
            id: item.id,
            display_name: item.display_name.clone(),
            size: item.size,
            date_modified: item.date_modified,
            generation_modified: item.generation_modified.clone(),
            media_version: item.media_version.clone(),
            owner: item.owner.clone(),
        }
    }

    /// Identity used to detect a changed fixture before launching a prompt.
    pub fn matches_item(&self, item: &ItemDto) -> bool {
        self.id == item.id
            && self.display_name == item.display_name
            && self.size == item.size
            && self.date_modified == item.date_modified
            && self.generation_modified == item.generation_modified
            && self.owner == item.owner
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRecord {
    pub request_id: String,
    pub identity: FrozenIdentity,
    pub frozen_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinalRecord {
    pub request_id: String,
    pub identity: FrozenIdentity,
    pub callback: CallbackKind,
    pub observed: ObservedState,
    pub decision: Decision,
    pub recovered: bool,
    pub summary: String,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    pub pending: Option<PendingRecord>,
    pub last: Option<FinalRecord>,
}

impl Journal {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_str(text).map_err(|_| "journal_corrupt")
    }

    pub fn to_json(&self) -> Result<String, &'static str> {
        serde_json::to_string(self).map_err(|_| "journal_encode")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> ItemDto {
        ItemDto {
            ok: true,
            found: true,
            owned: true,
            fixture: true,
            id: 42,
            display_name: "fileswiper-probe-01.png".to_string(),
            size: 1234,
            date_modified: 1_700_000_000,
            generation_modified: "5".to_string(),
            relative_path: FIXTURE_DIR.to_string(),
            owner: FIXTURE_OWNER.to_string(),
            mime: "image/png".to_string(),
            pending: false,
            trashed: false,
            volume: "external_primary".to_string(),
            media_version: "v1".to_string(),
            ..ItemDto::default()
        }
    }

    #[test]
    fn approval_with_observed_trash_is_verified() {
        let rec = reconcile(CallbackKind::Approved, ObservedState::Trashed);
        assert_eq!(rec.decision, Decision::VerifiedTrashed);
        assert!(!rec.recovered);
    }

    #[test]
    fn approval_without_trash_is_unresolved() {
        let rec = reconcile(CallbackKind::Approved, ObservedState::Present);
        assert_eq!(rec.decision, Decision::Unresolved);
        assert_eq!(rec.callback, CallbackKind::Approved);
        assert_eq!(rec.observed, ObservedState::Present);
    }

    #[test]
    fn cancel_with_present_item_is_unchanged() {
        let rec = reconcile(CallbackKind::Cancelled, ObservedState::Present);
        assert_eq!(rec.decision, Decision::Unchanged);
        assert!(!rec.recovered);
    }

    #[test]
    fn cancel_with_trashed_item_still_verified_by_state() {
        let rec = reconcile(CallbackKind::Cancelled, ObservedState::Trashed);
        assert_eq!(rec.decision, Decision::VerifiedTrashed);
        assert_eq!(rec.callback, CallbackKind::Cancelled);
    }

    #[test]
    fn interrupted_trashed_is_recovered_without_replay() {
        let rec = reconcile(CallbackKind::Interrupted, ObservedState::Trashed);
        assert_eq!(rec.decision, Decision::VerifiedTrashed);
        assert!(rec.recovered);
    }

    #[test]
    fn interrupted_present_is_unchanged_and_recovered() {
        let rec = reconcile(CallbackKind::Interrupted, ObservedState::Present);
        assert_eq!(rec.decision, Decision::Unchanged);
        assert!(rec.recovered);
    }

    #[test]
    fn missing_or_lost_access_or_unknown_is_never_verified() {
        for callback in [
            CallbackKind::Approved,
            CallbackKind::Cancelled,
            CallbackKind::UnexpectedResult,
            CallbackKind::Abandoned,
            CallbackKind::Interrupted,
            CallbackKind::Missing,
        ] {
            for observed in [
                ObservedState::Missing,
                ObservedState::AccessLost,
                ObservedState::Unknown,
            ] {
                let rec = reconcile(callback, observed);
                assert_eq!(rec.decision, Decision::Unresolved);
                assert_ne!(rec.decision, Decision::VerifiedTrashed);
            }
        }
    }

    #[test]
    fn ambiguous_callbacks_with_present_item_are_unresolved() {
        for callback in [
            CallbackKind::UnexpectedResult,
            CallbackKind::Abandoned,
            CallbackKind::Unresolved,
        ] {
            let rec = reconcile(callback, ObservedState::Present);
            assert_eq!(rec.decision, Decision::Unresolved);
        }
    }

    #[test]
    fn helper_status_mapping_is_exact() {
        assert_eq!(
            CallbackKind::from_helper_status("approved"),
            CallbackKind::Approved
        );
        assert_eq!(
            CallbackKind::from_helper_status("cancelled"),
            CallbackKind::Cancelled
        );
        assert_eq!(
            CallbackKind::from_helper_status("send_failed"),
            CallbackKind::SendFailed
        );
        assert_eq!(
            CallbackKind::from_helper_status("changed"),
            CallbackKind::Changed
        );
        assert_eq!(
            CallbackKind::from_helper_status("abandoned"),
            CallbackKind::Abandoned
        );
        assert_eq!(
            CallbackKind::from_helper_status("missing"),
            CallbackKind::Missing
        );
        assert_eq!(
            CallbackKind::from_helper_status("something-new"),
            CallbackKind::Unresolved
        );
    }

    #[test]
    fn observed_state_requires_owned_found_row() {
        let live = item();
        assert_eq!(observed_from_item(&live), ObservedState::Present);

        let mut trashed = item();
        trashed.trashed = true;
        assert_eq!(observed_from_item(&trashed), ObservedState::Trashed);

        let mut missing = item();
        missing.found = false;
        assert_eq!(observed_from_item(&missing), ObservedState::Missing);

        let mut foreign = item();
        foreign.owner = "com.example.other".to_string();
        foreign.owned = false;
        assert_eq!(observed_from_item(&foreign), ObservedState::Missing);

        let mut unreadable = item();
        unreadable.ok = false;
        assert_eq!(observed_from_item(&unreadable), ObservedState::Missing);
    }

    #[test]
    fn fixture_guard_rejects_non_fixtures() {
        let live = item();
        assert!(is_eligible_fixture(&live));
        assert!(is_fixture_name("fileswiper-probe-01.png"));
        assert!(!is_fixture_name("holiday.png"));
        assert!(!is_fixture_name("fileswiper-probe-.png"));
        assert!(!is_fixture_name("fileswiper-probe-../x.png"));
        assert!(!is_fixture_name("fileswiper-probe-01.jpg"));

        let mut foreign = live.clone();
        foreign.owner = "com.example.other".to_string();
        foreign.owned = false;
        assert!(!is_eligible_fixture(&foreign));

        let mut other_dir = live.clone();
        other_dir.relative_path = "DCIM/Camera/".to_string();
        assert!(!is_eligible_fixture(&other_dir));

        let mut trashed = live.clone();
        trashed.trashed = true;
        assert!(!is_eligible_fixture(&trashed));

        let mut pending = live.clone();
        pending.pending = true;
        assert!(!is_eligible_fixture(&pending));

        let mut unowned = live;
        unowned.owned = false;
        assert!(!is_eligible_fixture(&unowned));
    }

    #[test]
    fn batch_validation_is_strict() {
        assert!(validate_batch(&[1]).is_ok());
        assert_eq!(validate_batch(&[]), Err("empty_batch"));
        assert_eq!(validate_batch(&[1, 1]), Err("invalid_ids"));
        assert_eq!(validate_batch(&[0]), Err("invalid_ids"));
        assert_eq!(validate_batch(&[-5]), Err("invalid_ids"));
        let too_many: Vec<i64> = (1..=(MAX_BATCH as i64 + 1)).collect();
        assert_eq!(validate_batch(&too_many), Err("batch_too_large"));
        let exact: Vec<i64> = (1..=(MAX_BATCH as i64)).collect();
        assert!(validate_batch(&exact).is_ok());
    }

    #[test]
    fn generated_tokens_are_valid() {
        let token = make_request_id(1_700_000_000_000, 7);
        assert!(validate_token(&token).is_ok());
        assert!(validate_token("short").is_err());
        assert!(validate_token("trash token with spaces").is_err());
        assert!(validate_token("trash/../../etc").is_err());
    }

    #[test]
    fn frozen_identity_detects_changed_fixture() {
        let live = item();
        let frozen = FrozenIdentity::from_item(&live);
        assert!(frozen.matches_item(&live));

        let mut changed_size = live.clone();
        changed_size.size += 1;
        assert!(!frozen.matches_item(&changed_size));

        let mut changed_generation = live.clone();
        changed_generation.generation_modified = "6".to_string();
        assert!(!frozen.matches_item(&changed_generation));

        let mut changed_name = live;
        changed_name.display_name = "fileswiper-probe-02.png".to_string();
        assert!(!frozen.matches_item(&changed_name));
    }

    #[test]
    fn journal_round_trips_pending_and_final_records() {
        let live = item();
        let identity = FrozenIdentity::from_item(&live);
        let journal = Journal {
            pending: Some(PendingRecord {
                request_id: make_request_id(1_700_000_000_000, 1),
                identity: identity.clone(),
                frozen_at_ms: 1_700_000_000_001,
            }),
            ..Journal::default()
        };
        let json = journal.to_json().expect("encode");
        let parsed = Journal::parse(&json).expect("parse");
        assert_eq!(parsed, journal);
        assert!(parsed.last.is_none());

        let finished = Journal {
            last: Some(FinalRecord {
                request_id: make_request_id(1_700_000_000_000, 1),
                identity,
                callback: CallbackKind::Interrupted,
                observed: ObservedState::Trashed,
                decision: Decision::VerifiedTrashed,
                recovered: true,
                summary: "recovered".to_string(),
                updated_at_ms: 1_700_000_000_500,
            }),
            ..Journal::default()
        };
        let json = finished.to_json().expect("encode");
        assert_eq!(Journal::parse(&json).expect("parse"), finished);
    }

    #[test]
    fn journal_parse_rejects_corruption_and_accepts_empty() {
        assert_eq!(Journal::parse("").expect("empty"), Journal::default());
        assert_eq!(Journal::parse("  ").expect("blank"), Journal::default());
        assert!(Journal::parse("{not json").is_err());
    }

    #[test]
    fn helper_json_dtos_parse_camel_case() {
        let listed: ListDto = serde_json::from_str(
            r#"{"ok":true,"items":[{"id":7,"displayName":"fileswiper-probe-01.png","size":10,"dateModified":11,"generationModified":"3","relativePath":"Pictures/FileSwiperProbe/","owner":"io.github.danii1kq.fileswiper.fixtures","mime":"image/png","pending":false,"trashed":false,"owned":true,"fixture":true,"volume":"external_primary","mediaVersion":"v1"}]}"#,
        )
        .expect("list");
        assert!(listed.ok);
        assert_eq!(listed.items.len(), 1);
        assert!(is_eligible_fixture(&listed.items[0]));

        let doc: DocumentDto = serde_json::from_str(
            r#"{"ok":true,"accepted":true,"decision":"view_only","virtual":true,"providerWritable":false,"readOnly":true,"removalEnabled":false,"persistableGrantTaken":false,"displayName":"note.txt","mime":"text/plain","authority":"com.example.docs","grantRead":true,"grantWrite":false,"grantPersistableOffered":true}"#,
        )
        .expect("doc");
        assert!(doc.virtual_doc);
        assert!(doc.read_only);
        assert!(!doc.removal_enabled);
        assert!(doc.grant_persistable_offered);
        assert!(!doc.persistable_grant_taken);

        let outcome: OutcomeDto =
            serde_json::from_str(r#"{"status":"cancelled","detail":"","resultCode":0}"#)
                .expect("outcome");
        assert_eq!(outcome.status, "cancelled");
        assert_eq!(outcome.result_code, 0);
    }
}
