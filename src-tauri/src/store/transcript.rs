use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::{Store, StoreError, now_ms};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Me,
    Them,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Me => "Me",
            Source::Them => "Meeting Participants",
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Source::Me => "me",
            Source::Them => "them",
        }
    }

    fn parse(value: &str) -> rusqlite::Result<Self> {
        match value {
            "me" => Ok(Source::Me),
            "them" => Ok(Source::Them),
            other => Err(rusqlite::Error::InvalidColumnType(
                0,
                format!("source {other}"),
                rusqlite::types::Type::Text,
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewSegment {
    pub meeting_id: i64,
    pub source: Source,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub language: Option<String>,
    pub speaker: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegment {
    pub id: i64,
    pub meeting_id: i64,
    pub source: Source,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub language: Option<String>,
    pub speaker: Option<String>,
    pub edited: bool,
}

impl TranscriptSegment {
    pub fn speaker_label(&self) -> &str {
        match (self.source, self.speaker.as_deref()) {
            (Source::Them, Some(name)) if !name.trim().is_empty() => name,
            (source, _) => source.label(),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SpokenBetween {
    pub from_ms: Option<i64>,
    pub before_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranscriptCursor {
    pub start_ms: i64,
    pub id: i64,
}

impl TranscriptCursor {
    const START: Self = Self {
        start_ms: i64::MIN,
        id: i64::MIN,
    };
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptPage {
    pub segments: Vec<TranscriptSegment>,
    pub next: Option<TranscriptCursor>,
}

impl TranscriptPage {
    fn from_rows(mut segments: Vec<TranscriptSegment>, limit: usize) -> Self {
        let more = segments.len() > limit;
        segments.truncate(limit);
        let next = segments
            .last()
            .filter(|_| more)
            .map(|last| TranscriptCursor {
                start_ms: last.start_ms,
                id: last.id,
            });
        Self { segments, next }
    }
}

impl Store {
    pub fn recording_offset(&self, meeting_id: i64) -> Result<i64, StoreError> {
        let started_at: Option<i64> = self
            .conn()
            .query_row(
                "SELECT started_at FROM meetings WHERE id = ?1",
                [meeting_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::MeetingNotFound(meeting_id))?;
        Ok(started_at.map_or(0, |started_at| now_ms() - started_at))
    }

    pub fn begin_recording(&self, meeting_id: i64) -> Result<(), StoreError> {
        let changed = self.conn().execute(
            "UPDATE meetings SET started_at = COALESCE(started_at, ?1), ended_at = NULL WHERE id = ?2",
            params![now_ms(), meeting_id],
        )?;
        if changed == 0 {
            return Err(StoreError::MeetingNotFound(meeting_id));
        }
        Ok(())
    }

    pub fn end_recording(&self, meeting_id: i64) -> Result<(), StoreError> {
        let changed = self.conn().execute(
            "UPDATE meetings SET ended_at = ?1 WHERE id = ?2",
            params![now_ms(), meeting_id],
        )?;
        if changed == 0 {
            return Err(StoreError::MeetingNotFound(meeting_id));
        }
        Ok(())
    }

    pub fn close_interrupted_recordings(&self) -> Result<usize, StoreError> {
        Ok(self.conn().execute(
            "UPDATE meetings SET ended_at = started_at + MAX(
                 COALESCE((SELECT MAX(end_ms) FROM transcript_segments WHERE meeting_id = meetings.id), 0),
                 COALESCE((SELECT MAX(at_ms) FROM marks WHERE meeting_id = meetings.id), 0)
             )
             WHERE started_at IS NOT NULL AND ended_at IS NULL",
            [],
        )?)
    }

    pub fn insert_segment(&self, segment: NewSegment) -> Result<TranscriptSegment, StoreError> {
        insert_segment(&self.conn(), segment, None)
    }

    pub fn list_segments(&self, meeting_id: i64) -> Result<Vec<TranscriptSegment>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {SEGMENT_COLUMNS}
             FROM transcript_segments WHERE meeting_id = ?1 ORDER BY start_ms, id"
        ))?;
        let segments = stmt
            .query_map([meeting_id], segment_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(segments)
    }

    pub fn transcript_page(
        &self,
        meeting_id: i64,
        spoken: SpokenBetween,
        after: Option<TranscriptCursor>,
        limit: usize,
    ) -> Result<TranscriptPage, StoreError> {
        let after = after.unwrap_or(TranscriptCursor::START);
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {SEGMENT_COLUMNS} FROM transcript_segments
             WHERE meeting_id = ?1 AND (start_ms, id) > (?2, ?3)
               AND end_ms >= ?4 AND start_ms < ?5
             ORDER BY start_ms, id LIMIT ?6"
        ))?;
        let segments = stmt
            .query_map(
                params![
                    meeting_id,
                    after.start_ms,
                    after.id,
                    spoken.from_ms.unwrap_or(i64::MIN),
                    spoken.before_ms.unwrap_or(i64::MAX),
                    limit as i64 + 1,
                ],
                segment_from_row,
            )?
            .collect::<Result<_, _>>()?;
        Ok(TranscriptPage::from_rows(segments, limit))
    }
}

pub(super) const SEGMENT_COLUMNS: &str =
    "id, meeting_id, source, start_ms, end_ms, text, language, speaker, edited";

pub(super) fn segment_from_row(row: &Row) -> rusqlite::Result<TranscriptSegment> {
    Ok(TranscriptSegment {
        id: row.get(0)?,
        meeting_id: row.get(1)?,
        source: Source::parse(&row.get::<_, String>(2)?)?,
        start_ms: row.get(3)?,
        end_ms: row.get(4)?,
        text: row.get(5)?,
        language: row.get(6)?,
        speaker: row.get(7)?,
        edited: row.get(8)?,
    })
}

pub(super) fn insert_segment(
    conn: &Connection,
    segment: NewSegment,
    heard_text: Option<&str>,
) -> Result<TranscriptSegment, StoreError> {
    conn.execute(
        "INSERT INTO transcript_segments (meeting_id, source, start_ms, end_ms, text, language, heard_text, speaker)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            segment.meeting_id,
            segment.source.as_str(),
            segment.start_ms,
            segment.end_ms,
            segment.text,
            segment.language,
            heard_text,
            segment.speaker,
        ],
    )
    .map_err(|e| match e {
        rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => {
            StoreError::MeetingNotFound(segment.meeting_id)
        }
        other => other.into(),
    })?;
    Ok(TranscriptSegment {
        id: conn.last_insert_rowid(),
        meeting_id: segment.meeting_id,
        source: segment.source,
        start_ms: segment.start_ms,
        end_ms: segment.end_ms,
        text: segment.text,
        language: segment.language,
        speaker: segment.speaker,
        edited: false,
    })
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
