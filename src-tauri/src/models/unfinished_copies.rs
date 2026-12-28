use std::io;
use std::path::Path;

use super::file_place::same_file_name;
use crate::store::{Store, StoreError};

const EXTENSION: &str = "copying";

pub fn name(file_name: &str) -> String {
    format!("{file_name}.{EXTENSION}")
}

#[derive(Debug, thiserror::Error)]
pub enum CleanupError {
    #[error("couldn't read the models folder: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn delete_all(models_dir: &Path, store: &Store) -> Result<(), CleanupError> {
    let entries = match std::fs::read_dir(models_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let models = store.list_models()?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let is_installed = models
            .iter()
            .any(|model| same_file_name(Path::new(&model.file_path), &path));
        if is_installed || !entry.file_type()?.is_file() || !is_unfinished(&path) {
            continue;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => log::info!("deleted the unfinished copy of a model"),
            Err(error) => log::warn!("couldn't delete the unfinished copy of a model: {error}"),
        }
    }
    Ok(())
}

fn is_unfinished(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == EXTENSION)
}

#[cfg(test)]
mod tests;
