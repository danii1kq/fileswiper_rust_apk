use crate::{
    catalog::{local_date, month, month_key, order},
    ledger::{Book, Ledger, Verdict},
    model::{Capability, Item},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const BATCH: usize = 100;
const TYPES: [&str; 4] = ["photo", "video", "audio", "document"];

fn valid_filter(filter: &str) -> bool {
    if filter == "all" {
        return true;
    }
    // One canonical key per combination, including for the persisted undo stack.
    let mut remaining = TYPES.iter();
    filter.split(',').all(|kind| remaining.any(|t| *t == kind)) && filter != TYPES.join(",")
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Decide {
        index: usize,
        verdict: Verdict,
    },
    Undo,
    Filter {
        family: String,
        sort: String,
    },
    Resume,
    Review {
        global: bool,
    },
    Keep {
        index: usize,
    },
    Order {
        family: String,
        sort: String,
        period: String,
    },
    Restart,
    Confirm {
        indices: Vec<usize>,
    },
}

#[derive(Clone, Serialize, Deserialize)]
struct Selection {
    device: bool,
    family: String,
    sort: String,
    period: String,
    seed: Option<u64>,
    current: String,
    next: Option<String>,
    remaining: usize,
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
    order_initialized: bool,
    resume: Option<Selection>,
    pub last_used: u64,
    shuffle_seed: Option<u64>,
    period: String,
    pending: Vec<String>,
    #[serde(skip)]
    pub device: bool,
    #[serde(skip)]
    catalogue: Arc<Vec<Item>>,
    #[serde(skip)]
    positions: Arc<BTreeMap<String, usize>>,
    #[serde(skip)]
    pub interrupted: bool,
    #[serde(skip)]
    total: usize,
    #[serde(skip)]
    done: usize,
    #[serde(skip)]
    review_global: Option<bool>,
    #[serde(skip)]
    batch: Vec<String>,
    #[serde(skip)]
    mark_count: usize,
    #[serde(skip)]
    scope_count: usize,
}

impl Review {
    /// Returning from Files, a viewer or the background refreshes the current
    /// selection even if all-files access was already granted.
    pub fn load_device(&self, granted: bool, requested: bool, picked: bool) -> bool {
        granted && !picked && (requested || self.device || self.items.is_empty())
    }

    pub fn item(&self, index: usize) -> Result<&Item, String> {
        self.catalogue.get(index).ok_or_else(|| "missing".into())
    }

    pub fn replace(&mut self, mut files: Vec<Item>, device: bool, zone: &str) {
        self.review_global = None;
        self.batch.clear();
        self.device = device;
        self.interrupted = !self.pending.is_empty();
        // Recovery only reconciles visible versions. It never repeats writes.
        self.pending.clear();
        if self.sort.is_empty() || (!self.order_initialized && self.sort == "largest") {
            self.sort = "oldest".into();
        }
        self.order_initialized = true;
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
        if self.sort == "shuffle" {
            // MediaStore can return the same rows in a different order on resume.
            files.sort_unstable_by(|a, b| a.id.cmp(&b.id));
            self.shuffle_seed.get_or_insert_with(rand::random);
        }
        order(
            &mut files,
            &self.sort,
            self.shuffle_seed.unwrap_or_default(),
            count,
        );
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
        self.select(zone);
        if let Some(saved) = self.resume.as_mut() {
            let remaining = self
                .positions
                .iter()
                .filter(|(key, i)| {
                    let item = &self.catalogue[**i];
                    !self.log.decisions.contains_key(*key)
                        && (saved.family == "all"
                            || saved.family.split(',').any(|k| k == item.family))
                        && (saved.period.is_empty() || month(item, zone) == saved.period)
                })
                .count();
            saved.remaining = remaining;
            if remaining == 0 || saved.device != device {
                self.resume = None;
            }
        } else if self.log.book().is_some_and(|b| b.cursor > 0) {
            // A pre-1.6 snapshot only has its active queue.
            self.remember();
        }
    }

    fn remember(&mut self) {
        self.resume = self.log.book().and_then(|book| {
            Some(Selection {
                device: self.device,
                family: self.family.clone(),
                sort: self.sort.clone(),
                period: self.period.clone(),
                seed: self.shuffle_seed,
                current: book.current()?.into(),
                next: book.queue.get(book.cursor + 1).cloned(),
                remaining: self.total.saturating_sub(self.done),
            })
        });
    }

    fn resume_selection(&mut self, zone: &str) -> Result<(), String> {
        let saved = self
            .resume
            .clone()
            .filter(|s| s.device == self.device)
            .ok_or("selection")?;
        self.family = saved.family;
        self.sort = saved.sort;
        self.period = saved.period;
        self.shuffle_seed = saved.seed;
        self.replace(self.catalogue.as_ref().clone(), self.device, zone);
        // A scan can introduce new files before the previously visible one.
        let first = std::iter::once(saved.current)
            .chain(saved.next)
            .find(|key| {
                !self.log.decisions.contains_key(key)
                    && self
                        .positions
                        .get(key)
                        .is_some_and(|&i| self.includes(&self.catalogue[i], zone))
            });
        if let Some(key) = first
            && let Some(book) = self.log.books.get_mut(&self.log.active)
            && book.current() != Some(key.as_str())
        {
            book.queue.retain(|k| k != &key);
            book.queue.insert(book.cursor, key);
        }
        Ok(())
    }

    /// Only requested on the month screen. The swipe response stays bounded.
    pub fn periods(&self, zone: &str) -> Vec<Value> {
        #[derive(Default)]
        struct Summary {
            count: usize,
            done: usize,
            size: u64,
            unknown: usize,
            covers: Vec<(bool, bool, usize)>,
        }
        let mut groups = BTreeMap::<String, Summary>::new();
        for (key, index) in self.positions.iter() {
            let item = &self.catalogue[*index];
            if !self.matches_type(item) {
                continue;
            }
            let done = self.log.decisions.contains_key(key);
            for period in [String::new(), month(item, zone)] {
                let group = groups.entry(period).or_default();
                group.count += 1;
                group.done += usize::from(done);
                group.size = group.size.saturating_add(item.size.unwrap_or_default());
                group.unknown += usize::from(item.size.is_none());
                if matches!(item.family.as_str(), "photo" | "video") {
                    // Stable order across scans. Prefer unseen photos, then
                    // video frames. Keep two alternatives for unsupported files.
                    let rank = (done, item.family == "video", *index);
                    let at = group.covers.partition_point(|v| *v < rank);
                    if at < 3 {
                        group.covers.insert(at, rank);
                        group.covers.truncate(3);
                    }
                }
            }
        }
        let mut result: Vec<_> = groups.into_iter().collect();
        result.sort_by(|(a, _), (b, _)| {
            let rank = |s: &str| match s {
                "" => 0,
                "unknown" => 2,
                _ => 1,
            };
            // The archive is always newest first. Only the files inside a
            // selection follow the user's chosen order.
            rank(a).cmp(&rank(b)).then_with(|| b.cmp(a))
        });
        result
            .into_iter()
            .map(|(period, group)| {
                json!({
                    "period":period, "count":group.count, "done":group.done,
                    "size":group.size.to_string(), "unknown":group.unknown,
                    "covers":group.covers.iter().map(|c| c.2).collect::<Vec<_>>()
                })
            })
            .collect()
    }

    fn matches_type(&self, item: &Item) -> bool {
        self.family == "all" || self.family.split(',').any(|t| t == item.family)
    }

    fn includes(&self, item: &Item, zone: &str) -> bool {
        self.matches_type(item) && (self.period.is_empty() || month(item, zone) == self.period)
    }

    fn select(&mut self, zone: &str) {
        let active = format!("{}/{}/{}", self.family, self.sort, self.period);
        // Decisions are shared across filters. Keep just the current undo stack.
        let keep = self.log.books.get(&active).is_some_and(|book| {
            book.zone == zone
                && book.queue.iter().all(|key| {
                    self.positions
                        .get(key)
                        .is_some_and(|i| self.includes(&self.catalogue[*i], zone))
                })
        });
        self.log.books.retain(|key, _| keep && key == &active);
        self.log.active.clone_from(&active);
        self.total = 0;
        self.done = 0;
        self.scope_count = 0;
        self.mark_count = 0;
        for (key, i) in self.positions.iter() {
            let marked = self
                .log
                .decisions
                .get(key)
                .is_some_and(|d| d.verdict == Verdict::Mark);
            self.mark_count += usize::from(marked);
            if self.includes(&self.catalogue[*i], zone) {
                self.scope_count += usize::from(marked);
                self.total += 1;
                self.done += usize::from(self.log.decisions.contains_key(key));
            }
        }
        self.fill(zone);
    }

    fn fill(&mut self, zone: &str) {
        let active = self.log.active.clone();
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
            .filter(|f| self.includes(f, zone))
            .map(Item::key)
            .filter(|key| !self.log.decisions.contains_key(key))
            .take(BATCH)
            .collect();
        if !queue.is_empty()
            && let Some(book) = self.log.books.get_mut(&active)
        {
            book.refill(queue, BATCH);
        } else if !queue.is_empty() {
            self.log
                .books
                .insert(active, Book::new(self.revision, zone.into(), queue));
        }
    }

    #[cfg(test)]
    fn marks(&self) -> Vec<usize> {
        self.log
            .decisions
            .iter()
            .filter(|(_, d)| d.verdict == Verdict::Mark)
            .filter_map(|(key, _)| self.positions.get(key).copied())
            .collect()
    }

    fn review_indices(&self, zone: &str) -> Vec<usize> {
        self.batch
            .iter()
            .filter_map(|key| {
                let &i = self.positions.get(key)?;
                let allowed = self.review_global? || self.includes(&self.catalogue[i], zone);
                (allowed && self.log.decisions.get(key)?.verdict == Verdict::Mark).then_some(i)
            })
            .collect()
    }

    // Returning from the viewer can reorder the catalogue. Preserve just the
    // versions the person actually saw, even if a group now has fewer rows.
    pub fn restore_review(&mut self, prior: &Self, zone: &str) {
        if self.device != prior.device || self.family != prior.family || self.period != prior.period
        {
            return;
        }
        self.review_global = prior.review_global;
        self.batch.clone_from(&prior.batch);
        self.batch = self
            .review_indices(zone)
            .into_iter()
            .map(|i| self.catalogue[i].key())
            .collect();
    }

    pub fn apply(&mut self, command: Command, zone: &str) -> Result<(), String> {
        if !self.pending.is_empty() {
            return Err("pending".into());
        }
        self.interrupted = false;
        if !matches!(command, Command::Keep { .. } | Command::Confirm { .. }) {
            self.review_global = None;
            self.batch.clear();
        }
        let reviewing = matches!(
            &command,
            Command::Decide { .. }
                | Command::Undo
                | Command::Restart
                | Command::Resume
                | Command::Order { .. }
        );
        match command {
            Command::Filter { family, sort } => {
                let resume = self.resume.clone();
                self.apply(
                    Command::Order {
                        family,
                        sort,
                        period: String::new(),
                    },
                    zone,
                )?;
                self.resume = resume;
            }
            Command::Resume => self.resume_selection(zone)?,
            Command::Review { global } => {
                self.review_global = Some(global);
                self.batch = self
                    .log
                    .decisions
                    .iter()
                    .filter(|(_, d)| d.verdict == Verdict::Mark)
                    .filter_map(|(key, _)| {
                        let i = *self.positions.get(key)?;
                        (global || self.includes(&self.catalogue[i], zone)).then(|| key.clone())
                    })
                    .take(BATCH)
                    .collect();
            }
            Command::Decide { index, verdict } => {
                let item = self.item(index)?;
                if verdict == Verdict::Mark
                    && (!self.device || item.capability != Capability::Trash)
                {
                    return Err("blocked".into());
                }
                let key = item.key();
                self.log.decide(&key, verdict, self.revision)?;
                self.done += 1;
                if verdict == Verdict::Mark {
                    self.mark_count += 1;
                    self.scope_count += 1;
                }
                if self.log.book().and_then(Book::current).is_none() {
                    self.fill(zone);
                }
            }
            Command::Undo => {
                let marked = self
                    .log
                    .book()
                    .and_then(|b| b.undo_verdict(&self.log.decisions))
                    == Some(Verdict::Mark);
                self.log.undo()?;
                if marked {
                    self.mark_count -= 1;
                    self.scope_count -= 1;
                }
                self.done = self.done.saturating_sub(1);
            }
            Command::Keep { index } => {
                let key = self.item(index)?.key();
                if !self.review_indices(zone).contains(&index) {
                    return Err("batch".into());
                }
                self.log.edit_mark(&key, true, self.revision)?;
                self.mark_count -= 1;
                if self.includes(self.item(index)?, zone) {
                    self.scope_count -= 1;
                }
                self.batch.retain(|k| k != &key);
            }
            Command::Order {
                family,
                sort,
                period,
            } => {
                if !valid_filter(&family)
                    || !matches!(
                        sort.as_str(),
                        "largest" | "newest" | "oldest" | "name" | "shuffle"
                    )
                    || (!period.is_empty()
                        && period != "unknown"
                        && (period.len() != 7
                            || chrono::NaiveDate::parse_from_str(
                                &format!("{period}-01"),
                                "%Y-%m-%d",
                            )
                            .is_err()))
                {
                    return Err("order".into());
                }
                self.family = family;
                self.period = period;
                if self.sort != sort {
                    self.shuffle_seed = None;
                    self.sort = sort;
                    self.replace(self.catalogue.as_ref().clone(), self.device, zone);
                } else {
                    self.select(zone);
                }
            }
            Command::Restart => {
                let mut decisions = std::mem::take(&mut self.log.decisions);
                decisions.retain(|key, d| {
                    d.verdict == Verdict::Mark
                        || self
                            .positions
                            .get(key)
                            .is_some_and(|i| !self.includes(&self.catalogue[*i], zone))
                });
                self.log.decisions = decisions;
                self.log.books.clear();
                self.log.edit = None;
                if self.sort == "shuffle" {
                    self.shuffle_seed = None;
                    self.replace(self.catalogue.as_ref().clone(), self.device, zone);
                } else {
                    self.select(zone);
                }
            }
            Command::Confirm { indices } => {
                // Match the complete list in the same order as the reviewed screen.
                if !self.device
                    || indices.is_empty()
                    || indices.len() > BATCH
                    || indices.len() != self.batch.len()
                    || indices != self.review_indices(zone)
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
        if reviewing {
            self.remember();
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
        self.batch.clear();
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
            let date = local_date(item, zone);
            json!({"index":index,"family":item.family,"name":item.name,"album":item.album,
                "month":month_key(date),"size":item.size.map(|n|n.to_string()),
                "date":date.map(|(local,source)|json!({
                    "local":local.format("%Y-%m-%dT%H:%M:%S").to_string(),"source":source
                })),
                "canMark":self.device && item.capability == Capability::Trash && !item.protected})
        };
        let current = book
            .and_then(Book::current)
            .and_then(|k| self.positions.get(k))
            .copied();
        let next = book
            .and_then(|b| b.queue.get(b.cursor + 1))
            .and_then(|k| self.positions.get(k));
        let undo = book.and_then(|b| b.undo_verdict(&self.log.decisions));
        json!({"rev":self.revision,"device":self.device,"interrupted":self.interrupted,
            "resume":self.resume.as_ref().map(|s|json!({"period":s.period,"family":s.family,"sort":s.sort,"remaining":s.remaining})),
            "count":self.catalogue.len(),"family":self.family,"sort":self.sort,"period":self.period,
            "current":current.map(row),"next":next,"marks":self.review_indices(zone).into_iter().map(row).collect::<Vec<_>>(),
            "reviewOpen":self.review_global.is_some(),"markCount":self.mark_count,"scopeCount":self.scope_count,"cursor":self.done,"total":self.total,
            "nextFamily":next.map(|&i| &self.catalogue[i].family),
            "canUndo":undo.is_some(),"undoVerdict":undo})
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
    fn resume_survives_filter_global_review_reload_and_missing_file() {
        let mut r = library(120);
        r.apply(
            Command::Order {
                family: "photo,video".into(),
                sort: "shuffle".into(),
                period: "".into(),
            },
            "UTC",
        )
        .unwrap();
        let index = r.view("UTC")["current"]["index"].as_u64().unwrap() as usize;
        mark(&mut r, index);
        let saved = r.resume.clone().unwrap();
        let files = r.catalogue.as_ref().clone();
        let mut legacy = serde_json::to_value(&r).unwrap();
        legacy.as_object_mut().unwrap().remove("resume");
        let mut migrated: Review = serde_json::from_value(legacy).unwrap();
        migrated.replace(files.clone(), true, "UTC");
        assert_eq!(migrated.resume.unwrap().current, saved.current);
        r.apply(
            Command::Filter {
                family: "audio".into(),
                sort: "name".into(),
            },
            "UTC",
        )
        .unwrap();
        r.apply(Command::Review { global: true }, "UTC").unwrap();
        let json = serde_json::to_string(&r).unwrap();
        for missing in [false, true] {
            let mut opened: Review = serde_json::from_str(&json).unwrap();
            opened.replace(
                files
                    .iter()
                    .rev()
                    .filter(|f| !missing || f.key() != saved.current)
                    .cloned()
                    .collect(),
                true,
                "UTC",
            );
            opened.apply(Command::Resume, "UTC").unwrap();
            assert_eq!(opened.shuffle_seed, saved.seed);
            assert_eq!(opened.family, "photo,video");
            assert_eq!(
                opened.resume.unwrap().current,
                if missing {
                    saved.next.clone().unwrap()
                } else {
                    saved.current.clone()
                }
            );
        }
    }

    #[test]
    fn shuffled_filter_resumes_and_shares_month_progress() {
        let mut r = library(260);
        assert_eq!(r.sort, "oldest");
        assert!(
            r.catalogue
                .windows(2)
                .all(|w| w[0].date_ms() <= w[1].date_ms())
        );
        let select = |r: &mut Review, family: &str, period: &str| {
            r.apply(
                Command::Order {
                    family: family.into(),
                    sort: "shuffle".into(),
                    period: period.into(),
                },
                "UTC",
            )
        };
        for bad in ["", "audio,audio", "photo,all", "photo,x", "video,photo"] {
            assert!(select(&mut r, bad, "").is_err());
        }
        select(&mut r, "photo,video", "").unwrap();
        assert_eq!(r.total, 130);
        let mut rows = r.catalogue.as_ref().clone();
        rows.reverse();
        let mut resumed: Review =
            serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        resumed.replace(rows, true, "UTC");
        assert_eq!(resumed.catalogue, r.catalogue);
        let mut visited = std::collections::HashSet::new();
        for n in 1..=130 {
            let i = r.view("UTC")["current"]["index"].as_u64().unwrap() as usize;
            assert!(matches!(r.catalogue[i].family.as_str(), "photo" | "video"));
            assert!(visited.insert(i));
            let keep = Command::Decide {
                index: i,
                verdict: Verdict::Keep,
            };
            r.apply(keep, "UTC").unwrap();
            if n == BATCH {
                r.apply(Command::Undo, "UTC").unwrap();
                assert_eq!(r.done, n - 1);
                mark(&mut r, i);
            }
        }
        let groups = r.periods("UTC");
        assert!(groups.iter().all(|g| g["count"] == g["done"]));
        let month = groups[1]["period"].as_str().unwrap();
        select(&mut r, "photo", month).unwrap();
        let before = r.total;
        let seed = r.shuffle_seed;
        r.apply(Command::Restart, "UTC").unwrap();
        assert_ne!(seed, r.shuffle_seed);
        assert_eq!(r.total, before);
        assert_eq!(r.marks().len(), 1);
        let i = r.view("UTC")["current"]["index"].as_u64().unwrap() as usize;
        assert_eq!(r.catalogue[i].family, "photo");
        assert_eq!(super::month(&r.catalogue[i], "UTC"), month);
        select(&mut r, "photo,video", "").unwrap();
        assert!(r.done >= 130 - before && r.done < 130);
    }

    #[test]
    fn external_navigation_keeps_the_manual_scope_until_explicitly_switched() {
        let mut review = library(1);
        assert!(review.load_device(true, false, false));
        assert!(!review.load_device(true, false, true));
        let mut item = review.item(0).unwrap().clone();
        item.capability = Capability::ViewOnly;
        review.replace(vec![item], false, "UTC");
        assert!(!review.load_device(true, false, false));
        assert!(review.load_device(true, true, false));
        assert!(!review.load_device(false, true, false));
    }

    #[test]
    fn card_and_marks_show_the_same_local_timestamp_as_the_month() {
        let mut r = library(1);
        let mut item = r.item(0).unwrap().clone();
        item.taken_ms = Some(1_735_689_599_000);
        item.modified_ms = Some(1_735_689_600_000);
        item.added_ms = Some(1_735_689_601_000);
        for (family, source, stamp) in [
            ("photo", "taken", "2025-01-01T02:59:59"),
            ("video", "taken", "2025-01-01T02:59:59"),
            ("document", "modified", "2025-01-01T03:00:00"),
            ("audio", "added", "2025-01-01T03:00:01"),
        ] {
            if family == "audio" {
                item.modified_ms = None;
            }
            item.family = family.into();
            r.replace(vec![item.clone()], true, "UTC");
            let current = &r.view("Europe/Moscow")["current"];
            assert_eq!(current["month"], "2025-01");
            assert_eq!(current["date"], json!({"source":source,"local":stamp}));
            mark(&mut r, 0);
            r.apply(Command::Review { global: true }, "UTC").unwrap();
            assert_eq!(r.view("GMT+03:00")["marks"][0]["date"], current["date"]);
            r.apply(Command::Undo, "UTC").unwrap();
        }
        item.added_ms = None;
        r.replace(vec![item], true, "UTC");
        assert!(r.view("UTC")["current"]["date"].is_null());
    }

    #[test]
    fn newest_month_opens_on_its_earliest_file_by_default() {
        let mut r = Review::default();
        let mut files = fixtures::scale(4);
        for (item, stamp) in files.iter_mut().zip([
            Some(1_735_776_000_000), // Jan 2
            Some(1_735_689_600_000), // Jan 1
            Some(1_735_689_599_000), // Dec 31
            None,
        ]) {
            item.taken_ms = stamp;
            item.modified_ms = stamp;
            item.added_ms = None;
        }
        let first = files[1].name.clone();
        r.replace(files, true, "UTC");
        assert_eq!(r.sort, "oldest");
        for mode in ["oldest", "newest", "shuffle", "name", "largest"] {
            r.apply(
                Command::Order {
                    family: "all".into(),
                    sort: mode.into(),
                    period: "2025-01".into(),
                },
                "UTC",
            )
            .unwrap();
            let periods = r.periods("UTC");
            assert_eq!(
                periods.iter().map(|g| &g["period"]).collect::<Vec<_>>(),
                ["", "2025-01", "2024-12", "unknown"]
            );
            if mode == "oldest" {
                assert_eq!(r.view("UTC")["current"]["name"], first);
            }
        }
    }

    #[test]
    fn months_filter_counts_and_restart_respect_the_selected_scope() {
        let mut r = library(4);
        let mut files = r.catalogue.as_ref().clone();
        for (i, f) in files.iter_mut().enumerate() {
            f.family = if i == 1 { "video" } else { "photo" }.into();
            f.added_ms = None;
            f.modified_ms = None;
            f.taken_ms = [
                Some(1735689600001),
                Some(1735689600000),
                Some(1733011200000),
                None,
            ][i];
            f.size = [Some(40), Some(30), Some(20), None][i];
        }
        r.sort = "newest".into();
        r.log.books.clear();
        r.replace(files, true, "UTC");
        let groups = r.periods("UTC");
        assert_eq!(
            groups.iter().map(|g| &g["period"]).collect::<Vec<_>>(),
            ["", "2025-01", "2024-12", "unknown"]
        );
        assert_eq!(groups[1]["size"], "70");
        assert_eq!(groups[1]["covers"], json!([0, 1]));
        assert_eq!(groups[2]["covers"], json!([2]));
        assert_eq!(groups[0]["unknown"], 1);
        let select = |r: &mut Review, period: &str| {
            r.apply(
                Command::Order {
                    family: "photo".into(),
                    sort: "newest".into(),
                    period: period.into(),
                },
                "UTC",
            )
        };
        select(&mut r, "2025-01").unwrap();
        assert_eq!(r.periods("UTC")[1]["count"], 1);
        assert_eq!(r.periods("UTC")[1]["covers"], json!([0]));
        assert_eq!(r.view("UTC")["total"], 1);
        mark(&mut r, 0);
        assert!(r.view("UTC")["current"].is_null());
        select(&mut r, "2024-12").unwrap();
        assert_eq!(r.view("UTC")["current"]["index"], 2);
        r.apply(
            Command::Decide {
                index: 2,
                verdict: Verdict::Keep,
            },
            "UTC",
        )
        .unwrap();
        select(&mut r, "unknown").unwrap();
        assert_eq!(r.view("UTC")["current"]["index"], 3);
        r.apply(Command::Restart, "UTC").unwrap();
        assert_eq!(r.periods("UTC")[0]["done"], 2);
        select(&mut r, "2024-12").unwrap();
        assert!(r.view("UTC")["current"].is_null());
        r.apply(Command::Restart, "UTC").unwrap();
        assert_eq!(r.view("UTC")["current"]["index"], 2);
        assert_eq!(r.marks(), [0]);
        assert!(select(&mut r, "2025-13").is_err());
    }

    #[test]
    fn capture_time_changes_cannot_leave_a_card_in_the_wrong_month() {
        let mut r = library(1);
        let mut files = r.catalogue.as_ref().clone();
        files[0].family = "photo".into();
        files[0].taken_ms = Some(1735689600000);
        files[0].modified_ms = Some(1733011200000);
        r.replace(files.clone(), true, "UTC");
        r.apply(
            Command::Order {
                family: "all".into(),
                sort: "largest".into(),
                period: "2025-01".into(),
            },
            "UTC",
        )
        .unwrap();
        assert_eq!(r.view("UTC")["total"], 1);
        files[0].taken_ms = None;
        r.replace(files, true, "UTC");
        assert_eq!(r.view("UTC")["total"], 0);
        assert!(r.view("UTC")["current"].is_null());
        assert_eq!(r.periods("UTC")[1]["period"], "2024-12");
    }

    #[test]
    fn month_and_type_scope_is_independent_of_global_review() {
        let mut r = library(27);
        let mut files = r.catalogue.as_ref().clone();
        for (i, f) in files.iter_mut().enumerate() {
            f.family = if i < 10 { "video" } else { "photo" }.into();
            f.taken_ms = match i {
                25 => Some(1735689600000),
                26 => None,
                _ => Some(1738368000000),
            };
            f.modified_ms = None;
            f.added_ms = None;
        }
        r.log.books.clear();
        r.replace(files, true, "UTC");
        for i in 0..27 {
            mark(&mut r, i);
        }
        for (period, count) in [("unknown", 1), ("2025-03", 0), ("", 17), ("2025-02", 15)] {
            r.apply(
                Command::Order {
                    family: "photo".into(),
                    sort: "shuffle".into(),
                    period: period.into(),
                },
                "UTC",
            )
            .unwrap();
            r.apply(Command::Review { global: false }, "UTC").unwrap();
            assert_eq!(r.review_indices("UTC").len(), count);
        }
        let selected = r.review_indices("UTC");
        assert!(
            r.apply(Command::Review{global:true},"UTC").unwrap();
        r.apply(Command::Confirm { indices: r.marks() }, "UTC")
                .is_err()
        );
        r.apply(Command::Confirm { indices: selected }, "UTC")
            .unwrap();
        assert_eq!(
            r.commit_trash(
                |item| item.family == "photo" && month(item, "UTC") == "2025-02",
                "UTC"
            ),
            (15, 0)
        );
        r.apply(Command::Review { global: true }, "UTC").unwrap();
        assert_eq!(r.review_indices("UTC").len(), 12);
    }

    #[test]
    fn immediate_start_undo_and_exact_confirmation_only() {
        let mut r = library(3);
        assert_eq!(r.view("UTC")["current"]["index"], 0);
        assert_eq!(r.view("UTC")["nextFamily"], r.item(1).unwrap().family);
        mark(&mut r, 0);
        assert_eq!(r.view("UTC")["undoVerdict"], "mark");
        r.apply(Command::Undo, "UTC").unwrap();
        assert!(r.view("UTC")["undoVerdict"].is_null());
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
        r.apply(Command::Review { global: true }, "UTC").unwrap();
        r.apply(Command::Keep { index: 0 }, "UTC").unwrap();
        assert!(r.marks().is_empty());
    }

    #[test]
    fn immutable_group_rejects_reordering_and_stale_catalogue() {
        let mut r = library(100);
        for i in 0..100 {
            mark(&mut r, i);
        }
        r.apply(Command::Review { global: true }, "UTC").unwrap();
        let mut indices = r.review_indices("UTC");
        indices.swap(0, 1);
        assert!(r.apply(Command::Confirm { indices }, "UTC").is_err());
        let indices = r.review_indices("UTC");
        r.replace(r.catalogue.as_ref().clone(), true, "UTC");
        assert!(
            r.apply(
                Command::Confirm {
                    indices: indices.clone()
                },
                "UTC"
            )
            .is_err()
        );
        r.apply(Command::Review { global: true }, "UTC").unwrap();
        r.apply(
            Command::Confirm {
                indices: indices.clone(),
            },
            "UTC",
        )
        .unwrap();
        let mut n = 0;
        assert_eq!(
            r.commit_trash(
                |_| {
                    n += 1;
                    n <= 97
                },
                "UTC"
            ),
            (97, 3)
        );
        assert_eq!(r.marks().len(), 3);
        assert!(r.apply(Command::Confirm { indices }, "UTC").is_err());
    }

    #[test]
    fn partial_success_preserves_failed_marks_and_never_replays() {
        let mut r = library(3);
        mark(&mut r, 0);
        mark(&mut r, 1);
        r.apply(Command::Review { global: true }, "UTC").unwrap();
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
    #[ignore = "disk benchmark, run explicitly"]
    fn measure_swipes() {
        use std::time::Instant;
        let path =
            std::env::temp_dir().join(format!("fileswiper-bench-{}.db", rand::random::<u64>()));
        let db = crate::store::Store::open(&path).unwrap();
        let mut r = library(50_000);
        for i in 0..1000 {
            let start = Instant::now();
            let mut next = r.clone();
            mark(&mut next, i);
            let before = Instant::now();
            db.save("device", r.revision, &next).unwrap();
            let save = before.elapsed();
            let payload = next.view("UTC").to_string();
            if matches!(i + 1, 1 | 100 | 101 | 1000) {
                println!(
                    "marks={} total={:?} save={:?} reply={} snapshot={}",
                    i + 1,
                    start.elapsed(),
                    save,
                    payload.len(),
                    serde_json::to_vec(&next).unwrap().len()
                );
            }
            r = next;
        }
        drop(db);
        std::fs::remove_file(path).unwrap();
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
    fn review_groups_are_bounded_and_never_silently_refilled() {
        for count in [0, 1, 99, 100, 101, 105, 350] {
            let mut r = library(count);
            for i in 0..count {
                mark(&mut r, i);
            }
            let mut batches = vec![];
            while r.mark_count > 0 {
                r.apply(Command::Review { global: false }, "UTC").unwrap();
                let mut indices = r.review_indices("UTC");
                assert_eq!(indices.len(), r.mark_count.min(100));
                if count == 105 && batches.is_empty() {
                    let index = indices.remove(2);
                    r.apply(Command::Keep { index }, "UTC").unwrap();
                    assert_eq!(indices, r.review_indices("UTC"));
                    assert_eq!(r.scope_count, 104);
                    let previous = r.clone();
                    r.replace(previous.catalogue.as_ref().clone(), true, "UTC");
                    r.restore_review(&previous, "UTC");
                    assert_eq!(r.review_indices("UTC"), indices);
                }
                batches.push(indices.len());
                r.apply(Command::Confirm { indices }, "UTC").unwrap();
                let result = r.commit_trash(|_| true, "UTC");
                assert_eq!(result, (*batches.last().unwrap(), 0));
                assert!(!r.pending());
            }
            assert_eq!(batches.len(), count.div_ceil(100));
            if count == 105 {
                assert_eq!(batches, [99, 5]);
            }
            if count == 350 {
                assert_eq!(batches, [100, 100, 100, 50]);
            }
        }
    }

    #[test]
    fn limit_rollover_and_optional_order_preserve_marks() {
        let mut r = library(101);
        for i in 0..100 {
            mark(&mut r, i);
        }
        assert_eq!(r.view("UTC")["current"]["index"], 100);
        mark(&mut r, 100);
        assert_eq!(r.mark_count, 101);
        assert!(r.view("UTC")["marks"].as_array().unwrap().is_empty());
        r.apply(Command::Undo, "UTC").unwrap();
        assert_eq!(r.view("UTC")["current"]["index"], 100);
        r.apply(
            Command::Order {
                family: "photo".into(),
                sort: "newest".into(),
                period: String::new(),
            },
            "UTC",
        )
        .unwrap();
        assert_eq!(r.marks().len(), 100);
    }
}
