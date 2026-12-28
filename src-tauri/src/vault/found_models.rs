use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use crate::models::download::Phase;
use crate::models::found_file::{check, is_downloaded, needs_check};
use crate::models::manager::{DownloadEvent, Downloads, EventSink, StartError};
use crate::models::{KNOWN_MODELS, KnownModel, VOICE_CAMPPLUS, WHISPER_TURBO, unfinished_copies};
use crate::store::{ModelRecord, Store, StoreError};

pub fn list_found(
    known: &'static [KnownModel],
    store: &Arc<Store>,
    models_dir: &Path,
    downloads: &Downloads,
    on_event: EventSink<ModelRecord>,
) -> Result<(), StoreError> {
    for model in known {
        if !needs_check(model, store, models_dir)? {
            continue;
        }
        if let Err(error) = check_as_download(model, store, models_dir, downloads, &on_event) {
            log::info!("the check of the found model files stopped: {error}");
            return Ok(());
        }
    }
    Ok(())
}

fn check_as_download(
    model: &'static KnownModel,
    store: &Arc<Store>,
    models_dir: &Path,
    downloads: &Downloads,
    on_event: &EventSink<ModelRecord>,
) -> Result<(), StartError> {
    let (finish, finished) = mpsc::channel::<()>();
    let (store, models_dir) = (Arc::clone(store), models_dir.to_path_buf());
    let on_event = Arc::clone(on_event);
    downloads.start(
        model,
        Box::new(move |_, on_progress| {
            on_progress(Phase::Verifying);
            Ok(check(model, &store, &models_dir)?)
        }),
        Arc::new(move |event| {
            let ended = !matches!(event, DownloadEvent::Progress { .. });
            on_event(as_download_event(model, event));
            if ended {
                let _ = finish.send(());
            }
        }),
    )?;
    let _ = finished.recv();
    Ok(())
}

fn as_download_event(
    model: &KnownModel,
    event: DownloadEvent<Option<ModelRecord>>,
) -> DownloadEvent<ModelRecord> {
    match event {
        DownloadEvent::Progress { model_id, phase } => DownloadEvent::Progress { model_id, phase },
        DownloadEvent::Done(Some(record)) => DownloadEvent::Done(record),
        DownloadEvent::Done(None) => DownloadEvent::Failed {
            model_id: model.id.to_owned(),
            message: "the file isn't this model".to_owned(),
            cancelled: true,
        },
        DownloadEvent::Failed {
            model_id,
            message,
            cancelled,
        } => DownloadEvent::Failed {
            model_id,
            message,
            cancelled,
        },
    }
}

pub fn find_moved(store: &Store, models_dir: &Path) -> Result<(), StoreError> {
    for model in store.list_models()? {
        let saved = PathBuf::from(&model.file_path);
        let Some(here) = saved.file_name().map(|name| models_dir.join(name)) else {
            continue;
        };
        if !saved.exists() && here.exists() {
            store.set_model_path(&model.id, &here)?;
        }
    }
    Ok(())
}

pub fn copy_downloads(installed: &Path, own: &Path) -> io::Result<()> {
    for model in KNOWN_MODELS.iter().chain([&WHISPER_TURBO, &VOICE_CAMPPLUS]) {
        let (from, to) = (installed.join(model.file_name), own.join(model.file_name));
        if !is_downloaded(model, &from) || to.exists() {
            continue;
        }
        std::fs::create_dir_all(own)?;
        let unfinished = own.join(unfinished_copies::name(model.file_name));
        std::fs::copy(&from, &unfinished)?;
        std::fs::rename(&unfinished, &to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
