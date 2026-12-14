use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, State};

use super::models::{event_sink, models_dir};
use super::{CommandResult, blocking};
use crate::models::VOICE_CAMPPLUS;
use crate::models::download::{HttpFetch, Phase, fetch_verified};
use crate::models::manager::Downloads;
use crate::models::voices::{voice_model_installed, voice_model_partial_bytes};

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
