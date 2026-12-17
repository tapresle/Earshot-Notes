use std::collections::HashMap;

use rusqlite::params;

use super::chat::{CHAT_COLUMNS, chat_from_row};
use super::meetings::{MEETING_COLUMNS, meeting_from_row};
use super::{ChatMessage, Meeting, Source, Store, StoreError, Summary, TranscriptSegment};

#[derive(Debug, Clone, PartialEq)]
pub struct ExportMeeting {
    pub meeting: Meeting,
    pub notes_markdown: String,
    pub segments: Vec<TranscriptSegment>,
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

        let mut stmt = conn.prepare(
            "SELECT id, meeting_id, source, start_ms, end_ms, text, language, speaker
             FROM transcript_segments
             WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
             ORDER BY meeting_id, start_ms, id",
        )?;
        let segments = stmt.query_map(params![filter], |row| {
            let source: String = row.get(2)?;
            Ok(TranscriptSegment {
                id: row.get(0)?,
                meeting_id: row.get(1)?,
                source: if source == "them" {
                    Source::Them
                } else {
                    Source::Me
                },
                start_ms: row.get(3)?,
                end_ms: row.get(4)?,
                text: row.get(5)?,
                language: row.get(6)?,
                speaker: row.get(7)?,
            })
        })?;
        for segment in segments {
            let segment = segment?;
            if let Some(&i) = index.get(&segment.meeting_id) {
                meetings[i].segments.push(segment);
            }
        }

        let mut stmt = conn.prepare(
            "SELECT id, meeting_id, upto_ms, is_final, body_markdown, model_id, created_at FROM (
                 SELECT *, ROW_NUMBER() OVER (
                     PARTITION BY meeting_id ORDER BY created_at DESC, id DESC
                 ) AS newest
                 FROM summaries
                 WHERE ?1 IS NULL OR meeting_id IN (SELECT value FROM json_each(?1))
             ) WHERE newest = 1",
        )?;
        let summaries = stmt.query_map(params![filter], |row| {
            Ok(Summary {
                id: row.get(0)?,
                meeting_id: row.get(1)?,
                upto_ms: row.get(2)?,
                is_final: row.get(3)?,
                body_markdown: row.get(4)?,
                model_id: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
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
