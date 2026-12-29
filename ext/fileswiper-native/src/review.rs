use crate::{
    catalog::{month, order},
    ledger::{Book, Ledger, Verdict},
    model::{Capability, Item},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const BATCH: usize = 100;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Decide { index: usize, verdict: Verdict },
    Undo,
    Keep { index: usize },
    Order { family: String, sort: String },
    Restart,
    Confirm { indices: Vec<usize> },
}

// Only SAF selections need persisted file metadata. MediaStore is the source of
// truth for the device catalogue. A swipe never copies or serializes that list.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Review {
    pub revision: u32,
    pub items: Vec<Item>,
    log: Ledger,
    family: String,
    sort: String,
    pending: Vec<String>,
    #[serde(skip)]
    pub device: bool,
    #[serde(skip)]
    catalogue: Arc<Vec<Item>>,
    #[serde(skip)]
    positions: Arc<BTreeMap<String, usize>>,
    #[serde(skip)]
    pub interrupted: bool,
}

impl Review {
    pub fn item(&self, index: usize) -> Result<&Item, String> {
        self.catalogue.get(index).ok_or_else(|| "missing".into())
    }

    pub fn replace(&mut self, mut files: Vec<Item>, device: bool, zone: &str) {
        self.device = device;
        self.interrupted = !self.pending.is_empty();
        // Recovery only reconciles visible versions. It never repeats writes.
        self.pending.clear();
        if self.sort.is_empty() {
            self.sort = "largest".into();
        }
        if self.family.is_empty() {
            self.family = "all".into();
        }
        let mut seen = std::collections::HashSet::new();
        files.retain(|f| !f.protected && seen.insert(f.id.clone()));
        if !device {
            files.retain(|f| f.capability == Capability::ViewOnly);
            self.items = files.clone();
        }
        let count = files.len();
        order(&mut files, &self.sort, 0, count);
        self.positions = Arc::new(
            files
                .iter()
                .enumerate()
                .map(|(i, f)| (f.key(), i))
                .collect(),
        );
        self.catalogue = Arc::new(files);
        self.log
            .retain_accessible(&self.positions.keys().cloned().collect());
        self.fill(zone);
    }

    fn fill(&mut self, zone: &str) {
        let active = format!("{}/{}", self.family, self.sort);
        self.log.active.clone_from(&active);
        if let Some(book) = self.log.books.get_mut(&active) {
            let mut tail = book.queue.split_off(book.cursor);
            tail.retain(|k| !self.log.decisions.contains_key(k));
            book.queue.extend(tail);
            if book.current().is_some() {
                return;
            }
        }
        let queue: Vec<_> = self
            .catalogue
            .iter()
            .filter(|f| self.family == "all" || f.family == self.family)
            .map(Item::key)
            .filter(|key| !self.log.decisions.contains_key(key))
            .take(BATCH)
            .collect();
        if !queue.is_empty() {
            self.log
                .books
                .insert(active, Book::new(self.revision, zone.into(), queue));
        }
    }

    fn marks(&self) -> Vec<usize> {
        self.log
            .decisions
            .iter()
            .filter(|(_, d)| d.verdict == Verdict::Mark)
            .filter_map(|(key, _)| self.positions.get(key).copied())
            .collect()
    }

    pub fn apply(&mut self, command: Command, zone: &str) -> Result<(), String> {
        if !self.pending.is_empty() {
            return Err("pending".into());
        }
        self.interrupted = false;
        match command {
            Command::Decide { index, verdict } => {
                let item = self.item(index)?;
                if verdict == Verdict::Mark
                    && (!self.device
                        || item.capability != Capability::Trash
                        || self.marks().len() >= BATCH)
                {
                    return Err("blocked".into());
                }
                let key = item.key();
                self.log.decide(&key, verdict, self.revision)?;
                if self.log.book().and_then(Book::current).is_none() {
                    self.fill(zone);
                }
            }
            Command::Undo => self.log.undo()?,
            Command::Keep { index } => {
                let key = self.item(index)?.key();
                self.log.edit_mark(&key, true, self.revision)?;
            }
            Command::Order { family, sort } => {
                if !matches!(
                    family.as_str(),
                    "all" | "photo" | "video" | "audio" | "document"
                ) || !matches!(sort.as_str(), "largest" | "newest" | "oldest" | "name")
                {
                    return Err("order".into());
                }
                self.family = family;
                if self.sort != sort {
                    self.sort = sort;
                    self.replace(self.catalogue.as_ref().clone(), self.device, zone);
                } else {
                    self.fill(zone);
                }
            }
            Command::Restart => {
                self.log.decisions.retain(|_, d| d.verdict == Verdict::Mark);
                self.log.books.clear();
                self.log.edit = None;
                self.fill(zone);
            }
            Command::Confirm { indices } => {
                // Match the complete list in the same order as the reviewed screen.
                if !self.device
                    || indices.is_empty()
                    || indices.len() > BATCH
                    || indices != self.marks()
                {
                    return Err("batch".into());
                }
                self.pending = indices
                    .into_iter()
                    .map(|index| {
                        let item = self.item(index)?;
                        if item.capability != Capability::Trash || item.protected {
                            return Err("blocked".into());
                        }
                        Ok(item.key())
                    })
                    .collect::<Result<_, String>>()?;
            }
        }
        Ok(())
    }

    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn commit_trash(
        &mut self,
        mut trash: impl FnMut(&Item) -> bool,
        zone: &str,
    ) -> (usize, usize) {
        let batch = std::mem::take(&mut self.pending);
        let mut confirmed = 0;
        let mut removed = std::collections::HashSet::new();
        for key in &batch {
            if let Some(&i) = self.positions.get(key)
                && let Ok(item) = self.item(i)
                && item.capability == Capability::Trash
                && !item.protected
                && trash(item)
            {
                removed.insert(i);
                confirmed += 1;
            }
        }
        if confirmed != 0 {
            let files = self
                .catalogue
                .iter()
                .enumerate()
                .filter(|(i, _)| !removed.contains(i))
                .map(|(_, f)| f.clone())
                .collect();
            self.replace(files, true, zone);
        }
        (confirmed, batch.len() - confirmed)
    }

    pub fn view(&self, zone: &str) -> Value {
        let book = self.log.book();
        let row = |index: usize| {
            let item = &self.catalogue[index];
            json!({"index":index,"family":item.family,"name":item.name,"album":item.album,
                "month":month(item,zone),"size":item.size.map(|n|n.to_string()),
                "canMark":self.device && item.capability == Capability::Trash && !item.protected})
        };
        let current = book
            .and_then(Book::current)
            .and_then(|k| self.positions.get(k))
            .copied();
        let next = book
            .and_then(|b| b.queue.get(b.cursor + 1))
            .and_then(|k| self.positions.get(k));
        json!({"rev":self.revision,"device":self.device,"interrupted":self.interrupted,
            "count":self.catalogue.len(),"family":self.family,"sort":self.sort,
            "current":current.map(row),"next":next,"marks":self.marks().into_iter().map(row).collect::<Vec<_>>(),
            "cursor":book.map_or(0,|b|b.cursor),"total":book.map_or(0,|b| b.queue.len()),
            "canUndo":book.is_some_and(|b|b.can_undo(&self.log.decisions))})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn library(n: usize) -> Review {
        let mut r = Review::default();
        let mut rows = fixtures::scale(n);
        for f in &mut rows {
            f.capability = Capability::Trash;
            f.id.insert_str(0, "content://example/");
        }
        r.replace(rows, true, "UTC");
        r
    }

    fn mark(r: &mut Review, index: usize) {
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

    #[test]
    fn immediate_start_undo_and_exact_confirmation_only() {
        let mut r = library(3);
        assert_eq!(r.view("UTC")["current"]["index"], 0);
        mark(&mut r, 0);
        r.apply(Command::Undo, "UTC").unwrap();
        assert!(r.marks().is_empty());
        mark(&mut r, 0);
        assert!(
            r.apply(Command::Confirm { indices: vec![1] }, "UTC")
                .is_err()
        );
        assert!(
            r.apply(
                Command::Confirm {
                    indices: vec![0, 0]
                },
                "UTC"
            )
            .is_err()
        );
        r.apply(Command::Keep { index: 0 }, "UTC").unwrap();
        assert!(r.marks().is_empty());
    }

    #[test]
    fn partial_success_preserves_failed_marks_and_never_replays() {
        let mut r = library(3);
        mark(&mut r, 0);
        mark(&mut r, 1);
        r.apply(Command::Confirm { indices: r.marks() }, "UTC")
            .unwrap();
        let mut after: Review = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        after.replace(r.catalogue.as_ref().clone(), true, "UTC");
        assert!(after.interrupted && !after.pending());
        assert_eq!(after.commit_trash(|_| panic!("replay"), "UTC"), (0, 0));
        let id = r.item(0).unwrap().id.clone();
        assert_eq!(r.commit_trash(|f| f.id == id, "UTC"), (1, 1));
        assert_eq!(r.marks().len(), 1);
        assert_eq!(r.view("UTC")["count"], 2);
        assert!(!r.view("UTC").to_string().contains("content://"));
    }

    #[test]
    fn revocation_and_new_versions_drop_old_decisions() {
        let mut r = library(3);
        mark(&mut r, 0);
        let mut files = r.catalogue.as_ref().clone();
        files[0].version.push('2');
        r.replace(files, true, "UTC");
        assert!(r.marks().is_empty());
        r.replace(vec![], false, "UTC");
        assert!(!serde_json::to_string(&r).unwrap().contains("content://"));
        assert!(r.view("UTC")["current"].is_null());
    }

    #[test]
    fn view_only_cannot_be_trashed() {
        let mut r = library(1);
        let mut f = r.item(0).unwrap().clone();
        f.capability = Capability::ViewOnly;
        r.replace(vec![f], false, "UTC");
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
        assert!(
            r.apply(Command::Confirm { indices: vec![0] }, "UTC")
                .is_err()
        );
    }

    #[test]
    fn catalogue_size_does_not_determine_swipe_payload() {
        let mut r = library(50_000);
        mark(&mut r, 0);
        assert!(serde_json::to_vec(&r).unwrap().len() < 20_000);
        assert!(r.view("UTC").to_string().len() < 1500);
        assert!(
            r.apply(
                Command::Decide {
                    index: 0,
                    verdict: Verdict::Keep
                },
                "UTC"
            )
            .is_err()
        );
    }

    #[test]
    fn limit_rollover_and_optional_order_preserve_marks() {
        let mut r = library(101);
        for i in 0..100 {
            mark(&mut r, i);
        }
        assert_eq!(r.view("UTC")["current"]["index"], 100);
        assert!(
            r.apply(
                Command::Decide {
                    index: 100,
                    verdict: Verdict::Mark
                },
                "UTC"
            )
            .is_err()
        );
        r.apply(
            Command::Order {
                family: "photo".into(),
                sort: "newest".into(),
            },
            "UTC",
        )
        .unwrap();
        assert_eq!(r.marks().len(), 100);
    }
}
