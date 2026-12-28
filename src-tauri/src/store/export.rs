use std::collections::HashMap;

use rusqlite::{Connection, Row};

use super::chat::{CHAT_COLUMNS, chat_from_row};
use super::marks::mark_from_row;
use super::meetings::{MEETING_COLUMNS, meeting_from_row};
use super::summaries::{IS_NEWEST_SUMMARY, SUMMARY_COLUMNS, summary_from_row};
use super::transcript::{SEGMENT_COLUMNS, segment_from_row};
use super::{ChatMessage, Meeting, Store, StoreError, Summary, TranscriptSegment};
use crate::marks::Mark;

#[derive(Debug, Clone, PartialEq)]
pub struct ExportMeeting {
    pub meeting: Meeting,
    pub notes_markdown: String,
    pub segments: Vec<TranscriptSegment>,
    pub marks: Vec<Mark>,
    pub summary: Option<Summary>,
    pub chat: Vec<ChatMessage>,
}

impl Store {
    pub fn export_meetings(&self, ids: Option<&[i64]>) -> Result<Vec<ExportMeeting>, StoreError> {
        let filter = ids.map(|ids| serde_json::to_string(ids).expect("ids serialize"));
        let filter = filter.as_deref();
        let conn = self.conn();

        let mut meetings = meetings_with_notes(&conn, filter)?;
        let index: HashMap<i64, usize> = meetings
            .iter()
            .enumerate()
            .map(|(i, m)| (m.meeting.id, i))
            .collect();
        for segment in segments(&conn, filter)? {
            if let Some(&i) = index.get(&segment.meeting_id) {
                meetings[i].segments.push(segment);
            }
        }
        for (meeting_id, mark) in marks(&conn, filter)? {
            if let Some(&i) = index.get(&meeting_id) {
                meetings[i].marks.push(mark);
            }
        }
        for summary in newest_summaries(&conn, filter)? {
            if let Some(&i) = index.get(&summary.meeting_id) {
                meetings[i].summary = Some(summary);
            }
        }
        for message in chat_messages(&conn, filter)? {
            if let Some(&i) = index.get(&message.meeting_id) {
                meetings[i].chat.push(message);
            }
        }
        Ok(meetings)
    }
}

fn meetings_with_notes(
    conn: &Connection,
    filter: Option<&str>,
) -> Result<Vec<ExportMeeting>, StoreError> {
    let sql = format!(
        "SELECT {MEETING_COLUMNS}, n.body_markdown
         FROM meetings m JOIN notes n ON n.meeting_id = m.id
         WHERE ?1 IS NULL OR m.id IN (SELECT value FROM json_each(?1))
         ORDER BY m.created_at, m.id"
    );
    read_rows(conn, &sql, filter, |row| {
        Ok(ExportMeeting {
            meeting: meeting_from_row(row)?,
            notes_markdown: row.get(5)?,
            segments: Vec::new(),
            marks: Vec::new(),
            summary: None,
            chat: Vec::new(),
        })
    })
}

fn segments(conn: &Connection, filter: Option<&str>) -> Result<Vec<TranscriptSegment>, StoreError> {
    let sql = format!(
        "SELECT {SEGMENT_COLUMNS}
         FROM transcript_segments
         WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
         ORDER BY meeting_id, start_ms, id"
    );
    read_rows(conn, &sql, filter, segment_from_row)
}

fn marks(conn: &Connection, filter: Option<&str>) -> Result<Vec<(i64, Mark)>, StoreError> {
    let sql = "SELECT id, at_ms, meeting_id FROM marks
         WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
         ORDER BY meeting_id, at_ms, id";
    read_rows(conn, sql, filter, |row| {
        Ok((row.get(2)?, mark_from_row(row)?))
    })
}

fn newest_summaries(conn: &Connection, filter: Option<&str>) -> Result<Vec<Summary>, StoreError> {
    let sql = format!(
        "SELECT {SUMMARY_COLUMNS} FROM summaries s
         WHERE (?1 IS NULL OR s.meeting_id IN (SELECT value FROM json_each(?1)))
           AND {IS_NEWEST_SUMMARY}"
    );
    read_rows(conn, &sql, filter, summary_from_row)
}

fn chat_messages(conn: &Connection, filter: Option<&str>) -> Result<Vec<ChatMessage>, StoreError> {
    let sql = format!(
        "SELECT {CHAT_COLUMNS} FROM chat_messages
         WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
         ORDER BY meeting_id, id"
    );
    read_rows(conn, &sql, filter, chat_from_row)
}

fn read_rows<T>(
    conn: &Connection,
    sql: &str,
    filter: Option<&str>,
    from_row: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>, StoreError> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([filter], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests;
