use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking, open_with_system};
use crate::recording::Recorder;
use crate::recordings::Recordings;
use crate::store::Store;
use crate::store::settings::{KEEP_AUDIO, ON};

fn io_error(what: &str, error: std::io::Error) -> CommandError {
    CommandError {
        kind: ErrorKind::Internal,
        message: format!("couldn't {what}: {error}"),
    }
}

#[tauri::command]
pub async fn keep_audio(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.setting(KEEP_AUDIO)?.as_deref() == Some(ON))).await
}

#[tauri::command]
pub async fn set_keep_audio(store: State<'_, Arc<Store>>, enabled: bool) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_setting(KEEP_AUDIO, enabled.then_some(ON))?)).await
}

#[tauri::command]
pub async fn recordings_size(recordings: State<'_, Arc<Recordings>>) -> CommandResult<u64> {
    let recordings = Arc::clone(&recordings);
    blocking(move || {
        recordings
            .total_size()
            .map_err(|e| io_error("measure the recordings", e))
    })
    .await
}

fn delete_all_in(recorder: &Recorder, recordings: &Recordings) -> CommandResult<u64> {
    if recorder.active_meeting().is_some() {
        return Err(CommandError {
            kind: ErrorKind::Conflict,
            message: "stop recording to delete recordings".into(),
        });
    }
    recordings
        .delete_all()
        .map_err(|e| io_error("delete the recordings", e))?;
    log::info!("deleted every kept recording");
    recordings
        .total_size()
        .map_err(|e| io_error("measure the recordings", e))
}

#[tauri::command]
pub async fn delete_all_recordings(
    recorder: State<'_, Arc<Recorder>>,
    recordings: State<'_, Arc<Recordings>>,
) -> CommandResult<u64> {
    let (recorder, recordings) = (Arc::clone(&recorder), Arc::clone(&recordings));
    blocking(move || delete_all_in(&recorder, &recordings)).await
}

#[tauri::command]
pub async fn show_recordings(recordings: State<'_, Arc<Recordings>>) -> CommandResult<()> {
    let recordings = Arc::clone(&recordings);
    blocking(move || {
        let root = recordings.root();
        std::fs::create_dir_all(root).map_err(|e| io_error("create the recordings folder", e))?;
        open_with_system(&root.to_string_lossy(), "the recordings folder")
    })
    .await
}

#[cfg(test)]
mod tests;
