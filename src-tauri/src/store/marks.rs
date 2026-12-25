use rusqlite::{Connection, OptionalExtension, Row, params};

use super::corrections::segment;
use super::{Store, StoreError};
use crate::marks::Mark;

impl Store {
    pub fn insert_mark(&self, meeting_id: i64, at_ms: i64) -> Result<(), StoreError> {
        self.conn()
            .execute(
                "INSERT INTO marks (meeting_id, at_ms) VALUES (?1, ?2)",
                params![meeting_id, at_ms],
            )
            .map_err(|error| match error {
                rusqlite::Error::SqliteFailure(failure, _)
                    if failure.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    StoreError::MeetingNotFound(meeting_id)
                }
                other => other.into(),
            })?;
        Ok(())
    }

    pub fn list_marks(&self, meeting_id: i64) -> Result<Vec<Mark>, StoreError> {
        marks(&self.conn(), meeting_id)
    }

    pub fn remove_mark(&self, mark_id: i64) -> Result<Option<i64>, StoreError> {
        let meeting_id = self
            .conn()
            .query_row(
                "DELETE FROM marks WHERE id = ?1 RETURNING meeting_id",
                [mark_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(meeting_id)
    }

    pub fn remove_marks_on(&self, segment_id: i64) -> Result<i64, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let line = segment(&tx, segment_id)?;
        for mark in marks(&tx, line.meeting_id)? {
            if mark.covers(&line) {
                tx.execute("DELETE FROM marks WHERE id = ?1", [mark.id])?;
            }
        }
        tx.commit()?;
        Ok(line.meeting_id)
    }
}

fn marks(conn: &Connection, meeting_id: i64) -> Result<Vec<Mark>, StoreError> {
    let mut stmt = conn
        .prepare_cached("SELECT id, at_ms FROM marks WHERE meeting_id = ?1 ORDER BY at_ms, id")?;
    let marks = stmt
        .query_map([meeting_id], mark_from_row)?
        .collect::<Result<_, _>>()?;
    Ok(marks)
}

pub(super) fn mark_from_row(row: &Row) -> rusqlite::Result<Mark> {
    Ok(Mark::at(row.get(0)?, row.get(1)?))
}

#[cfg(test)]
mod tests;
