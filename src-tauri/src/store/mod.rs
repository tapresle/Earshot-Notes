mod chat;
mod corrections;
pub(crate) mod encrypted;
mod export;
mod marks;
mod meetings;
pub(crate) mod merge;
pub(crate) mod migrations;
mod models;
mod search;
pub mod settings;
mod summaries;
mod transcribed;
mod transcript;
mod vocabulary;
mod voices;

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

pub use chat::{ChatMessage, ChatRole, Citation, NewExchange};
pub use corrections::EditedSegment;
pub use export::ExportMeeting;
pub use meetings::{
    DEFAULT_TITLE, HeldBetween, MAX_PAGE_SIZE, Meeting, MeetingCursor, MeetingDetail, MeetingPage,
};
pub use models::{ModelRecord, ModelSource};
pub use search::{ExcerptPiece, MAX_SEARCH_WORDS, Match, MeetingMatches, Place, search_words};
pub use summaries::{NewSummary, Summary};
pub use transcribed::Saved;
pub use transcript::{
    NewSegment, Source, SpokenBetween, TranscriptCursor, TranscriptPage, TranscriptSegment,
};
pub use vocabulary::{TeachError, VocabularyEffect};
pub use voices::{VoiceLabel, VoiceLine};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("meeting {0} doesn't exist")]
    MeetingNotFound(i64),
    #[error("transcript line {0} doesn't exist")]
    SegmentNotFound(i64),
    #[error("a newer summary replaced this one, so nothing was saved")]
    SummaryReplaced,
    #[error("there's no edited version to restore")]
    NothingToRestore,
    #[error("model {0} doesn't exist")]
    ModelNotFound(String),
    #[error(
        "the database was created by a newer version of the app (schema {found}, this build supports {supported})"
    )]
    SchemaTooNew { found: i64, supported: usize },
    #[error(
        "the database was last opened by an older version of the app (schema {found}, this build needs {needed})"
    )]
    SchemaTooOld { found: i64, needed: usize },
    #[error("the key doesn't open the database")]
    KeyDoesNotOpen,
    #[error("the old meetings couldn't be copied: {0}")]
    WorkingCopy(std::io::Error),
    #[error("the restored meetings couldn't be written to the disk: {0}")]
    NotOnDisk(std::io::Error),
    #[error("the sources of an old chat answer can't be read")]
    UnreadableCitations,
    #[error("this build can't encrypt the database")]
    NoEncryption,
    #[error("the saved {key} setting can't be read: {reason}")]
    UnreadableSetting { key: &'static str, reason: String },
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self, StoreError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        migrations::apply(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
