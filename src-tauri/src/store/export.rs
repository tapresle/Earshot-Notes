use std::collections::HashMap;

use rusqlite::params;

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
        let conn = self.conn();

        let mut stmt = conn.prepare(&format!(
            "SELECT {MEETING_COLUMNS}, n.body_markdown
             FROM meetings m JOIN notes n ON n.meeting_id = m.id
             WHERE ?1 IS NULL OR m.id IN (SELECT value FROM json_each(?1))
             ORDER BY m.created_at, m.id"
        ))?;
        let mut meetings: Vec<ExportMeeting> = stmt
            .query_map(params![filter], |row| {
                Ok(ExportMeeting {
                    meeting: meeting_from_row(row)?,
                    notes_markdown: row.get(5)?,
                    segments: Vec::new(),
                    marks: Vec::new(),
                    summary: None,
                    chat: Vec::new(),
                })
            })?
            .collect::<Result<_, _>>()?;
        let index: HashMap<i64, usize> = meetings
            .iter()
            .enumerate()
            .map(|(i, m)| (m.meeting.id, i))
            .collect();

        let mut stmt = conn.prepare(&format!(
            "SELECT {SEGMENT_COLUMNS}
             FROM transcript_segments
             WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
             ORDER BY meeting_id, start_ms, id"
        ))?;
        let segments = stmt.query_map(params![filter], segment_from_row)?;
        for segment in segments {
            let segment = segment?;
            if let Some(&i) = index.get(&segment.meeting_id) {
                meetings[i].segments.push(segment);
            }
        }

        let mut stmt = conn.prepare(
            "SELECT id, at_ms, meeting_id FROM marks
             WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
             ORDER BY meeting_id, at_ms, id",
        )?;
        let marks = stmt.query_map(params![filter], |row| {
            Ok((row.get::<_, i64>(2)?, mark_from_row(row)?))
        })?;
        for mark in marks {
            let (meeting_id, mark) = mark?;
            if let Some(&i) = index.get(&meeting_id) {
                meetings[i].marks.push(mark);
            }
        }

        let mut stmt = conn.prepare(&format!(
            "SELECT {SUMMARY_COLUMNS} FROM summaries s
             WHERE (?1 IS NULL OR s.meeting_id IN (SELECT value FROM json_each(?1)))
               AND {IS_NEWEST_SUMMARY}"
        ))?;
        let summaries = stmt.query_map(params![filter], summary_from_row)?;
        for summary in summaries {
            let summary = summary?;
            if let Some(&i) = index.get(&summary.meeting_id) {
                meetings[i].summary = Some(summary);
            }
        }

        let mut stmt = conn.prepare(&format!(
            "SELECT {CHAT_COLUMNS} FROM chat_messages
             WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
             ORDER BY meeting_id, id"
        ))?;
        for message in stmt.query_map(params![filter], chat_from_row)? {
            let message = message?;
            if let Some(&i) = index.get(&message.meeting_id) {
                meetings[i].chat.push(message);
            }
        }
        Ok(meetings)
    }
}

#[cfg(test)]
mod tests;
