use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use crate::models::download::{DownloadError, Phase};
use crate::models::manager::{DownloadEvent, Downloads, EventSink, StartError};
use crate::models::{KNOWN_MODELS, KnownModel, VOICE_CAMPPLUS, WHISPER_TURBO};
use crate::models::{file_place, sha256_file};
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
            check(model, &store, &models_dir)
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

fn check(
    model: &KnownModel,
    store: &Store,
    models_dir: &Path,
) -> Result<Option<ModelRecord>, DownloadError> {
    let path = models_dir.join(model.file_name);
    if !has_the_contents_of(model, &path) {
        return Ok(None);
    }
    let _saving = file_place::save_alone();
    if !needs_check(model, store, models_dir)? {
        return Ok(None);
    }
    Ok(Some(
        store.save_model_keeping_selection(&model.record(&path))?,
    ))
}

fn has_the_contents_of(model: &KnownModel, path: &Path) -> bool {
    match sha256_file(path) {
        Ok(sha256) if sha256 == model.sha256 => true,
        Ok(_) => {
            log::warn!("a file has the name of {} but other contents", model.id);
            false
        }
        Err(error) => {
            log::warn!("couldn't read the file of {}: {error}", model.id);
            false
        }
    }
}

fn needs_check(model: &KnownModel, store: &Store, models_dir: &Path) -> Result<bool, StoreError> {
    let path = models_dir.join(model.file_name);
    if !is_downloaded(model, &path) {
        return Ok(false);
    }
    Ok(!store.list_models()?.iter().any(|installed| {
        installed.id == model.id
            || installed.sha256 == model.sha256
            || file_place::same_file_name(Path::new(&installed.file_path), &path)
    }))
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
        let unfinished = own.join(format!("{}.copying", model.file_name));
        std::fs::copy(&from, &unfinished)?;
        std::fs::rename(&unfinished, &to)?;
    }
    Ok(())
}

fn is_downloaded(model: &KnownModel, path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() == model.size_bytes)
}

#[cfg(test)]
mod tests;
