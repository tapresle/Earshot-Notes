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
mod tests {
    use super::*;

    #[test]
    fn counts_the_model_as_installed_only_when_its_file_is_in_place() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!voice_model_installed(dir.path()));
        std::fs::write(partial_path(&voice_model_path(dir.path())), [0; 10]).unwrap();
        assert!(!voice_model_installed(dir.path()));
        assert_eq!(voice_model_partial_bytes(dir.path()), 10);
        std::fs::write(voice_model_path(dir.path()), [0; 4]).unwrap();
        assert!(voice_model_installed(dir.path()));
    }
}
