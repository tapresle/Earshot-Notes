use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::corrections::{self, CorrectionError, EditedLine};
use crate::store::{Store, TeachError, TranscriptSegment};

impl From<CorrectionError> for CommandError {
    fn from(error: CorrectionError) -> Self {
        match error {
            CorrectionError::Store(store) => store.into(),
            CorrectionError::Empty | CorrectionError::TooLong => Self {
                kind: ErrorKind::Invalid,
                message: error.to_string(),
            },
        }
    }
}

impl From<TeachError> for CommandError {
    fn from(error: TeachError) -> Self {
        match error {
            TeachError::Store(store) => store.into(),
            TeachError::Vocabulary(vocabulary) => vocabulary.into(),
        }
    }
}

#[tauri::command]
pub async fn edit_transcript_line(
    store: State<'_, Arc<Store>>,
    segment_id: i64,
    text: String,
) -> CommandResult<EditedLine> {
    let store = Arc::clone(&store);
    blocking(move || Ok(corrections::edit_line(&store, segment_id, &text)?)).await
}

#[tauri::command]
pub async fn restore_transcript_line(
    store: State<'_, Arc<Store>>,
    segment_id: i64,
) -> CommandResult<TranscriptSegment> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.restore_segment(segment_id)?)).await
}

#[tauri::command]
pub async fn add_mishearing(
    store: State<'_, Arc<Store>>,
    term: String,
    heard_as: String,
) -> CommandResult<usize> {
    let store = Arc::clone(&store);
    blocking(move || {
        let updated = store.add_mishearing(&term, &heard_as)?;
        log::info!("added a mishearing; corrected {updated} transcript segments");
        Ok(updated)
    })
    .await
}
