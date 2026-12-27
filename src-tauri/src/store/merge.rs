use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::encrypted::{raw_key, with_suffix};
use super::settings::UNFINISHED_RESTORES;
use super::{Citation, Store, StoreError};
use crate::vault::key::DatabaseKey;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnfinishedRestore {
    pub folder: String,
    pub meeting_offset: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Merged {
    pub meetings: usize,
    pub restore: UnfinishedRestore,
    pub carried: Vec<UnfinishedRestore>,
}

struct Offsets {
    meeting: i64,
    segment: i64,
}

impl Store {
    pub fn merge(&self, old: &Path, key: &DatabaseKey, folder: &str) -> Result<Merged, StoreError> {
        let copy = WorkingCopy::of(old)?;
        let old_store = Store::open(&copy.0, key)?;
        old_store.close_interrupted_recordings()?;
        drop(old_store);

        let mut conn = self.conn();
        conn.execute(
            "ATTACH DATABASE ?1 AS old KEY ?2",
            params![copy.0.to_string_lossy(), raw_key(key)],
        )
        .map_err(|_| StoreError::KeyDoesNotOpen)?;
        let merged = copy_meetings(&mut conn, folder);
        conn.execute_batch("DETACH DATABASE old")?;
        merged
    }

    pub fn write_to_disk(&self) -> Result<(), StoreError> {
        let conn = self.conn();
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        if let Some(path) = conn.path().filter(|path| !path.is_empty()) {
            File::open(path)
                .and_then(|database| database.sync_all())
                .map_err(StoreError::NotOnDisk)?;
        }
        Ok(())
    }

    pub fn unfinished_restores(&self) -> Result<Vec<UnfinishedRestore>, StoreError> {
        unfinished_restores(&self.conn(), Schema::Current)
    }

    pub fn finish_restore(&self, restore: &UnfinishedRestore) -> Result<(), StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut restores = unfinished_restores(&tx, Schema::Current)?;
        restores.retain(|unfinished| unfinished != restore);
        save_unfinished_restores(&tx, &restores)?;
        Ok(tx.commit()?)
    }
}

struct WorkingCopy(PathBuf);

impl WorkingCopy {
    fn of(database: &Path) -> Result<Self, StoreError> {
        let copy = Self(with_suffix(database, ".restoring"));
        copy.remove().map_err(StoreError::WorkingCopy)?;
        for suffix in ["", "-wal"] {
            match std::fs::copy(with_suffix(database, suffix), with_suffix(&copy.0, suffix)) {
                Err(error) if suffix.is_empty() || error.kind() != io::ErrorKind::NotFound => {
                    return Err(StoreError::WorkingCopy(error));
                }
                _ => {}
            }
        }
        Ok(copy)
    }

    fn remove(&self) -> io::Result<()> {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            match std::fs::remove_file(with_suffix(&self.0, suffix)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

impl Drop for WorkingCopy {
    fn drop(&mut self) {
        if let Err(error) = self.remove() {
            log::warn!("couldn't delete the working copy of a restored database: {error}");
        }
    }
}

fn copy_meetings(conn: &mut Connection, folder: &str) -> Result<Merged, StoreError> {
    let tx = conn.transaction()?;
    let offsets = Offsets {
        meeting: tx.query_row("SELECT last_id FROM main.meeting_ids", [], |row| row.get(0))?,
        segment: tx.query_row(
            "SELECT COALESCE(MAX(id), 0) FROM main.transcript_segments",
            [],
            |row| row.get(0),
        )?,
    };
    let last_chat: i64 = tx.query_row(
        "SELECT COALESCE(MAX(id), 0) FROM main.chat_messages",
        [],
        |row| row.get(0),
    )?;
    let meetings = copy_table(&tx, "meetings", &offsets)?;
    for table in [
        "notes",
        "transcript_segments",
        "summaries",
        "chat_messages",
        "marks",
    ] {
        copy_table(&tx, table, &offsets)?;
    }
    move_citations(&tx, last_chat, offsets.segment)?;
    tx.execute(
        "UPDATE main.meeting_ids SET last_id = last_id + (SELECT last_id FROM old.meeting_ids)",
        [],
    )?;
    let restore = UnfinishedRestore {
        folder: folder.to_owned(),
        meeting_offset: offsets.meeting,
    };
    let carried = carried_restores(&tx, &restore)?;
    let mut restores = unfinished_restores(&tx, Schema::Current)?;
    restores.push(restore.clone());
    restores.extend_from_slice(&carried);
    save_unfinished_restores(&tx, &restores)?;
    tx.commit()?;
    Ok(Merged {
        meetings,
        restore,
        carried,
    })
}

fn copy_table(tx: &Transaction, table: &str, offsets: &Offsets) -> rusqlite::Result<usize> {
    let columns: Vec<String> = tx
        .prepare("SELECT name FROM pragma_table_info(?1, 'main')")?
        .query_map([table], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let (names, values): (Vec<String>, Vec<String>) = columns
        .into_iter()
        .filter_map(|column| copied_value(table, &column, offsets).map(|value| (column, value)))
        .unzip();
    tx.execute(
        &format!(
            "INSERT INTO main.{table} ({}) SELECT {} FROM old.{table} ORDER BY rowid",
            names.join(", "),
            values.join(", ")
        ),
        [],
    )
}

fn copied_value(table: &str, column: &str, offsets: &Offsets) -> Option<String> {
    match (table, column) {
        ("meetings", "id") | (_, "meeting_id") => Some(format!("{column} + {}", offsets.meeting)),
        ("transcript_segments", "id") => Some(format!("id + {}", offsets.segment)),
        ("transcript_segments", "heard_text") => {
            Some("CASE WHEN edited = 1 THEN heard_text END".to_owned())
        }
        (_, "id") => None,
        _ => Some(column.to_owned()),
    }
}

fn move_citations(tx: &Transaction, last_chat: i64, offset: i64) -> Result<(), StoreError> {
    let answers: Vec<(i64, String)> = tx
        .prepare("SELECT id, sources_json FROM main.chat_messages WHERE id > ?1")?
        .query_map([last_chat], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, sources) in answers {
        let mut sources: Vec<Citation> =
            serde_json::from_str(&sources).map_err(|_| StoreError::UnreadableCitations)?;
        for source in &mut sources {
            if let Citation::Transcript { segment_id, .. } = source {
                *segment_id += offset;
            }
        }
        let sources =
            serde_json::to_string(&sources).map_err(|_| StoreError::UnreadableCitations)?;
        tx.execute(
            "UPDATE main.chat_messages SET sources_json = ?1 WHERE id = ?2",
            params![sources, id],
        )?;
    }
    Ok(())
}

fn carried_restores(
    tx: &Transaction,
    restore: &UnfinishedRestore,
) -> Result<Vec<UnfinishedRestore>, StoreError> {
    Ok(unfinished_restores(tx, Schema::Old)?
        .into_iter()
        .filter(|carried| carried.folder != restore.folder)
        .map(|carried| UnfinishedRestore {
            meeting_offset: carried.meeting_offset + restore.meeting_offset,
            folder: carried.folder,
        })
        .collect())
}

#[derive(Clone, Copy)]
enum Schema {
    Current,
    Old,
}

fn unfinished_restores(
    conn: &Connection,
    schema: Schema,
) -> Result<Vec<UnfinishedRestore>, StoreError> {
    let query = match schema {
        Schema::Current => "SELECT value FROM main.settings WHERE key = ?1",
        Schema::Old => "SELECT value FROM old.settings WHERE key = ?1",
    };
    let saved: Option<String> = conn
        .query_row(query, [UNFINISHED_RESTORES], |row| row.get(0))
        .optional()?;
    saved.map_or(Ok(Vec::new()), |saved| {
        serde_json::from_str(&saved).map_err(|error| StoreError::UnreadableSetting {
            key: UNFINISHED_RESTORES,
            reason: error.to_string(),
        })
    })
}

fn save_unfinished_restores(
    tx: &Transaction,
    restores: &[UnfinishedRestore],
) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM main.settings WHERE key = ?1",
        [UNFINISHED_RESTORES],
    )?;
    if restores.is_empty() {
        return Ok(());
    }
    let restores =
        serde_json::to_string(restores).map_err(|error| StoreError::UnreadableSetting {
            key: UNFINISHED_RESTORES,
            reason: error.to_string(),
        })?;
    tx.execute(
        "INSERT INTO main.settings (key, value) VALUES (?1, ?2)",
        params![UNFINISHED_RESTORES, restores],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
