pub mod ai_access;
pub mod call_settings;
pub mod chat;
pub mod corrections;
pub mod export;
pub mod marks;
pub mod meetings;
pub mod model_settings;
pub mod models;
pub mod overlay;
pub mod pick;
pub mod recording;
pub mod recordings;
pub mod settings;
pub mod setup;
pub mod speakers;
pub mod summaries;
pub mod summary_settings;
#[cfg(test)]
mod testing;
pub mod transcription;
pub mod updates;
pub mod vault;
pub mod vocabulary;
pub mod voices;

use serde::Serialize;

use crate::llm::worker::WorkerError;
use crate::recording::{NotRecording, RecordingError};
use crate::store::StoreError;

#[derive(Debug, Serialize, PartialEq)]
pub struct CommandError {
    #[serde(flatten)]
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ErrorKind {
    NotFound { missing: Missing },
    Conflict,
    Unavailable,
    Invalid,
    Internal,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Missing {
    Meeting,
    TranscriptLine,
    Model,
}

pub(crate) fn open_with_system(target: &str, what: &str) -> CommandResult<()> {
    let unavailable = |detail: String| CommandError {
        kind: ErrorKind::Unavailable,
        message: format!("couldn't open {what}{detail}"),
    };
    let status = std::process::Command::new("open")
        .arg(target)
        .status()
        .map_err(|e| unavailable(format!(": {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(unavailable(String::new()))
    }
}

impl From<StoreError> for CommandError {
    fn from(error: StoreError) -> Self {
        let kind = match error {
            StoreError::MeetingNotFound(_) => ErrorKind::NotFound {
                missing: Missing::Meeting,
            },
            StoreError::SegmentNotFound(_) => ErrorKind::NotFound {
                missing: Missing::TranscriptLine,
            },
            StoreError::ModelNotFound(_) => ErrorKind::NotFound {
                missing: Missing::Model,
            },
            StoreError::SummaryReplaced | StoreError::NothingToRestore => ErrorKind::Conflict,
            StoreError::SchemaTooNew { .. }
            | StoreError::SchemaTooOld { .. }
            | StoreError::UnreadableSetting { .. }
            | StoreError::KeyDoesNotOpen
            | StoreError::NoEncryption
            | StoreError::WorkingCopy(_)
            | StoreError::NotOnDisk(_)
            | StoreError::UnreadableCitations
            | StoreError::Sqlite(_) => ErrorKind::Internal,
        };
        Self {
            kind,
            message: error.to_string(),
        }
    }
}

impl From<WorkerError> for CommandError {
    fn from(error: WorkerError) -> Self {
        let message = error.to_string();
        let kind = match error {
            WorkerError::Store(store) => return store.into(),
            WorkerError::Busy(_) | WorkerError::NothingToSummarize | WorkerError::NothingToAsk => {
                ErrorKind::Conflict
            }
            WorkerError::EmptyQuestion | WorkerError::QuestionTooLong => ErrorKind::Invalid,
            WorkerError::NoModel | WorkerError::Stopped => ErrorKind::Unavailable,
        };
        Self { kind, message }
    }
}

impl From<NotRecording> for CommandError {
    fn from(error: NotRecording) -> Self {
        Self {
            kind: ErrorKind::Conflict,
            message: error.to_string(),
        }
    }
}

impl From<RecordingError> for CommandError {
    fn from(error: RecordingError) -> Self {
        let message = error.to_string();
        let kind = match error {
            RecordingError::Store(store) => return store.into(),
            RecordingError::AlreadyRecording(_) => ErrorKind::Conflict,
            RecordingError::TranscriptionUnavailable(_) | RecordingError::NoAudio(_) => {
                ErrorKind::Unavailable
            }
            RecordingError::Thread(_) => ErrorKind::Internal,
        };
        Self { kind, message }
    }
}

pub(crate) fn meetings_are_not_open() -> CommandError {
    CommandError {
        kind: ErrorKind::Unavailable,
        message: "your meetings aren't open yet".into(),
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError {
            kind: ErrorKind::Internal,
            message: format!("a background task failed: {error}"),
        })?
}

#[cfg(test)]
mod tests;
