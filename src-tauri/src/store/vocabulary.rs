use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use super::settings::VOCABULARY;
use super::{Store, StoreError};
use crate::vocabulary::{Term, Vocabulary, VocabularyError};

#[derive(Debug, Default, PartialEq)]
pub struct VocabularyEffect {
    pub lines: usize,
    pub meetings: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum TeachError {
    #[error(transparent)]
    Vocabulary(#[from] VocabularyError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Store {
    pub fn vocabulary(&self) -> Result<Vocabulary, StoreError> {
        vocabulary(&self.conn())
    }

    pub fn vocabulary_effect(
        &self,
        vocabulary: &Vocabulary,
    ) -> Result<VocabularyEffect, StoreError> {
        let changes = changes(&self.conn(), vocabulary)?.text;
        let meetings: HashSet<i64> = changes.iter().map(|change| change.meeting_id).collect();
        Ok(VocabularyEffect {
            lines: changes.len(),
            meetings: meetings.len(),
        })
    }

    pub fn set_vocabulary(&self, vocabulary: &Vocabulary) -> Result<usize, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let changed = save(&tx, vocabulary)?;
        tx.commit()?;
        Ok(changed)
    }

    pub fn add_mishearing(&self, term: &str, heard_as: &str) -> Result<usize, TeachError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(StoreError::from)?;
        let taught = vocabulary(&tx)?.with_mishearing(term, heard_as)?;
        let changed = save(&tx, &taught)?;
        tx.commit().map_err(StoreError::from)?;
        Ok(changed)
    }
}

fn save(conn: &Connection, vocabulary: &Vocabulary) -> Result<usize, StoreError> {
    let json =
        serde_json::to_string(vocabulary.terms()).map_err(|e| StoreError::UnreadableSetting {
            key: VOCABULARY,
            reason: e.to_string(),
        })?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![VOCABULARY, json],
    )?;
    reapply(conn, vocabulary)
}

pub(super) fn vocabulary(conn: &Connection) -> Result<Vocabulary, StoreError> {
    let saved: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [VOCABULARY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(json) = saved else {
        return Ok(Vocabulary::default());
    };
    let unreadable = |reason: String| StoreError::UnreadableSetting {
        key: VOCABULARY,
        reason,
    };
    let terms: Vec<Term> = serde_json::from_str(&json).map_err(|e| unreadable(e.to_string()))?;
    Vocabulary::new(terms).map_err(|e| unreadable(e.to_string()))
}

struct TextChange {
    id: i64,
    meeting_id: i64,
    text: String,
    heard: Option<String>,
}

struct HeardChange {
    id: i64,
    heard: Option<String>,
}

#[derive(Default)]
struct Changes {
    text: Vec<TextChange>,
    heard: Vec<HeardChange>,
}

fn changes(conn: &Connection, vocabulary: &Vocabulary) -> Result<Changes, StoreError> {
    let mut changes = Changes::default();
    let mut stmt = conn.prepare(
        "SELECT id, meeting_id, text, heard_text FROM transcript_segments WHERE edited = 0",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let text: String = row.get(2)?;
        let heard: Option<String> = row.get(3)?;
        let original = heard.as_deref().unwrap_or(&text);
        let corrected = vocabulary.apply(original);
        let new_heard = (corrected != original).then(|| original.to_owned());
        if corrected != text {
            changes.text.push(TextChange {
                id,
                meeting_id: row.get(1)?,
                text: corrected.into_owned(),
                heard: new_heard,
            });
        } else if new_heard != heard {
            changes.heard.push(HeardChange {
                id,
                heard: new_heard,
            });
        }
    }
    Ok(changes)
}

fn reapply(conn: &Connection, vocabulary: &Vocabulary) -> Result<usize, StoreError> {
    let changes = changes(conn, vocabulary)?;
    let mut set_text =
        conn.prepare("UPDATE transcript_segments SET text = ?2, heard_text = ?3 WHERE id = ?1")?;
    for change in &changes.text {
        set_text.execute(params![change.id, change.text, change.heard])?;
    }
    let mut set_heard =
        conn.prepare("UPDATE transcript_segments SET heard_text = ?2 WHERE id = ?1")?;
    for change in &changes.heard {
        set_heard.execute(params![change.id, change.heard])?;
    }
    Ok(changes.text.len())
}

#[cfg(test)]
mod tests;
