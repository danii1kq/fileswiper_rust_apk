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
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Review {
    pub revision: u32,
    pub items: Vec<Item>,
    log: Ledger,
    scope: Scope,
    protected: BTreeSet<String>,
}

fn album_key(item: &Item) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    item.album_id.hash(&mut h);
    format!("album:{:x}", h.finish())
}

impl Review {
    pub fn samples(count: usize) -> Self {
        let mut items = fixtures::tiny();
        items.truncate(count);
        Self {
            items,
            ..Self::default()
        }
    }

    fn allowed(&self, item: &Item) -> bool {
        !item.protected && !self.protected.contains(&album_key(item))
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
        }
        Ok(())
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
                    "verdict": decision.map(|d| d.verdict), "session": decision.map(|d| d.session)
                })
            })
            .collect();
        json!({
            "rev": self.revision, "rows": rows, "scope": self.scope, "current": current,
            "cursor": book.map_or(0, |b| b.cursor), "total": book.map_or(0, |b| b.queue.len()),
            "session": book.map(|b| b.id), "canUndo": book.is_some_and(|b| b.can_undo(&self.log.decisions)),
            "canRestore": self.log.can_restore(),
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
