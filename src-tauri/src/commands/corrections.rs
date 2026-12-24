use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::corrections::{self, CorrectionError};
use crate::store::{Store, TranscriptSegment};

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

#[tauri::command]
pub async fn edit_transcript_line(
    store: State<'_, Arc<Store>>,
    segment_id: i64,
    text: String,
) -> CommandResult<TranscriptSegment> {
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
