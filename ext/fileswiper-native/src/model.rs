use serde::{Deserialize, Serialize};

/// A reference to one version of a file exposed by a provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub version: String,
    pub name: String,
    pub family: String,
    pub album_id: String,
    pub album: String,
    pub size: Option<u64>,
    pub taken_ms: Option<i64>,
    pub modified_ms: Option<i64>,
    pub added_ms: Option<i64>,
    pub capability: Capability,
    pub protected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capability {
    Trash,
    Permanent,
    ViewOnly,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DateSource {
    Taken,
    Modified,
    Added,
}

const MAX_DATE_MS: i64 = 4_102_444_800_000; // 2100-01-01T00:00:00Z

fn trusted(ms: Option<i64>) -> Option<i64> {
    ms.filter(|&ms| ms > 0 && ms <= MAX_DATE_MS)
}

impl Item {
    /// Opaque, collision-safe key for this exact item version.
    pub fn key(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.id.len(),
            self.id,
            self.version.len(),
            self.version
        )
    }

    /// Primary grouping date in UTC milliseconds, or `None` for Date unknown.
    pub fn date_ms(&self) -> Option<i64> {
        self.date().map(|(ms, _)| ms)
    }

    pub fn date(&self) -> Option<(i64, DateSource)> {
        if matches!(self.family.as_str(), "photo" | "video")
            && let Some(ms) = trusted(self.taken_ms)
        {
            return Some((ms, DateSource::Taken));
        }
        trusted(self.modified_ms)
            .map(|ms| (ms, DateSource::Modified))
            .or_else(|| trusted(self.added_ms).map(|ms| (ms, DateSource::Added)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderError {
    Denied,
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderError::Denied => f.write_str("access denied"),
        }
    }
}

impl std::error::Error for ProviderError {}

pub trait Provider {
    /// Current rows in the provider's current order.
    fn list(&self) -> Result<Vec<Item>, ProviderError>;

    /// Current state of one item; `Ok(None)` means the file is missing.
    fn lookup(&self, id: &str) -> Result<Option<Item>, ProviderError>;
}

/// In-memory provider for tests. No real file access.
#[derive(Clone, Debug, Default)]
pub struct FakeProvider {
    items: Vec<Item>,
    denied: bool,
}

impl FakeProvider {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items,
            denied: false,
        }
    }

    pub fn set_denied(&mut self, denied: bool) {
        self.denied = denied;
    }

    /// Replaces a row, for example with a new version or changed metadata.
    pub fn replace(&mut self, item: Item) -> bool {
        match self.items.iter_mut().find(|slot| slot.id == item.id) {
            Some(slot) => {
                *slot = item;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<Item> {
        let index = self.items.iter().position(|item| item.id == id)?;
        Some(self.items.remove(index))
    }

    pub fn reorder(&mut self, f: impl FnOnce(&mut Vec<Item>)) {
        f(&mut self.items);
    }
}

impl Provider for FakeProvider {
    fn list(&self) -> Result<Vec<Item>, ProviderError> {
        if self.denied {
            Err(ProviderError::Denied)
        } else {
            Ok(self.items.clone())
        }
    }

    fn lookup(&self, id: &str) -> Result<Option<Item>, ProviderError> {
        if self.denied {
            return Err(ProviderError::Denied);
        }
        Ok(self.items.iter().find(|item| item.id == id).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, version: &str) -> Item {
        Item {
            id: id.to_string(),
            version: version.to_string(),
            name: format!("{id}.jpg"),
            family: "photo".to_string(),
            album_id: "album".to_string(),
            album: "Альбом".to_string(),
            size: Some(1024),
            taken_ms: None,
            modified_ms: None,
            added_ms: None,
            capability: Capability::Trash,
            protected: false,
        }
    }

    #[test]
    fn key_is_collision_safe() {
        let a = sample("a:b", "c");
        let b = sample("a", "b:c");
        assert_ne!(a.key(), b.key());
        assert_eq!(a.key(), sample("a:b", "c").key());
        assert_ne!(a.key(), sample("a:b", "d").key());
    }

    #[test]
    fn date_falls_back_and_rejects_implausible_values() {
        let mut item = sample("photo", "1");
        item.taken_ms = Some(0);
        item.modified_ms = Some(-5);
        item.added_ms = Some(1_775_000_000_000);
        assert_eq!(item.date_ms(), Some(1_775_000_000_000));

        item.added_ms = Some(MAX_DATE_MS + 1);
        assert_eq!(item.date_ms(), None);

        item.added_ms = Some(100);
        item.modified_ms = Some(200);
        assert_eq!(item.date_ms(), Some(200));

        item.taken_ms = Some(300);
        assert_eq!(item.date_ms(), Some(300));

        item.taken_ms = Some(MAX_DATE_MS);
        assert_eq!(item.date_ms(), Some(MAX_DATE_MS));

        item.taken_ms = None;
        item.modified_ms = None;
        assert_eq!(item.date_ms(), Some(100));
    }

    #[test]
    fn audio_and_documents_prefer_modification() {
        let mut item = sample("doc", "1");
        item.family = "document".to_string();
        item.taken_ms = Some(100);
        item.modified_ms = Some(200);
        item.added_ms = Some(300);
        assert_eq!(item.date_ms(), Some(200));

        item.family = "audio".to_string();
        item.modified_ms = None;
        assert_eq!(item.date_ms(), Some(300));
    }

    #[test]
    fn denial_blocks_list_and_lookup() {
        let mut fake = FakeProvider::new(vec![sample("a", "1")]);
        assert_eq!(fake.list().unwrap().len(), 1);
        assert!(fake.lookup("a").unwrap().is_some());

        fake.set_denied(true);
        assert_eq!(fake.list(), Err(ProviderError::Denied));
        assert_eq!(fake.lookup("a"), Err(ProviderError::Denied));

        fake.set_denied(false);
        assert!(fake.list().is_ok());
        assert!(fake.lookup("a").unwrap().is_some());
    }

    #[test]
    fn stale_changes_and_missing_files_are_visible() {
        let mut fake = FakeProvider::new(vec![sample("a", "1"), sample("b", "1")]);
        let old = fake.lookup("a").unwrap().unwrap();

        let mut changed = old.clone();
        changed.version = "2".to_string();
        changed.size = Some(2048);
        assert!(fake.replace(changed));

        let current = fake.lookup("a").unwrap().unwrap();
        assert_eq!(current.version, "2");
        assert_ne!(old.key(), current.key());

        assert_eq!(fake.remove("b").unwrap().id, "b");
        assert_eq!(fake.lookup("b").unwrap(), None);
        assert_eq!(fake.remove("b"), None);
        assert!(!fake.replace(sample("missing", "1")));
    }

    #[test]
    fn reordering_changes_list_order() {
        let mut fake = FakeProvider::new(vec![sample("a", "1"), sample("b", "1")]);
        fake.reorder(|items| items.reverse());
        let ids: Vec<String> = fake
            .list()
            .unwrap()
            .into_iter()
            .map(|item| item.id)
            .collect();
        assert_eq!(ids, vec!["b", "a"]);
    }
}
