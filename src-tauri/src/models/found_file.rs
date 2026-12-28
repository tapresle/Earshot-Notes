use std::io;
use std::path::Path;

use super::{KnownModel, file_place, sha256_file};
use crate::store::{ModelRecord, Store, StoreError};

pub fn check(
    model: &KnownModel,
    store: &Store,
    models_dir: &Path,
) -> Result<Option<ModelRecord>, StoreError> {
    let path = models_dir.join(model.file_name);
    if !has_the_contents_of(model, sha256_file(&path)) {
        return Ok(None);
    }
    list(model, store, models_dir)
}

pub fn list(
    model: &KnownModel,
    store: &Store,
    models_dir: &Path,
) -> Result<Option<ModelRecord>, StoreError> {
    let _saving = file_place::save_alone();
    if !needs_check(model, store, models_dir)? {
        return Ok(None);
    }
    Ok(Some(store.save_model_keeping_selection(
        &model.record(&models_dir.join(model.file_name)),
    )?))
}

pub fn has_the_contents_of(model: &KnownModel, sha256: io::Result<String>) -> bool {
    match sha256 {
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

pub fn needs_check(
    model: &KnownModel,
    store: &Store,
    models_dir: &Path,
) -> Result<bool, StoreError> {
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

pub fn is_downloaded(model: &KnownModel, path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() == model.size_bytes)
}

#[cfg(test)]
mod tests;
