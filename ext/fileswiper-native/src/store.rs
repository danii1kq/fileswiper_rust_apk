use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

/// One snapshot per library. The cursor, history and marks change together.
pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut db = Connection::open(path).map_err(|_| "storage")?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| "busy")?;
        let version: u32 = tx
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|_| "schema")?;
        match version {
            0 => tx
                .execute_batch(
                    "CREATE TABLE library (
                    scope TEXT PRIMARY KEY, revision INTEGER NOT NULL, snapshot TEXT NOT NULL
                );
                PRAGMA user_version = 1;",
                )
                .map_err(|_| "migration")?,
            1 => (),
            _ => return Err("schema".into()),
        }
        tx.commit().map_err(|_| "storage")?;
        Ok(Self(db))
    }

    pub fn read<T: DeserializeOwned + Default>(&self, scope: &str) -> Result<T, String> {
        let row: Option<String> = self
            .0
            .query_row(
                "SELECT snapshot FROM library WHERE scope = ?1",
                [scope],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| "storage")?;
        match row {
            None => Ok(T::default()),
            Some(data) => serde_json::from_str(&data).map_err(|_| "invalid snapshot".into()),
        }
    }

    pub fn forget(&self, scope: &str) -> Result<(), String> {
        self.0
            .execute("DELETE FROM library WHERE scope = ?1", [scope])
            .map(|_| ())
            .map_err(|_| "storage".into())
    }

    pub fn save(&self, scope: &str, revision: u32, value: &impl Serialize) -> Result<(), String> {
        let data = serde_json::to_string(value).map_err(|_| "invalid snapshot")?;
        let changes = self
            .0
            .execute(
                "INSERT INTO library VALUES (?1, ?2 + 1, ?3)
             ON CONFLICT(scope) DO UPDATE SET revision=excluded.revision, snapshot=excluded.snapshot
             WHERE library.revision = ?2",
                (scope, revision, data),
            )
            .map_err(|_| "storage")?;
        if changes == 1 {
            Ok(())
        } else {
            Err("stale".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_after_failure_preserves_both_cursor_and_marks() {
        let path = std::env::temp_dir().join(format!(
            "fileswiper-{}-{}.db",
            std::process::id(),
            rand::random::<u64>()
        ));
        let state = (1u32, vec!["a".to_string()]);
        {
            let db = Store::open(&path).unwrap();
            db.save("sample", 0, &state).unwrap();
            assert!(db.save("sample", 0, &()).is_err());
            db.0.execute_batch("PRAGMA query_only = ON").unwrap();
            assert!(db.save("sample", 1, &()).is_err());
        }
        {
            let db = Store::open(&path).unwrap();
            assert_eq!(db.read::<(u32, Vec<String>)>("sample").unwrap(), state);
            assert_eq!(db.read::<u32>("selected").unwrap(), 0);
            db.0.execute_batch("PRAGMA user_version = 99").unwrap();
        }
        assert!(Store::open(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
