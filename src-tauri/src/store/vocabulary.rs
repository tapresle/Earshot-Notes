use rusqlite::{Connection, OptionalExtension, params};

use super::settings::VOCABULARY;
use super::{Store, StoreError};
use crate::vocabulary::{Term, Vocabulary};

impl Store {
    pub fn vocabulary(&self) -> Result<Vocabulary, StoreError> {
        vocabulary(&self.conn())
    }

    pub fn set_vocabulary(&self, vocabulary: &Vocabulary) -> Result<usize, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let json = serde_json::to_string(vocabulary.terms()).map_err(|e| {
            StoreError::UnreadableSetting {
                key: VOCABULARY,
                reason: e.to_string(),
            }
        })?;
        tx.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![VOCABULARY, json],
        )?;
        let changed = reapply(&tx, vocabulary)?;
        tx.commit()?;
        Ok(changed)
    }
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

fn reapply(conn: &Connection, vocabulary: &Vocabulary) -> Result<usize, StoreError> {
    let mut text_changes = Vec::new();
    let mut heard_changes = Vec::new();
    {
        let mut stmt =
            conn.prepare("SELECT id, text, heard_text FROM transcript_segments WHERE edited = 0")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            let text: String = row.get(1)?;
            let heard: Option<String> = row.get(2)?;
            let original = heard.as_deref().unwrap_or(&text);
            let corrected = vocabulary.apply(original);
            let new_heard = (corrected != original).then(|| original.to_owned());
            if corrected != text {
                text_changes.push((id, corrected.into_owned(), new_heard));
            } else if new_heard != heard {
                heard_changes.push((id, new_heard));
            }
        }
    }
    let mut set_text =
        conn.prepare("UPDATE transcript_segments SET text = ?2, heard_text = ?3 WHERE id = ?1")?;
    for (id, text, heard) in &text_changes {
        set_text.execute(params![id, text, heard])?;
    }
    let mut set_heard =
        conn.prepare("UPDATE transcript_segments SET heard_text = ?2 WHERE id = ?1")?;
    for (id, heard) in &heard_changes {
        set_heard.execute(params![id, heard])?;
    }
    Ok(text_changes.len())
}

#[cfg(test)]
mod tests;
