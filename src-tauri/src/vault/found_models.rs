use std::io;
use std::path::{Path, PathBuf};

use crate::models::{KNOWN_MODELS, KnownModel, VOICE_CAMPPLUS, WHISPER_TURBO};
use crate::store::{Store, StoreError};

pub fn register(store: &Store, models_dir: &Path) -> Result<(), StoreError> {
    for model in KNOWN_MODELS {
        let path = models_dir.join(model.file_name);
        if is_downloaded(model, &path) && store.model_by_sha256(model.sha256)?.is_none() {
            store.save_model_keeping_selection(&model.record(&path))?;
        }
    }
    Ok(())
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
