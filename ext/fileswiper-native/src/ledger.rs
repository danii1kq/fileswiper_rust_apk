use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Keep,
    Skip,
    Mark,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Decision {
    pub verdict: Verdict,
    pub session: u32,
    event: u32,
}

#[derive(Clone, Serialize, Deserialize)]
struct Change {
    key: String,
    position: usize,
    event: u32,
    previous: Option<Decision>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Book {
    pub id: u32,
    pub zone: String,
    pub queue: Vec<String>,
    pub cursor: usize,
    changes: Vec<Change>,
}

impl Book {
    pub fn new(id: u32, zone: String, queue: Vec<String>) -> Self {
        Self {
            id,
            zone,
            queue,
            ..Self::default()
        }
    }

    pub fn current(&self) -> Option<&str> {
        self.queue.get(self.cursor).map(String::as_str)
    }

    // Keep the previous batch available for undo without growing the saved queue.
    pub fn refill(&mut self, next: Vec<String>, history: usize) {
        let drop = self.cursor.saturating_sub(history);
        self.queue.drain(..drop);
        self.cursor -= drop;
        self.changes.retain(|change| change.position >= drop);
        for change in &mut self.changes {
            change.position -= drop;
        }
        self.queue.extend(next);
    }

    pub fn can_undo(&self, decisions: &BTreeMap<String, Decision>) -> bool {
        self.undo_verdict(decisions).is_some()
    }

    pub fn undo_verdict(&self, decisions: &BTreeMap<String, Decision>) -> Option<Verdict> {
        let last = self.changes.last()?;
        let decision = decisions.get(&last.key)?;
        (decision.event == last.event).then_some(decision.verdict)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    pub decisions: BTreeMap<String, Decision>,
    pub books: BTreeMap<String, Book>,
    pub active: String,
    pub(crate) edit: Option<(String, Decision, u32)>,
}

impl Ledger {
    pub fn retain_accessible(&mut self, allowed: &std::collections::BTreeSet<String>) {
        self.decisions.retain(|key, _| allowed.contains(key));
        for book in self.books.values_mut() {
            let mut kept = 0;
            let mut positions = Vec::with_capacity(book.queue.len());
            for key in &book.queue {
                positions.push(kept);
                kept += usize::from(allowed.contains(key));
            }
            book.cursor = positions.get(book.cursor).copied().unwrap_or(kept);
            book.changes.retain(|change| {
                allowed.contains(&change.key)
                    && book.queue.get(change.position) == Some(&change.key)
            });
            for change in &mut book.changes {
                change.position = positions[change.position];
            }
            book.queue.retain(|key| allowed.contains(key));
        }
        self.edit = None;
    }

    pub fn book(&self) -> Option<&Book> {
        self.books.get(&self.active)
    }

    pub fn decide(&mut self, key: &str, verdict: Verdict, event: u32) -> Result<(), String> {
        let book = self.books.get_mut(&self.active).ok_or("session")?;
        if book.current() != Some(key) {
            return Err("stale".into());
        }
        let previous = self.decisions.insert(
            key.into(),
            Decision {
                verdict,
                session: book.id,
                event,
            },
        );
        book.changes.push(Change {
            key: key.into(),
            position: book.cursor,
            event,
            previous,
        });
        book.cursor += 1;
        self.edit = None;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), String> {
        let book = self.books.get_mut(&self.active).ok_or("session")?;
        if !book.can_undo(&self.decisions) {
            return Err("conflict".into());
        }
        let change = book.changes.pop().ok_or("empty")?;
        book.cursor = change.position;
        if let Some(previous) = change.previous {
            self.decisions.insert(change.key, previous);
        } else {
            self.decisions.remove(&change.key);
        }
        self.edit = None;
        Ok(())
    }

    pub fn edit_mark(&mut self, key: &str, keep: bool, event: u32) -> Result<(), String> {
        let prior = self
            .decisions
            .get(key)
            .filter(|d| d.verdict == Verdict::Mark)
            .ok_or("mark")?
            .clone();
        if keep {
            self.decisions.insert(
                key.into(),
                Decision {
                    verdict: Verdict::Keep,
                    session: prior.session,
                    event,
                },
            );
        } else {
            self.decisions.remove(key);
        }
        self.edit = Some((key.into(), prior, event));
        Ok(())
    }

    pub fn can_restore(&self) -> bool {
        self.edit.is_some()
    }

    pub fn restore_mark(&mut self) -> Result<(), String> {
        let (key, prior, event) = self.edit.take().ok_or("empty")?;
        if self.decisions.get(&key).is_some_and(|d| d.event != event) {
            return Err("conflict".into());
        }
        self.decisions.insert(key, prior);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_preserves_order_and_reversible_decisions() {
        let mut log = Ledger::default();
        log.books.insert(
            String::new(),
            Book::new(1, "UTC".into(), vec!["a".into(), "b".into(), "c".into()]),
        );
        log.decide("a", Verdict::Mark, 2).unwrap();
        assert!(log.decide("a", Verdict::Keep, 2).is_err());
        log.decide("b", Verdict::Keep, 3).unwrap();
        let mut log: Ledger = serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
        assert_eq!(log.book().unwrap().current(), Some("c"));
        log.decide("c", Verdict::Skip, 4).unwrap();
        log.edit_mark("a", true, 5).unwrap();
        log.restore_mark().unwrap();
        for key in ["c", "b", "a"] {
            log.undo().unwrap();
            assert_eq!(log.book().unwrap().current(), Some(key));
        }
        assert!(log.decisions.is_empty());
    }
}
