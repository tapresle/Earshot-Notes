use std::path::{Path, PathBuf};
use std::sync::Arc;

use macos_audio::Keychain;

use super::keeper::{KeyFile, KeyKeeper};
use super::keychain::KeychainKeeper;

const KEYCHAIN_SERVICE: &str = "com.tedpresley.earshot";

pub struct Place {
    pub dir: PathBuf,
    pub keeper: Arc<dyn KeyKeeper>,
    pub installed_models: Option<PathBuf>,
}

impl Place {
    pub fn new(installed_dir: &Path, keychain_group: Option<String>) -> Self {
        match keychain_group {
            Some(group) => Self {
                dir: installed_dir.to_path_buf(),
                keeper: Arc::new(KeychainKeeper(Keychain::new(
                    group,
                    KEYCHAIN_SERVICE.into(),
                ))),
                installed_models: None,
            },
            None => {
                let dir = development_dir(installed_dir);
                Self {
                    keeper: Arc::new(KeyFile::new(dir.clone())),
                    installed_models: Some(installed_dir.join("models")),
                    dir,
                }
            }
        }
    }

    pub fn models_dir(&self) -> PathBuf {
        self.dir.join("models")
    }
}

fn development_dir(installed_dir: &Path) -> PathBuf {
    let mut name = installed_dir.file_name().unwrap_or_default().to_os_string();
    name.push(".dev");
    installed_dir.with_file_name(name)
}

#[cfg(test)]
mod tests;
