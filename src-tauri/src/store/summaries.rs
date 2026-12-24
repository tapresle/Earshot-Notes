use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use super::{Store, StoreError, now_ms};

#[derive(Debug, Clone, PartialEq)]
pub struct NewSummary {
    pub meeting_id: i64,
    pub upto_ms: i64,
    pub is_final: bool,
    pub body_markdown: String,
    pub model_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: i64,
    pub meeting_id: i64,
    pub upto_ms: i64,
    pub is_final: bool,
    pub body_markdown: String,
    pub model_id: String,
    pub created_at: i64,
    pub edited: bool,
    pub can_restore: bool,
}

pub(super) const SUMMARY_COLUMNS: &str = "
    s.id, s.meeting_id, s.upto_ms,
    s.is_final AND NOT EXISTS (
        SELECT 1 FROM transcript_segments line
        WHERE line.meeting_id = s.meeting_id AND line.end_ms > s.upto_ms
    ),
    s.body_markdown, s.model_id, s.created_at, s.edited,
    COALESCE((
        SELECT s.edited OR previous.edited FROM summaries previous
        WHERE previous.meeting_id = s.meeting_id
          AND (previous.created_at, previous.id) < (s.created_at, s.id)
        ORDER BY previous.created_at DESC, previous.id DESC LIMIT 1
    ), 0)";

pub(super) const IS_NEWEST_SUMMARY: &str = "s.id = (
    SELECT id FROM summaries WHERE meeting_id = s.meeting_id
    ORDER BY created_at DESC, id DESC LIMIT 1
)";

pub(super) fn summary_from_row(row: &Row) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: row.get(0)?,
        meeting_id: row.get(1)?,
        upto_ms: row.get(2)?,
        is_final: row.get(3)?,
        body_markdown: row.get(4)?,
        model_id: row.get(5)?,
        created_at: row.get(6)?,
        edited: row.get(7)?,
        can_restore: row.get(8)?,
    })
}

impl Store {
    pub fn insert_summary(&self, summary: NewSummary) -> Result<Summary, StoreError> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO summaries (meeting_id, upto_ms, is_final, body_markdown, model_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                summary.meeting_id,
                summary.upto_ms,
                summary.is_final,
                summary.body_markdown,
                summary.model_id,
                newest_time(&conn, summary.meeting_id)?
            ],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(f, _)
                if f.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                StoreError::MeetingNotFound(summary.meeting_id)
            }
            other => other.into(),
        })?;
        saved_summary(&conn, conn.last_insert_rowid())
    }

    pub fn latest_summary(&self, meeting_id: i64) -> Result<Option<Summary>, StoreError> {
        newest_summary(&self.conn(), meeting_id)
    }

    pub fn edit_summary(
        &self,
        meeting_id: i64,
        summary_id: i64,
        text: &str,
    ) -> Result<Summary, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let current = current_summary(&tx, meeting_id, summary_id)?;
        if current.body_markdown == text {
            return Ok(current);
        }
        let id = copy_as_newest(&tx, current.id, meeting_id)?;
        tx.execute(
            "UPDATE summaries SET body_markdown = ?2, edited = 1 WHERE id = ?1",
            params![id, text],
        )?;
        let edited = saved_summary(&tx, id)?;
        tx.commit()?;
        Ok(edited)
    }

    pub fn restore_previous_summary(
        &self,
        meeting_id: i64,
        summary_id: i64,
    ) -> Result<Summary, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let current = current_summary(&tx, meeting_id, summary_id)?;
        if !current.can_restore {
            return Err(StoreError::NothingToRestore);
        }
        let previous_id = tx.query_row(
            "SELECT id FROM summaries WHERE meeting_id = ?1 AND id <> ?2
             ORDER BY created_at DESC, id DESC LIMIT 1",
            params![current.meeting_id, current.id],
            |row| row.get(0),
        )?;
        let id = copy_as_newest(&tx, previous_id, meeting_id)?;
        let restored = saved_summary(&tx, id)?;
        tx.commit()?;
        Ok(restored)
    }
}

fn current_summary(
    conn: &Connection,
    meeting_id: i64,
    summary_id: i64,
) -> Result<Summary, StoreError> {
    newest_summary(conn, meeting_id)?
        .filter(|summary| summary.id == summary_id)
        .ok_or(StoreError::SummaryReplaced)
}

fn newest_time(conn: &Connection, meeting_id: i64) -> Result<i64, StoreError> {
    let newest: Option<i64> = conn.query_row(
        "SELECT MAX(created_at) FROM summaries WHERE meeting_id = ?1",
        [meeting_id],
        |row| row.get(0),
    )?;
    Ok(newest.unwrap_or(0).max(now_ms()))
}

fn copy_as_newest(conn: &Connection, source_id: i64, meeting_id: i64) -> Result<i64, StoreError> {
    conn.execute(
        "INSERT INTO summaries
             (meeting_id, upto_ms, is_final, body_markdown, model_id, created_at, edited)
         SELECT meeting_id, upto_ms, is_final, body_markdown, model_id, ?2, edited
         FROM summaries WHERE id = ?1",
        params![source_id, newest_time(conn, meeting_id)?],
    )?;
    Ok(conn.last_insert_rowid())
}

fn newest_summary(conn: &Connection, meeting_id: i64) -> Result<Option<Summary>, StoreError> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {SUMMARY_COLUMNS} FROM summaries s
                 WHERE s.meeting_id = ?1 AND {IS_NEWEST_SUMMARY}"
            ),
            [meeting_id],
            summary_from_row,
        )
        .optional()?)
}

fn saved_summary(conn: &Connection, id: i64) -> Result<Summary, StoreError> {
    Ok(conn.query_row(
        &format!("SELECT {SUMMARY_COLUMNS} FROM summaries s WHERE s.id = ?1"),
        [id],
        summary_from_row,
    )?)
}

#[cfg(test)]
mod tests;
