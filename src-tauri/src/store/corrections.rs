use rusqlite::{Connection, OptionalExtension, params};

use super::transcribed::corrected;
use super::transcript::{SEGMENT_COLUMNS, TranscriptSegment, segment_from_row};
use super::vocabulary::vocabulary;
use super::{Store, StoreError};

#[derive(Debug, PartialEq)]
pub struct EditedSegment {
    pub segment: TranscriptSegment,
    pub previous: String,
    pub heard: String,
}

impl Store {
    pub fn edit_segment(&self, id: i64, text: &str) -> Result<EditedSegment, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let (previous, heard) = tx
            .query_row(
                "SELECT text, COALESCE(heard_text, text) FROM transcript_segments WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(StoreError::SegmentNotFound(id))?;
        tx.execute(
            "UPDATE transcript_segments
             SET text = ?2, heard_text = COALESCE(heard_text, text), edited = 1
             WHERE id = ?1 AND text <> ?2",
            params![id, text],
        )?;
        let segment = segment(&tx, id)?;
        tx.commit()?;
        Ok(EditedSegment {
            segment,
            previous,
            heard,
        })
    }

    pub fn restore_segment(&self, id: i64) -> Result<TranscriptSegment, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let heard: Option<String> = tx
            .query_row(
                "SELECT heard_text FROM transcript_segments WHERE id = ?1 AND edited = 1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(heard) = heard {
            let (text, heard) = corrected(&vocabulary(&tx)?, heard);
            tx.execute(
                "UPDATE transcript_segments SET text = ?2, heard_text = ?3, edited = 0
                 WHERE id = ?1",
                params![id, text, heard],
            )?;
        }
        let restored = segment(&tx, id)?;
        tx.commit()?;
        Ok(restored)
    }
}

pub(super) fn segment(conn: &Connection, id: i64) -> Result<TranscriptSegment, StoreError> {
    conn.query_row(
        &format!("SELECT {SEGMENT_COLUMNS} FROM transcript_segments WHERE id = ?1"),
        [id],
        segment_from_row,
    )
    .optional()?
    .ok_or(StoreError::SegmentNotFound(id))
}

#[cfg(test)]
mod tests;
