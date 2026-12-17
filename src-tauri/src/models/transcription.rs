use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::WHISPER_TURBO;
use super::download::partial_path;
use crate::store::settings::TRANSCRIPTION_MODEL;
use crate::store::{Store, StoreError};
use crate::transcribe::worker::Engine;

pub const WHISTLE_ID: &str = "whistle";

#[derive(Debug, thiserror::Error)]
pub enum SelectError {
    #[error("there's no transcription model called {0}")]
    Unknown(String),
    #[error("download {0} before choosing it")]
    NotInstalled(&'static str),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    #[error("couldn't delete the model file: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn whisper_path(models_dir: &Path) -> PathBuf {
    models_dir.join(WHISPER_TURBO.file_name)
}

pub fn whisper_installed(models_dir: &Path) -> bool {
    whisper_path(models_dir).is_file()
}

pub fn whisper_partial_bytes(models_dir: &Path) -> u64 {
    std::fs::metadata(partial_path(&whisper_path(models_dir)))
        .map(|m| m.len())
        .unwrap_or(0)
}

pub fn selected_id(store: &Store, models_dir: &Path) -> Result<&'static str, StoreError> {
    let chosen = store.setting(TRANSCRIPTION_MODEL)?;
    Ok(
        if chosen.as_deref() == Some(WHISPER_TURBO.id) && whisper_installed(models_dir) {
            WHISPER_TURBO.id
        } else {
            WHISTLE_ID
        },
    )
}

pub fn selected_engine(store: &Store, models_dir: &Path) -> Result<Engine, StoreError> {
    Ok(match selected_id(store, models_dir)? {
        id if id == WHISPER_TURBO.id => Engine::Whisper(Arc::new(whisper_path(models_dir))),
        _ => Engine::Whistle,
    })
}

pub fn select(store: &Store, models_dir: &Path, id: &str) -> Result<(), SelectError> {
    let value = match id {
        WHISTLE_ID => None,
        id if id == WHISPER_TURBO.id => {
            if !whisper_installed(models_dir) {
                return Err(SelectError::NotInstalled(WHISPER_TURBO.display_name));
            }
            Some(WHISPER_TURBO.id)
        }
        other => return Err(SelectError::Unknown(other.to_owned())),
    };
    Ok(store.set_setting(TRANSCRIPTION_MODEL, value)?)
}

pub fn remove_whisper(store: &Store, models_dir: &Path) -> Result<(), RemoveError> {
    store.set_setting(TRANSCRIPTION_MODEL, None)?;
    let path = whisper_path(models_dir);
    for file in [partial_path(&path), path] {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
