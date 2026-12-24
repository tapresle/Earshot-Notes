use rusqlite::{Connection, OptionalExtension, params};

use super::transcript::{SEGMENT_COLUMNS, TranscriptSegment, segment_from_row};
use super::{Store, StoreError};

impl Store {
    pub fn edit_segment(&self, id: i64, text: &str) -> Result<TranscriptSegment, StoreError> {
        let conn = self.conn();
        conn.execute(
            "UPDATE transcript_segments
             SET text = ?2, heard_text = COALESCE(heard_text, text), edited = 1
             WHERE id = ?1 AND text <> ?2",
            params![id, text],
        )?;
        segment(&conn, id)
    }
}

fn segment(conn: &Connection, id: i64) -> Result<TranscriptSegment, StoreError> {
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
