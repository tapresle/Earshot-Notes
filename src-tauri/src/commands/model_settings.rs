use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State};

use super::models::{HuggingFaceSource, models_dir};
use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::llm::resident::KeepLoaded;
use crate::llm::worker::ModelWorker;
use crate::models::{self, RemoveError};
use crate::store::settings::KEEP_MODEL_LOADED;
use crate::store::{ModelRecord, Store};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModel {
    #[serde(flatten)]
    model: ModelRecord,
    hugging_face: Option<HuggingFaceSource>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModels {
    models: Vec<InstalledModel>,
    selected_id: Option<String>,
}

#[tauri::command]
pub async fn installed_models(store: State<'_, Arc<Store>>) -> CommandResult<InstalledModels> {
    let store = Arc::clone(&store);
    blocking(move || installed(&store)).await
}

fn installed(store: &Store) -> CommandResult<InstalledModels> {
    let mut models = store.list_models()?;
    models::sort_for_display(&mut models);
    Ok(InstalledModels {
        models: models
            .into_iter()
            .map(|model| InstalledModel {
                hugging_face: models::known_by_id(&model.id).map(Into::into),
                model,
            })
            .collect(),
        selected_id: store.selected_model()?.map(|m| m.id),
    })
}

#[tauri::command]
pub async fn select_model(
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    model_id: String,
) -> CommandResult<()> {
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        store.select_model(&model_id)?;
        worker.unload();
        Ok(())
    })
    .await
}

fn keep_model_loaded_in(store: &Store) -> CommandResult<KeepLoaded> {
    Ok(KeepLoaded::from_setting(
        store.setting(KEEP_MODEL_LOADED)?.as_deref(),
    ))
}

#[tauri::command]
pub async fn keep_model_loaded(store: State<'_, Arc<Store>>) -> CommandResult<KeepLoaded> {
    let store = Arc::clone(&store);
    blocking(move || keep_model_loaded_in(&store)).await
}

#[tauri::command]
pub async fn set_keep_model_loaded(
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    keep: KeepLoaded,
) -> CommandResult<()> {
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        store.set_setting(KEEP_MODEL_LOADED, Some(keep.as_setting()))?;
        worker.keep_loaded(keep);
        Ok(())
    })
    .await
}

impl From<RemoveError> for CommandError {
    fn from(error: RemoveError) -> Self {
        match error {
            RemoveError::Store(store) => store.into(),
            RemoveError::Io(_) => Self {
                kind: ErrorKind::Unavailable,
                message: error.to_string(),
            },
        }
    }
}

#[tauri::command]
pub async fn remove_model(
    app: AppHandle,
    store: State<'_, Arc<Store>>,
    worker: State<'_, Arc<ModelWorker>>,
    model_id: String,
) -> CommandResult<()> {
    let dir = models_dir(&app)?;
    let (store, worker) = (Arc::clone(&store), Arc::clone(&worker));
    blocking(move || {
        worker.when_idle(|| {
            worker.unload();
            models::remove(&model_id, &dir, &store)
        })??;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
