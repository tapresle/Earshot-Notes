use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, params};

use super::compare::{CompareError, require_same};
use super::key::DatabaseKey;
use crate::store::{StoreError, encrypted};

const LOCK_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("there isn't enough free disk space to encrypt your meetings")]
    DiskFull,
    #[error("another program is using the meeting database")]
    InUse,
    #[error(transparent)]
    Compare(#[from] CompareError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the encrypted copy couldn't be saved: {0}")]
    Io(io::Error),
    #[error("the encrypted copy couldn't be made: {0}")]
    Export(String),
}

struct CheckedCopy {
    path: PathBuf,
    locked_original: Connection,
}

pub fn convert(path: &Path, key: &DatabaseKey) -> Result<(), ConvertError> {
    let copy = make_checked_copy(path, key).inspect_err(|_| {
        if let Err(error) = remove_unfinished_copy(path) {
            log::warn!("couldn't delete an unfinished encrypted copy: {error}");
        }
    })?;
    std::fs::rename(&copy.path, path).map_err(from_io)?;
    drop(copy.locked_original);
    if let Some(folder) = path.parent() {
        File::open(folder)
            .and_then(|folder| folder.sync_all())
            .map_err(from_io)?;
    }
    Ok(())
}

fn make_checked_copy(path: &Path, key: &DatabaseKey) -> Result<CheckedCopy, ConvertError> {
    remove_unfinished_copy(path).map_err(from_io)?;
    let locked_original = lock_original(path)?;
    let copy_path = unfinished_copy(path);
    export(&locked_original, &copy_path, key).map_err(from_export)?;
    let copy = encrypted::connect(&copy_path, key)?;
    require_same(&locked_original, &copy)?;
    drop(copy);
    File::open(&copy_path)
        .and_then(|copy| copy.sync_all())
        .map_err(from_io)?;
    Ok(CheckedCopy {
        path: copy_path,
        locked_original,
    })
}

fn lock_original(path: &Path) -> Result<Connection, ConvertError> {
    let conn = Connection::open(path).map_err(from_export)?;
    conn.busy_timeout(LOCK_TIMEOUT).map_err(from_export)?;
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .map_err(from_export)?;
    conn.query_row("PRAGMA main.locking_mode = EXCLUSIVE", [], |_| Ok(()))
        .map_err(from_export)?;
    let mode: String = conn
        .query_row("PRAGMA main.journal_mode = DELETE", [], |row| row.get(0))
        .map_err(from_export)?;
    if mode != "delete" {
        return Err(ConvertError::InUse);
    }
    conn.execute_batch("BEGIN EXCLUSIVE; COMMIT")
        .map_err(from_export)?;
    Ok(conn)
}

fn export(original: &Connection, copy: &Path, key: &DatabaseKey) -> rusqlite::Result<()> {
    let version: i64 = original.pragma_query_value(None, "user_version", |row| row.get(0))?;
    original.execute(
        "ATTACH DATABASE ?1 AS encrypted KEY ?2",
        params![copy.to_string_lossy(), encrypted::raw_key(key)],
    )?;
    original.query_row("SELECT sqlcipher_export('encrypted')", [], |_| Ok(()))?;
    original.pragma_update(Some("encrypted"), "user_version", version)?;
    original.execute_batch("DETACH DATABASE encrypted")
}

fn unfinished_copy(path: &Path) -> PathBuf {
    with_suffix(path, ".encrypting")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn remove_unfinished_copy(path: &Path) -> io::Result<()> {
    let copy = unfinished_copy(path);
    for suffix in ["", "-journal", "-wal", "-shm"] {
        match std::fs::remove_file(with_suffix(&copy, suffix)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn from_io(error: io::Error) -> ConvertError {
    if error.kind() == io::ErrorKind::StorageFull {
        ConvertError::DiskFull
    } else {
        ConvertError::Io(error)
    }
}

fn from_export(error: rusqlite::Error) -> ConvertError {
    match error.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => ConvertError::DiskFull,
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => ConvertError::InUse,
        Some(code) => ConvertError::Export(format!("{code:?}")),
        None => ConvertError::Export("unexpected answer from the database".into()),
    }
}

#[cfg(test)]
mod tests;
