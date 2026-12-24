use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::llm::worker::ModelWorker;
use crate::recording::Recorder;
use crate::store::{Store, Summary};
use crate::summarize::edit::{self, EditError};

impl From<EditError> for CommandError {
    fn from(error: EditError) -> Self {
        match error {
            EditError::Store(store) => store.into(),
            EditError::Empty => Self {
                kind: ErrorKind::Invalid,
                message: error.to_string(),
            },
        }
    }
}

#[tauri::command]
pub async fn summarize_meeting(
    store: State<'_, Arc<Store>>,
    recorder: State<'_, Arc<Recorder>>,
    worker: State<'_, Arc<ModelWorker>>,
    meeting_id: i64,
) -> CommandResult<()> {
    let is_final = recorder.active_meeting() != Some(meeting_id);
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || Ok(worker.summarize(&store, meeting_id, is_final)?)).await
}

#[tauri::command]
pub fn cancel_summary(worker: State<'_, Arc<ModelWorker>>) -> bool {
    worker.cancel_summary()
}

#[tauri::command]
pub fn active_summary(worker: State<'_, Arc<ModelWorker>>) -> Option<i64> {
    worker.active_summary()
}

#[tauri::command]
pub async fn latest_summary(
    store: State<'_, Arc<Store>>,
    meeting_id: i64,
) -> CommandResult<Option<Summary>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.latest_summary(meeting_id)?)).await
}

#[tauri::command]
pub async fn edit_summary(
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    meeting_id: i64,
    summary_id: i64,
    text: String,
) -> CommandResult<Summary> {
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        Ok(worker.unless_summarizing(meeting_id, || {
            edit::edit_summary(&store, meeting_id, summary_id, &text)
        })??)
    })
    .await
}

#[tauri::command]
pub async fn restore_previous_summary(
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    meeting_id: i64,
    summary_id: i64,
) -> CommandResult<Summary> {
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        Ok(worker.unless_summarizing(meeting_id, || {
            store.restore_previous_summary(meeting_id, summary_id)
        })??)
    })
    .await
}
