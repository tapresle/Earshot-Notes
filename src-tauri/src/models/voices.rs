use std::path::{Path, PathBuf};

use super::VOICE_CAMPPLUS;
use super::download::partial_path;

pub fn voice_model_path(models_dir: &Path) -> PathBuf {
    models_dir.join(VOICE_CAMPPLUS.file_name)
}

pub fn voice_model_installed(models_dir: &Path) -> bool {
    voice_model_path(models_dir).is_file()
}

pub fn voice_model_partial_bytes(models_dir: &Path) -> u64 {
    std::fs::metadata(partial_path(&voice_model_path(models_dir)))
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
