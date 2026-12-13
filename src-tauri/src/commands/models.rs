use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State, Window};

use super::pick::{Dialog, Picker};
use super::{CommandError, CommandResult, ErrorKind, blocking, open_with_system};
use crate::events::DownloadEvents;
use crate::models::download::{HttpFetch, Phase, download, partial_path};
use crate::models::manager::{DownloadEvent, Downloads, EventSink, StartError};
use crate::models::{self, ImportError, KNOWN_MODELS, KnownModel, QWEN_3_5_4B};
use crate::store::{ModelRecord, Store};

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HuggingFaceSource {
    repo: &'static str,
    quantization: &'static str,
    revision: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<&'static str>,
}

impl From<&KnownModel> for HuggingFaceSource {
    fn from(model: &KnownModel) -> Self {
        Self {
            repo: model.repo,
            quantization: model.quantization,
            revision: model.revision,
            variant: None,
        }
    }
}

impl HuggingFaceSource {
    pub(super) fn naming_variant(model: &KnownModel) -> Self {
        let variant = model.file_name.trim_start_matches("ggml-");
        Self {
            variant: Some(variant.rsplit_once('.').map_or(variant, |(name, _)| name)),
            ..model.into()
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableModel {
    id: &'static str,
    display_name: &'static str,
    description: &'static str,
    file_name: &'static str,
    size_bytes: u64,
    hugging_face: HuggingFaceSource,
    recommended: bool,
    installed: bool,
    partial_bytes: u64,
    download: Option<Phase>,
}

impl From<StartError> for CommandError {
    fn from(error: StartError) -> Self {
        let kind = match error {
            StartError::Busy(_) => ErrorKind::Conflict,
            StartError::Thread(_) => ErrorKind::Internal,
        };
        Self {
            kind,
            message: error.to_string(),
        }
    }
}

#[tauri::command]
pub async fn available_models(
    app: AppHandle,
    store: State<'_, Arc<Store>>,
    downloads: State<'_, Downloads>,
) -> CommandResult<Vec<AvailableModel>> {
    let dir = models_dir(&app)?;
    let status = downloads.status();
    let store = Arc::clone(&store);
    blocking(move || {
        KNOWN_MODELS
            .iter()
            .map(|model| {
                Ok(AvailableModel {
                    id: model.id,
                    display_name: model.display_name,
                    description: model.description,
                    file_name: model.file_name,
                    size_bytes: model.size_bytes,
                    hugging_face: model.into(),
                    recommended: model.id == QWEN_3_5_4B.id,
                    installed: store.model_by_sha256(model.sha256)?.is_some(),
                    partial_bytes: std::fs::metadata(partial_path(&dir.join(model.file_name)))
                        .map(|m| m.len())
                        .unwrap_or(0),
                    download: status
                        .as_ref()
                        .filter(|(id, _)| id == model.id)
                        .map(|(_, phase)| *phase),
                })
            })
            .collect()
    })
    .await
}

#[tauri::command]
pub fn open_model_page(model_id: String) -> CommandResult<()> {
    let model = models::known_by_id(&model_id).ok_or_else(|| CommandError {
        kind: ErrorKind::Invalid,
        message: format!("there's no Hugging Face page for {model_id}"),
    })?;
    open_with_system(&model.page_url(), "the model's Hugging Face page")
}

#[tauri::command]
pub fn download_model(
    app: AppHandle,
    store: State<'_, Arc<Store>>,
    downloads: State<'_, Downloads>,
    model_id: String,
) -> CommandResult<()> {
    let model = KNOWN_MODELS
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| CommandError {
            kind: ErrorKind::Invalid,
            message: format!("there's no downloadable model called {model_id}"),
        })?;
    let dir = models_dir(&app)?;
    let store = Arc::clone(&store);
    let fetch = HttpFetch::default();
    downloads.start(
        model,
        Box::new(move |cancel, progress| download(model, &dir, &store, &fetch, cancel, progress)),
        event_sink(
            &app,
            crate::events::MODEL_DOWNLOAD,
            |model| json!({ "model": model }),
        ),
    )?;
    Ok(())
}

pub(super) fn event_sink<T: 'static>(
    app: &AppHandle,
    events: DownloadEvents,
    done: fn(T) -> serde_json::Value,
) -> EventSink<T> {
    let handle = app.clone();
    Arc::new(move |event: DownloadEvent<T>| {
        let (name, payload) = match event {
            DownloadEvent::Progress { model_id, phase } => {
                let mut payload = serde_json::to_value(phase).unwrap_or_default();
                payload["modelId"] = json!(model_id);
                (events.progress, payload)
            }
            DownloadEvent::Done(result) => (events.done, done(result)),
            DownloadEvent::Failed {
                model_id,
                message,
                cancelled,
            } => (
                events.failed,
                json!({ "modelId": model_id, "message": message, "cancelled": cancelled }),
            ),
        };
        if let Err(error) = handle.emit(name, payload) {
            log::warn!("couldn't send {name} to the UI: {error}");
        }
    })
}

#[tauri::command]
pub fn cancel_download(downloads: State<'_, Downloads>) -> bool {
    downloads.cancel()
}

pub fn models_dir(app: &AppHandle) -> Result<PathBuf, CommandError> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("models"))
        .map_err(|e| CommandError {
            kind: ErrorKind::Internal,
            message: e.to_string(),
        })
}

impl From<ImportError> for CommandError {
    fn from(error: ImportError) -> Self {
        let message = error.to_string();
        let kind = match error {
            ImportError::Store(store) => return store.into(),
            ImportError::NotAModel => ErrorKind::Invalid,
            ImportError::Io(_) => ErrorKind::Unavailable,
        };
        Self { kind, message }
    }
}

#[tauri::command]
pub async fn selected_model(store: State<'_, Arc<Store>>) -> CommandResult<Option<ModelRecord>> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.selected_model()?)).await
}

#[tauri::command]
pub async fn import_model(
    app: AppHandle,
    window: Window,
    store: State<'_, Arc<Store>>,
) -> CommandResult<Option<ModelRecord>> {
    let store = Arc::clone(&store);
    let models_dir = models_dir(&app)?;
    blocking(move || import_picked(&Dialog(window), &models_dir, &store)).await
}

fn import_picked(
    picker: &impl Picker,
    models_dir: &Path,
    store: &Store,
) -> CommandResult<Option<ModelRecord>> {
    let Some(source) = picker.model_file()? else {
        return Ok(None);
    };
    Ok(Some(models::import(
        &source,
        models_dir,
        store,
        KNOWN_MODELS,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::pick::fake::FakePicker;
    use crate::models::WHISPER_TURBO;

    #[test]
    fn imports_the_model_file_the_dialog_points_to() {
        let source_dir = tempfile::tempdir().unwrap();
        let models_dir = tempfile::tempdir().unwrap();
        let source = source_dir.path().join("tiny.gguf");
        std::fs::write(&source, b"GGUFtiny model").unwrap();
        let store = Store::open_in_memory().unwrap();
        let picker = FakePicker::choosing(&source);

        let model = import_picked(&picker, models_dir.path(), &store)
            .unwrap()
            .unwrap();

        assert_eq!(store.selected_model().unwrap(), Some(model.clone()));
        assert!(std::path::Path::new(&model.file_path).starts_with(models_dir.path()));
        assert_eq!(*picker.asked.borrow(), ["model file"]);
    }

    #[test]
    fn imports_nothing_when_the_file_dialog_is_cancelled() {
        let models_dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();

        let model = import_picked(&FakePicker::cancelling(), models_dir.path(), &store).unwrap();

        assert_eq!(model, None);
        assert_eq!(store.selected_model().unwrap(), None);
    }

    #[test]
    fn refuses_a_chosen_file_that_is_not_a_model() {
        let source_dir = tempfile::tempdir().unwrap();
        let models_dir = tempfile::tempdir().unwrap();
        let source = source_dir.path().join("notes.gguf");
        std::fs::write(&source, b"plain text").unwrap();
        let store = Store::open_in_memory().unwrap();

        let error =
            import_picked(&FakePicker::choosing(&source), models_dir.path(), &store).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Invalid);
    }

    #[test]
    fn names_the_variant_in_a_repository_of_several_models() {
        let source =
            serde_json::to_value(HuggingFaceSource::naming_variant(&WHISPER_TURBO)).unwrap();

        assert_eq!(
            source,
            json!({
                "repo": "ggerganov/whisper.cpp",
                "quantization": "Q5_0",
                "revision": "98aa99a0a9db05ae2342309f5096248665f7cba3",
                "variant": "large-v3-turbo-q5_0",
            })
        );
    }
}
