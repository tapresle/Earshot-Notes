use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::{Deserialize, Serialize};

use super::search::{MeetingMatches, meeting_contains};
use super::{Store, StoreError, now_ms};

pub const DEFAULT_TITLE: &str = "Untitled meeting";
const MAX_TITLE_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: i64,
    pub title: String,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDetail {
    #[serde(flatten)]
    pub meeting: Meeting,
    pub notes_markdown: String,
    pub notes_updated_at: i64,
    pub voice_groups_error: Option<String>,
}

pub const MAX_PAGE_SIZE: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingCursor {
    #[serde(rename = "createdAt")]
    pub sorted_by: i64,
    pub id: i64,
}

impl MeetingCursor {
    const START: Self = Self {
        sorted_by: i64::MAX,
        id: i64::MAX,
    };
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HeldBetween {
    pub from_ms: Option<i64>,
    pub before_ms: Option<i64>,
}

#[derive(Default, Clone, Copy)]
pub(super) enum NewestBy {
    #[default]
    Created,
    Held,
}

impl NewestBy {
    fn column(self) -> &'static str {
        match self {
            Self::Created => "m.created_at",
            Self::Held => HELD_AT,
        }
    }

    fn time_of(self, meeting: &Meeting) -> i64 {
        match self {
            Self::Created => meeting.created_at,
            Self::Held => meeting.started_at.unwrap_or(meeting.created_at),
        }
    }
}

#[derive(Default)]
pub(super) struct MeetingFilter {
    pub(super) newest_by: NewestBy,
    pub(super) every_term: Vec<String>,
    pub(super) held: HeldBetween,
}

#[derive(Default)]
struct Parameters(Vec<Value>);

impl Parameters {
    fn bind(&mut self, value: Value) -> String {
        self.0.push(value);
        format!("?{}", self.0.len())
    }
}

fn page_query(filter: &MeetingFilter, after: MeetingCursor, fetch: i64) -> (String, Vec<Value>) {
    let mut params = Parameters::default();
    let sorted_by = params.bind(Value::Integer(after.sorted_by));
    let id = params.bind(Value::Integer(after.id));
    let mut conditions: String = filter
        .every_term
        .iter()
        .map(|term| meeting_contains(&params.bind(Value::Text(term.clone()))))
        .collect();
    if let Some(from) = filter.held.from_ms {
        let from = params.bind(Value::Integer(from));
        conditions.push_str(&format!(" AND {HELD_AT} >= {from}"));
    }
    if let Some(before) = filter.held.before_ms {
        let before = params.bind(Value::Integer(before));
        conditions.push_str(&format!(" AND {HELD_AT} < {before}"));
    }
    let limit = params.bind(Value::Integer(fetch));
    let newest_by = filter.newest_by.column();
    let sql = format!(
        "SELECT {MEETING_COLUMNS} FROM meetings m
         WHERE ({newest_by}, m.id) < ({sorted_by}, {id}) {conditions}
         ORDER BY {newest_by} DESC, m.id DESC LIMIT {limit}"
    );
    (sql, params.0)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingPage {
    pub meetings: Vec<Meeting>,
    pub next: Option<MeetingCursor>,
    pub matches: Vec<MeetingMatches>,
}

impl MeetingPage {
    pub(super) fn from_rows(mut meetings: Vec<Meeting>, newest_by: NewestBy, limit: u32) -> Self {
        let more = meetings.len() > limit as usize;
        meetings.truncate(limit as usize);
        let next = match meetings.last() {
            Some(last) if more => Some(MeetingCursor {
                sorted_by: newest_by.time_of(last),
                id: last.id,
            }),
            _ => None,
        };
        Self {
            meetings,
            next,
            matches: Vec::new(),
        }
    }
}

const HELD_AT: &str = "COALESCE(m.started_at, m.created_at)";

pub(super) const MEETING_COLUMNS: &str = "m.id, m.title, m.created_at, m.started_at, m.ended_at";

pub(super) fn meeting_from_row(row: &Row) -> rusqlite::Result<Meeting> {
    Ok(Meeting {
        id: row.get(0)?,
        title: row.get(1)?,
        created_at: row.get(2)?,
        started_at: row.get(3)?,
        ended_at: row.get(4)?,
    })
}

fn normalize_title(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return DEFAULT_TITLE.to_owned();
    }
    trimmed.chars().take(MAX_TITLE_CHARS).collect()
}

fn next_meeting_id(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "UPDATE meeting_ids SET last_id = last_id + 1 RETURNING last_id",
        [],
        |row| row.get(0),
    )
}

impl Store {
    pub fn create_meeting(&self, title: &str) -> Result<Meeting, StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let now = now_ms();
        let title = normalize_title(title);
        let id = next_meeting_id(&tx)?;
        tx.execute(
            "INSERT INTO meetings (id, title, created_at) VALUES (?1, ?2, ?3)",
            params![id, title, now],
        )?;
        tx.execute(
            "INSERT INTO notes (meeting_id, updated_at) VALUES (?1, ?2)",
            params![id, now],
        )?;
        tx.commit()?;
        Ok(Meeting {
            id,
            title,
            created_at: now,
            started_at: None,
            ended_at: None,
        })
    }

    pub fn list_meetings(
        &self,
        after: Option<MeetingCursor>,
        limit: u32,
    ) -> Result<MeetingPage, StoreError> {
        self.page_of_meetings(&MeetingFilter::default(), after, limit)
    }

    pub(super) fn page_of_meetings(
        &self,
        filter: &MeetingFilter,
        after: Option<MeetingCursor>,
        limit: u32,
    ) -> Result<MeetingPage, StoreError> {
        let limit = limit.clamp(1, MAX_PAGE_SIZE);
        let after = after.unwrap_or(MeetingCursor::START);
        let fetch = i64::from(limit) + 1;
        let (sql, params) = page_query(filter, after, fetch);
        let conn = self.conn();
        let meetings = conn
            .prepare_cached(&sql)?
            .query_map(params_from_iter(params), meeting_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(MeetingPage::from_rows(meetings, filter.newest_by, limit))
    }

    pub fn get_meeting(&self, id: i64) -> Result<MeetingDetail, StoreError> {
        let conn = self.conn();
        conn.query_row(
            &format!(
                "SELECT {MEETING_COLUMNS}, n.body_markdown, n.updated_at, m.voice_groups_error
                 FROM meetings m JOIN notes n ON n.meeting_id = m.id
                 WHERE m.id = ?1"
            ),
            [id],
            |row| {
                Ok(MeetingDetail {
                    meeting: meeting_from_row(row)?,
                    notes_markdown: row.get(5)?,
                    notes_updated_at: row.get(6)?,
                    voice_groups_error: row.get(7)?,
                })
            },
        )
        .optional()?
        .ok_or(StoreError::MeetingNotFound(id))
    }

    pub fn meeting_exists(&self, id: i64) -> Result<bool, StoreError> {
        Ok(self.conn().query_row(
            "SELECT EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
            [id],
            |row| row.get(0),
        )?)
    }

    pub fn rename_meeting(&self, id: i64, title: &str) -> Result<String, StoreError> {
        let title = normalize_title(title);
        let changed = self.conn().execute(
            "UPDATE meetings SET title = ?1 WHERE id = ?2",
            params![title, id],
        )?;
        if changed == 0 {
            return Err(StoreError::MeetingNotFound(id));
        }
        Ok(title)
    }

    pub fn name_untitled_meeting(
        &self,
        id: i64,
        title: &str,
    ) -> Result<Option<String>, StoreError> {
        let title = normalize_title(title);
        if title == DEFAULT_TITLE {
            return Ok(None);
        }
        let changed = self.conn().execute(
            "UPDATE meetings SET title = ?1 WHERE id = ?2 AND title = ?3",
            params![title, id, DEFAULT_TITLE],
        )?;
        Ok((changed > 0).then_some(title))
    }

    pub fn update_notes(&self, id: i64, body_markdown: &str) -> Result<i64, StoreError> {
        let now = now_ms();
        let changed = self.conn().execute(
            "UPDATE notes SET body_markdown = ?1, updated_at = ?2 WHERE meeting_id = ?3",
            params![body_markdown, now, id],
        )?;
        if changed == 0 {
            return Err(StoreError::MeetingNotFound(id));
        }
        Ok(now)
    }

    pub fn delete_meeting(&self, id: i64) -> Result<(), StoreError> {
        let changed = self
            .conn()
            .execute("DELETE FROM meetings WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(StoreError::MeetingNotFound(id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
