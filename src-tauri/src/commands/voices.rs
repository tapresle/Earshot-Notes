use serde::Serialize;
use serde_json::json;
use std::sync::Arc;

use tauri::{AppHandle, State};

use super::models::{event_sink, models_dir};
use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::models::VOICE_CAMPPLUS;
use crate::models::download::{HttpFetch, Phase, fetch_verified};
use crate::models::manager::Downloads;
use crate::models::voices::{voice_model_installed, voice_model_partial_bytes};
use crate::store::{Store, TranscriptSegment};
use crate::voices::job::{self, GroupError, GroupingSetting};
use crate::voices::rename::{self, RenameError};

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModelStatus {
    size_bytes: u64,
    installed: bool,
    partial_bytes: u64,
    download: Option<Phase>,
}

#[tauri::command]
pub async fn voice_model_status(
    app: AppHandle,
    downloads: State<'_, Downloads>,
) -> CommandResult<VoiceModelStatus> {
    let dir = models_dir(&app)?;
    let download = downloads
        .status()
        .filter(|(id, _)| id == VOICE_CAMPPLUS.id)
        .map(|(_, phase)| phase);
    blocking(move || {
        Ok(VoiceModelStatus {
            size_bytes: VOICE_CAMPPLUS.size_bytes,
            installed: voice_model_installed(&dir),
            partial_bytes: voice_model_partial_bytes(&dir),
            download,
        })
    })
    .await
}

#[tauri::command]
pub fn download_voice_model(app: AppHandle, downloads: State<'_, Downloads>) -> CommandResult<()> {
    let dir = models_dir(&app)?;
    let fetch = HttpFetch::default();
    downloads.start(
        &VOICE_CAMPPLUS,
        Box::new(move |cancel, progress| {
            fetch_verified(&VOICE_CAMPPLUS, &dir, &fetch, cancel, progress)
        }),
        event_sink(
            &app,
            crate::events::VOICE_DOWNLOAD,
            |_| json!({ "modelId": VOICE_CAMPPLUS.id }),
        ),
    )?;
    Ok(())
}

impl From<GroupError> for CommandError {
    fn from(error: GroupError) -> Self {
        match error {
            GroupError::Store(store) => store.into(),
            GroupError::NeedsNames => Self {
                kind: ErrorKind::Invalid,
                message: error.to_string(),
            },
            GroupError::NoModel => Self {
                kind: ErrorKind::Unavailable,
                message: error.to_string(),
            },
        }
    }
}

impl From<RenameError> for CommandError {
    fn from(error: RenameError) -> Self {
        match error {
            RenameError::Store(store) => store.into(),
            RenameError::Empty | RenameError::TooLong => Self {
                kind: ErrorKind::Invalid,
                message: error.to_string(),
            },
        }
    }
}

#[tauri::command]
pub async fn rename_speaker(
    store: State<'_, Arc<Store>>,
    meeting_id: i64,
    from: String,
    to: String,
) -> CommandResult<Vec<TranscriptSegment>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(rename::rename_speaker(&store, meeting_id, &from, &to)?)).await
}

#[tauri::command]
pub async fn group_speakers(store: State<'_, Arc<Store>>) -> CommandResult<GroupingSetting> {
    let store = Arc::clone(&store);
    blocking(move || Ok(job::grouping(&store)?)).await
}

#[tauri::command]
pub async fn set_group_speakers(
    store: State<'_, Arc<Store>>,
    enabled: bool,
) -> CommandResult<GroupingSetting> {
    let store = Arc::clone(&store);
    blocking(move || Ok(job::set_grouping(&store, enabled)?)).await
}
