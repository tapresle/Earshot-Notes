use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

use super::{Store, StoreError, now_ms};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChatRole {
    User,
    Assistant,
}

impl ChatRole {
    fn as_str(self) -> &'static str {
        match self {
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Citation {
    #[serde(rename_all = "camelCase")]
    Transcript {
        label: String,
        segment_id: i64,
        start_ms: i64,
    },
    Notes {
        label: String,
        text: String,
    },
}

impl Citation {
    pub fn label(&self) -> &str {
        match self {
            Citation::Transcript { label, .. } | Citation::Notes { label, .. } => label,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i64,
    pub meeting_id: i64,
    pub role: ChatRole,
    pub body_markdown: String,
    pub sources: Vec<Citation>,
    pub model_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewExchange {
    pub meeting_id: i64,
    pub question: String,
    pub answer_markdown: String,
    pub sources: Vec<Citation>,
    pub model_id: String,
}

pub(super) const CHAT_COLUMNS: &str =
    "id, meeting_id, role, body_markdown, sources_json, model_id, created_at";

pub(super) fn chat_from_row(row: &Row) -> rusqlite::Result<ChatMessage> {
    let role: String = row.get(2)?;
    let sources: String = row.get(4)?;
    Ok(ChatMessage {
        id: row.get(0)?,
        meeting_id: row.get(1)?,
        role: if role == "assistant" {
            ChatRole::Assistant
        } else {
            ChatRole::User
        },
        body_markdown: row.get(3)?,
        sources: serde_json::from_str(&sources).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
        })?,
        model_id: row.get(5)?,
        created_at: row.get(6)?,
    })
}

impl Store {
    pub fn chat_messages(&self, meeting_id: i64) -> Result<Vec<ChatMessage>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {CHAT_COLUMNS} FROM chat_messages WHERE meeting_id = ?1 ORDER BY id"
        ))?;
        let messages = stmt
            .query_map([meeting_id], chat_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(messages)
    }

    pub fn insert_chat_exchange(
        &self,
        exchange: NewExchange,
    ) -> Result<(ChatMessage, ChatMessage), StoreError> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let created_at = now_ms();
        let sources = serde_json::to_string(&exchange.sources).expect("citations serialize");
        let question = insert(
            &tx,
            exchange.meeting_id,
            ChatRole::User,
            &exchange.question,
            "[]",
            None,
            created_at,
        )?;
        let answer = insert(
            &tx,
            exchange.meeting_id,
            ChatRole::Assistant,
            &exchange.answer_markdown,
            &sources,
            Some(&exchange.model_id),
            created_at,
        )?;
        tx.commit()?;
        Ok((
            ChatMessage {
                id: question,
                meeting_id: exchange.meeting_id,
                role: ChatRole::User,
                body_markdown: exchange.question,
                sources: Vec::new(),
                model_id: None,
                created_at,
            },
            ChatMessage {
                id: answer,
                meeting_id: exchange.meeting_id,
                role: ChatRole::Assistant,
                body_markdown: exchange.answer_markdown,
                sources: exchange.sources,
                model_id: Some(exchange.model_id),
                created_at,
            },
        ))
    }
}

fn insert(
    conn: &Connection,
    meeting_id: i64,
    role: ChatRole,
    body: &str,
    sources_json: &str,
    model_id: Option<&str>,
    created_at: i64,
) -> Result<i64, StoreError> {
    conn.execute(
        "INSERT INTO chat_messages (meeting_id, role, body_markdown, sources_json, model_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![meeting_id, role.as_str(), body, sources_json, model_id, created_at],
    )
    .map_err(|e| match e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            StoreError::MeetingNotFound(meeting_id)
        }
        other => other.into(),
    })?;
    Ok(conn.last_insert_rowid())
}

#[cfg(test)]
mod tests;
