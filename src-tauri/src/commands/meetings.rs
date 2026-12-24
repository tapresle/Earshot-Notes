use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::llm::worker::ModelWorker;
use crate::recording::Recorder;
use crate::recordings::Recordings;
use crate::store::{Match, Meeting, MeetingCursor, MeetingDetail, MeetingPage, Store};

#[tauri::command]
pub async fn create_meeting(store: State<'_, Arc<Store>>, title: String) -> CommandResult<Meeting> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.create_meeting(&title)?)).await
}

#[tauri::command]
pub async fn list_meetings(
    store: State<'_, Arc<Store>>,
    query: Option<String>,
    after: Option<MeetingCursor>,
    limit: u32,
) -> CommandResult<MeetingPage> {
    let store = Arc::clone(&store);
    blocking(move || {
        let query = query.as_deref().unwrap_or_default();
        Ok(store.search_meetings(query, after, limit)?)
    })
    .await
}

#[tauri::command]
pub async fn meeting_matches(
    store: State<'_, Arc<Store>>,
    id: i64,
    query: String,
) -> CommandResult<Vec<Match>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.meeting_matches(id, &query)?)).await
}

#[tauri::command]
pub async fn get_meeting(store: State<'_, Arc<Store>>, id: i64) -> CommandResult<MeetingDetail> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.get_meeting(id)?)).await
}

#[tauri::command]
pub async fn rename_meeting(
    store: State<'_, Arc<Store>>,
    id: i64,
    title: String,
) -> CommandResult<String> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.rename_meeting(id, &title)?)).await
}

#[tauri::command]
pub async fn update_notes(
    store: State<'_, Arc<Store>>,
    id: i64,
    body_markdown: String,
) -> CommandResult<i64> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.update_notes(id, &body_markdown)?)).await
}

fn delete_meeting_in(
    store: &Store,
    recorder: &Recorder,
    recordings: &Recordings,
    cancel_model_job: &dyn Fn(i64),
    id: i64,
) -> CommandResult<()> {
    if recorder.active_meeting() == Some(id) {
        return Err(CommandError {
            kind: ErrorKind::Conflict,
            message: "stop recording before deleting this meeting".into(),
        });
    }
    store.delete_meeting(id)?;
    cancel_model_job(id);
    recordings.delete_meeting(id).map_err(|error| {
        log::error!("deleted meeting {id}, but not its kept recordings: {error}");
        CommandError {
            kind: ErrorKind::Internal,
            message: format!(
                "the meeting was deleted, but its audio recordings couldn't be: {error}"
            ),
        }
    })
}

#[tauri::command]
pub async fn delete_meeting(
    store: State<'_, Arc<Store>>,
    recorder: State<'_, Arc<Recorder>>,
    recordings: State<'_, Arc<Recordings>>,
    worker: State<'_, Arc<ModelWorker>>,
    id: i64,
) -> CommandResult<()> {
    let (store, recorder, recordings, worker) = (
        Arc::clone(&store),
        Arc::clone(&recorder),
        Arc::clone(&recordings),
        Arc::clone(&worker),
    );
    blocking(move || {
        let cancel_model_job = |id| {
            worker.cancel_meeting(id);
        };
        delete_meeting_in(&store, &recorder, &recordings, &cancel_model_job, id)
    })
    .await
}

#[cfg(test)]
mod tests;
