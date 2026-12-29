use crate::{
    catalog::{month, order},
    fixtures,
    ledger::{Book, Ledger, Verdict},
    model::{Capability, Item},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Scope {
    pub group: String,
    pub families: Vec<String>,
    pub minimum: u64,
    pub sort: String,
    pub limit: usize,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Open { scope: Scope },
    Decide { index: usize, verdict: Verdict },
    Undo,
    Edit { index: usize, keep: bool },
    RestoreMark,
    ClearHistory,
    DiscardMarks,
    Protect { album: String },
    Prepare { indices: Vec<usize> },
    Simulate { operation: u32, outcome: Outcome },
    Recheck,
    ResetDemo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Cancel,
    Approve,
    Interrupted,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Rehearsal {
    operation: u32,
    pending: Vec<String>,
    unresolved: BTreeSet<String>,
    trash: BTreeSet<String>,
    confirmed: usize,
    canceled: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Review {
    pub revision: u32,
    pub items: Vec<Item>,
    log: Ledger,
    scope: Scope,
    protected: BTreeSet<String>,
    #[serde(default)]
    rehearsal: Rehearsal,
}

fn album_key(item: &Item) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    item.album_id.hash(&mut h);
    format!("album:{:x}", h.finish())
}

impl Review {
    pub fn replace_selected(&mut self, mut items: Vec<Item>) {
        let mut ids = BTreeSet::new();
        items.retain(|i| i.capability == Capability::ViewOnly && ids.insert(i.id.clone()));
        self.log
            .retain_accessible(&items.iter().map(Item::key).collect());
        self.items = items;
        self.reconcile();
    }

    pub fn samples(count: usize) -> Self {
        let mut items = fixtures::tiny();
        items.truncate(count);
        Self {
            items,
            ..Self::default()
        }
    }

    fn allowed(&self, item: &Item) -> bool {
        !item.protected
            && !self.protected.contains(&album_key(item))
            && !self.rehearsal.trash.contains(&item.key())
            && !self.rehearsal.unresolved.contains(&item.key())
    }

    fn verdict(&self, key: &str) -> Option<Verdict> {
        self.log.decisions.get(key).map(|d| d.verdict)
    }

    fn eligible(&self, item: &Item, scope: &Scope, zone: &str) -> bool {
        if !self.allowed(item)
            || item.size.unwrap_or(0) < scope.minimum
            || !scope.families.contains(&item.family)
        {
            return false;
        }
        let verdict = self.verdict(&item.key());
        match scope.group.as_str() {
            "kept" => verdict == Some(Verdict::Keep),
            "skipped" => verdict == Some(Verdict::Skip),
            group => {
                matches!(verdict, None | Some(Verdict::Skip))
                    && (group == "all"
                        || group == album_key(item)
                        || group == item.family
                        || group == month(item, zone))
            }
        }
    }

    fn start(&mut self, mut scope: Scope, zone: &str, seed: u64) -> Result<(), String> {
        scope.families.sort();
        let fingerprint = serde_json::to_string(&scope).map_err(|_| "scope")?;
        self.scope = scope;
        self.log.active = fingerprint.clone();
        self.reconcile();
        if self.log.book().is_some_and(|b| b.current().is_some()) {
            return Ok(());
        }
        let (mut fresh, mut skipped): (Vec<_>, Vec<_>) = self
            .items
            .iter()
            .filter(|i| self.eligible(i, &self.scope, zone))
            .cloned()
            .partition(|i| self.verdict(&i.key()) != Some(Verdict::Skip));
        let limit = self.scope.limit.min(fresh.len() + skipped.len());
        if limit == 0 {
            return Err("empty".into());
        }
        let mut queue = Vec::with_capacity(limit);
        for (rows, seed) in [(&mut fresh, seed), (&mut skipped, !seed)] {
            let take = rows.len().min(limit - queue.len());
            order(rows, &self.scope.sort, seed, take);
            queue.extend(rows.iter().take(take).map(Item::key));
        }
        self.log
            .books
            .insert(fingerprint, Book::new(self.revision, zone.into(), queue));
        Ok(())
    }

    pub fn reconcile(&mut self) {
        let Some(book) = self.log.book() else { return };
        let valid: BTreeSet<_> = self
            .items
            .iter()
            .filter(|i| self.eligible(i, &self.scope, &book.zone))
            .map(Item::key)
            .collect();
        if let Some(b) = self.log.books.get_mut(&self.log.active) {
            let mut tail = b.queue.split_off(b.cursor);
            tail.retain(|key| valid.contains(key));
            b.queue.extend(tail);
        }
    }

    pub fn apply(&mut self, cmd: Command, zone: &str) -> Result<(), String> {
        if !self.rehearsal.pending.is_empty() && !matches!(cmd, Command::Simulate { .. }) {
            return Err("awaiting result".into());
        }
        match cmd {
            Command::Open { scope } => self.start(scope, zone, rand::random())?,
            Command::Decide { index, verdict } => {
                let item = self.items.get(index).ok_or("missing")?;
                if !self.allowed(item)
                    || (verdict == Verdict::Mark && item.capability == Capability::ViewOnly)
                {
                    return Err("blocked".into());
                }
                self.log.decide(&item.key(), verdict, self.revision)?;
            }
            Command::Undo => {
                self.log.undo()?;
                let current = self.log.book().and_then(Book::current);
                if !self
                    .items
                    .iter()
                    .any(|i| self.allowed(i) && Some(i.key().as_str()) == current)
                {
                    return Err("missing".into());
                }
            }
            Command::Edit { index, keep } => {
                let key = self.items.get(index).ok_or("missing")?.key();
                if self.rehearsal.unresolved.contains(&key) {
                    return Err("uncertain".into());
                }
                self.log.edit_mark(&key, keep, self.revision)?;
            }
            Command::RestoreMark => self.log.restore_mark()?,
            Command::ClearHistory | Command::DiscardMarks => {
                let keep_marks = matches!(cmd, Command::ClearHistory);
                let mut decisions = std::mem::take(&mut self.log.decisions);
                decisions.retain(|_, d| (d.verdict == Verdict::Mark) == keep_marks);
                self.log = Ledger {
                    decisions,
                    ..Ledger::default()
                };
            }
            Command::Protect { album } => {
                if !self.protected.remove(&album) {
                    self.protected.insert(album);
                }
                self.reconcile();
            }
            Command::Prepare { indices } => {
                if indices.is_empty() || indices.len() > 100 {
                    return Err("batch".into());
                }
                let mut keys = Vec::new();
                for index in indices {
                    let item = self.items.get(index).ok_or("missing")?;
                    let key = item.key();
                    if !item.id.starts_with("fake:")
                        || item.capability != Capability::Trash
                        || !self.allowed(item)
                        || self.verdict(&key) != Some(Verdict::Mark)
                        || keys.contains(&key)
                    {
                        return Err("blocked".into());
                    }
                    keys.push(key);
                }
                self.rehearsal.operation = self.revision;
                self.rehearsal.pending = keys;
                self.rehearsal.confirmed = 0;
                self.rehearsal.canceled = false;
            }
            Command::Simulate { operation, outcome } => {
                if self.rehearsal.operation != operation || self.rehearsal.pending.is_empty() {
                    return Err("stale".into());
                }
                let mut keys = std::mem::take(&mut self.rehearsal.pending);
                if matches!(outcome, Outcome::Cancel) {
                    self.rehearsal.canceled = true;
                    return Ok(());
                }
                if matches!(outcome, Outcome::Interrupted)
                    && let Some(key) = keys.pop()
                {
                    self.rehearsal.unresolved.insert(key);
                }
                for key in keys {
                    if self.items.iter().any(|i| {
                        i.key() == key && self.allowed(i) && i.capability == Capability::Trash
                    }) {
                        self.log.decisions.remove(&key);
                        self.rehearsal.trash.insert(key);
                        self.rehearsal.confirmed += 1;
                    } else {
                        self.rehearsal.unresolved.insert(key);
                    }
                }
                self.log.edit = None;
            }
            Command::Recheck => {
                // Synthetic originals are unchanged. A recheck only unlocks their draft.
                self.rehearsal.unresolved.clear();
            }
            Command::ResetDemo => {
                self.rehearsal.trash.clear();
                self.rehearsal.confirmed = 0;
            }
        }
        Ok(())
    }

    pub fn recover(&mut self) {
        self.rehearsal
            .unresolved
            .extend(std::mem::take(&mut self.rehearsal.pending));
    }

    pub fn view(&self, zone: &str) -> Value {
        let book = self.log.book();
        let mut current = None;
        let rows: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let key = item.key();
                if book.and_then(Book::current) == Some(&key) {
                    current = Some(index);
                }
                let decision = self.log.decisions.get(&key);
                json!({
                    "index": index, "name": item.name, "family": item.family,
                    "album": item.album, "albumKey": album_key(item), "month": month(item, zone),
                    "size": item.size.map(|n| n.to_string()), "protected": !self.allowed(item),
                    "canMark": item.capability != Capability::ViewOnly && self.allowed(item),
                    "uncertain": self.rehearsal.unresolved.contains(&key),
                    "trashed": self.rehearsal.trash.contains(&key),
                    "verdict": decision.map(|d| d.verdict), "session": decision.map(|d| d.session)
                })
            })
            .collect();
        json!({
            "rev": self.revision, "rows": rows, "scope": self.scope, "current": current,
            "cursor": book.map_or(0, |b| b.cursor), "total": book.map_or(0, |b| b.queue.len()),
            "session": book.map(|b| b.id), "canUndo": book.is_some_and(|b| b.can_undo(&self.log.decisions)),
            "canRestore": self.log.can_restore(),
            "operation": self.rehearsal.operation, "confirmed": self.rehearsal.confirmed,
            "canceled": self.rehearsal.canceled, "unresolved": self.rehearsal.unresolved.len(),
            "trash": self.rehearsal.trash.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn photos(group: &str) -> Scope {
        Scope {
            group: group.into(),
            families: vec!["photo".into()],
            minimum: 0,
            sort: "newest".into(),
            limit: 20,
        }
    }

    #[test]
    fn batch_limit_and_changed_original_are_rechecked() {
        let mut rows = fixtures::scale(101);
        for item in &mut rows {
            item.id.insert_str(0, "fake:");
            item.family = "photo".into();
            item.capability = Capability::Trash;
        }
        let mut r = Review {
            items: rows,
            ..Review::default()
        };
        let mut scope = photos("all");
        scope.limit = 101;
        r.start(scope, "UTC", 1).unwrap();
        for index in 0..101 {
            r.revision += 1;
            r.apply(
                Command::Decide {
                    index,
                    verdict: Verdict::Mark,
                },
                "UTC",
            )
            .unwrap();
        }
        let prepare = |count| Command::Prepare {
            indices: (0..count).collect(),
        };
        assert!(r.apply(prepare(101), "UTC").is_err());
        r.apply(prepare(100), "UTC").unwrap();
        let untouched = r.items[100].key();
        r.items[0].version.push('2');
        r.apply(
            Command::Simulate {
                operation: 101,
                outcome: Outcome::Approve,
            },
            "UTC",
        )
        .unwrap();
        assert_eq!(r.rehearsal.confirmed, 99);
        assert_eq!(r.rehearsal.unresolved.len(), 1);
        assert_eq!(r.verdict(&untouched), Some(Verdict::Mark));
        assert!(!r.rehearsal.trash.contains(&r.items[0].key()));
    }

    #[test]
    fn scale_catalog_samples_twenty_distinct_versions() {
        let mut r = Review {
            items: fixtures::scale(50_000),
            ..Review::default()
        };
        let start = std::time::Instant::now();
        let mut scope = photos("all");
        scope.sort = "shuffle".into();
        scope.families = ["photo", "video", "audio", "document"]
            .map(String::from)
            .to_vec();
        r.start(scope, "UTC", 42).unwrap();
        let elapsed = start.elapsed();
        let queue = &r.log.book().unwrap().queue;
        assert_eq!(queue.len(), 20);
        assert_eq!(queue.iter().collect::<BTreeSet<_>>().len(), 20);
        eprintln!("50k synthetic rows, shuffle 20 (without rendering): {elapsed:?}");
    }

    #[test]
    fn revocation_removes_private_keys_even_from_paused_history() {
        let mut r = Review::samples(3);
        for item in &mut r.items {
            item.capability = Capability::ViewOnly;
        }
        r.items[0].id = "content://example/private".into();
        r.start(photos("all"), "UTC", 1).unwrap();
        r.apply(
            Command::Decide {
                index: 0,
                verdict: Verdict::Keep,
            },
            "UTC",
        )
        .unwrap();
        assert!(!r.view("UTC").to_string().contains("content://"));
        r.replace_selected(r.items[1..].to_vec());
        assert!(!serde_json::to_string(&r).unwrap().contains("content://"));
        assert_eq!(r.view("UTC")["current"], 0);
        assert!(!r.view("UTC")["canUndo"].as_bool().unwrap());
    }

    #[test]
    fn cancel_partial_result_duplicate_and_process_loss_never_replay() {
        let mut r = Review::samples(3);
        r.start(photos("all"), "UTC", 1).unwrap();
        for index in 0..3 {
            r.revision += 1;
            r.apply(
                Command::Decide {
                    index,
                    verdict: Verdict::Mark,
                },
                "UTC",
            )
            .unwrap();
        }
        let prepare = || Command::Prepare {
            indices: vec![0, 1, 2],
        };
        let result = |operation, outcome| Command::Simulate { operation, outcome };
        r.apply(prepare(), "UTC").unwrap();
        r.apply(result(3, Outcome::Cancel), "UTC").unwrap();
        assert_eq!(r.log.decisions.len(), 3);
        assert!(r.apply(result(3, Outcome::Approve), "UTC").is_err());
        r.revision += 1;
        r.apply(prepare(), "UTC").unwrap();
        let mut restored: Review =
            serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        restored.recover();
        assert_eq!(restored.view("UTC")["unresolved"], 3);
        assert!(restored.apply(result(4, Outcome::Approve), "UTC").is_err());
        r.apply(result(4, Outcome::Interrupted), "UTC").unwrap();
        assert_eq!(r.view("UTC")["confirmed"], 2);
        assert_eq!(r.view("UTC")["unresolved"], 1);
        assert_eq!(r.log.decisions.len(), 1);
        assert!(
            r.apply(Command::Prepare { indices: vec![2] }, "UTC")
                .is_err()
        );
    }

    #[test]
    fn overlapping_bookmark_excludes_global_decisions_and_changed_versions() {
        let mut r = Review::samples(20);
        r.start(photos("all"), "UTC", 1).unwrap();
        r.start(photos(&album_key(&r.items[0])), "UTC", 1).unwrap();
        r.apply(
            Command::Decide {
                index: 0,
                verdict: Verdict::Keep,
            },
            "UTC",
        )
        .unwrap();
        r.items[1].version = "new".into();
        r.start(photos("all"), "UTC", 2).unwrap();
        assert_eq!(r.view("UTC")["current"], 2);
        assert_eq!(r.view("UTC")["total"], 6);
    }

    #[test]
    fn readonly_marks_are_blocked_and_skips_follow_unseen_items() {
        let mut r = Review::samples(3);
        r.items[0].capability = Capability::ViewOnly;
        r.start(photos("all"), "UTC", 1).unwrap();
        assert!(
            r.apply(
                Command::Decide {
                    index: 0,
                    verdict: Verdict::Mark
                },
                "UTC"
            )
            .is_err()
        );
        r.apply(
            Command::Decide {
                index: 0,
                verdict: Verdict::Skip,
            },
            "UTC",
        )
        .unwrap();
        r.start(photos("photo"), "UTC", 1).unwrap();
        assert_eq!(r.view("UTC")["current"], 1);
        assert_eq!(r.log.book().unwrap().queue.last(), Some(&r.items[0].key()));
    }
}
