use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension};

use super::{Store, StoreError, migrations};
use crate::vault::key::DatabaseKey;

impl Store {
    pub fn open(path: &Path, key: &DatabaseKey) -> Result<Self, StoreError> {
        let conn = connect(path, key)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    pub fn open_read_only(path: &Path, key: &DatabaseKey) -> Result<Self, StoreError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = use_key(Connection::open_with_flags(path, flags)?, key)?;
        migrations::require_current(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

pub(crate) fn connect(path: &Path, key: &DatabaseKey) -> Result<Connection, StoreError> {
    use_key(Connection::open(path)?, key)
}

pub(crate) fn connect_existing(path: &Path, key: &DatabaseKey) -> Result<Connection, StoreError> {
    let flags = OpenFlags::default() - OpenFlags::SQLITE_OPEN_CREATE;
    use_key(Connection::open_with_flags(path, flags)?, key)
}

fn use_key(conn: Connection, key: &DatabaseKey) -> Result<Connection, StoreError> {
    require_encryption(&conn)?;
    conn.pragma_update(None, "key", raw_key(key))
        .map_err(|_| StoreError::KeyDoesNotOpen)?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(not_a_database_means_wrong_key)?;
    Ok(conn)
}

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

pub(crate) fn raw_key(key: &DatabaseKey) -> String {
    let hex: String = key
        .bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("x'{hex}'")
}

fn require_encryption(conn: &Connection) -> Result<(), StoreError> {
    let version: Option<String> = conn
        .pragma_query_value(None, "cipher_version", |row| row.get(0))
        .optional()?;
    version.map(|_| ()).ok_or(StoreError::NoEncryption)
}

fn not_a_database_means_wrong_key(error: rusqlite::Error) -> StoreError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase) => StoreError::KeyDoesNotOpen,
        _ => error.into(),
    }
}

#[cfg(test)]
mod tests;
