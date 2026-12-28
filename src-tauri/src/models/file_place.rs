use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};

use super::{KnownModel, is_inside};
use crate::store::{Store, StoreError};

static IMPORTING: Mutex<()> = Mutex::new(());

static SAVING: Mutex<()> = Mutex::new(());

pub fn try_import_alone() -> Option<MutexGuard<'static, ()>> {
    match IMPORTING.try_lock() {
        Ok(turn) => Some(turn),
        Err(TryLockError::Poisoned(turn)) => Some(turn.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

pub fn save_alone() -> MutexGuard<'static, ()> {
    SAVING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn for_import(
    id: &str,
    file_name: &str,
    models_dir: &Path,
    store: &Store,
) -> Result<PathBuf, StoreError> {
    if let Some(path) = installed_file(id, models_dir, store)? {
        return Ok(path);
    }
    Ok(first_free_name(&models_dir.join(file_name), |path| {
        !path.exists()
    }))
}

pub fn for_download(
    model: &KnownModel,
    models_dir: &Path,
    store: &Store,
) -> Result<PathBuf, StoreError> {
    if let Some(path) = installed_file(model.id, models_dir, store)? {
        return Ok(path);
    }
    let others: Vec<PathBuf> = store
        .list_models()?
        .into_iter()
        .filter(|other| other.id != model.id)
        .map(|other| PathBuf::from(other.file_path))
        .collect();
    Ok(first_free_name(&models_dir.join(model.file_name), |path| {
        !others.iter().any(|other| same_file_name(other, path))
    }))
}

fn installed_file(
    id: &str,
    models_dir: &Path,
    store: &Store,
) -> Result<Option<PathBuf>, StoreError> {
    Ok(store
        .model_by_id(id)?
        .map(|model| PathBuf::from(model.file_path))
        .filter(|path| is_inside(path, models_dir)))
}

pub fn same_file_name(a: &Path, b: &Path) -> bool {
    let lowercase = |path: &Path| path.file_name().map(|n| n.to_string_lossy().to_lowercase());
    lowercase(a) == lowercase(b)
}

fn first_free_name(path: &Path, is_free: impl Fn(&Path) -> bool) -> PathBuf {
    if is_free(path) {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| path.with_file_name(format!("{stem}-{n}{ext}")))
        .find(|p| is_free(p))
        .expect("an unused name exists")
}
