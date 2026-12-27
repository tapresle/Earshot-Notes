use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use super::key::DatabaseKey;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeySlot {
    Current,
    Locked(String),
}

#[derive(Debug, thiserror::Error)]
pub enum KeeperError {
    #[error("the keychain returned error {0}")]
    Keychain(i32),
    #[error("the saved key is damaged")]
    Damaged,
    #[error("the key couldn't be saved")]
    NotSaved,
    #[error("the key file can't be used: {0}")]
    File(#[from] io::Error),
}

pub trait KeyKeeper: Send + Sync {
    fn read(&self, slot: &KeySlot) -> Result<Option<DatabaseKey>, KeeperError>;
    fn save(&self, slot: &KeySlot, key: &DatabaseKey) -> Result<(), KeeperError>;
    fn delete(&self, slot: &KeySlot) -> Result<(), KeeperError>;
    fn allows_ai_apps(&self) -> Result<bool, KeeperError>;
    fn allow_ai_apps(&self, allow: bool) -> Result<(), KeeperError>;
}

pub fn save_and_check(
    keeper: &dyn KeyKeeper,
    slot: &KeySlot,
    key: &DatabaseKey,
) -> Result<(), KeeperError> {
    keeper.save(slot, key)?;
    if keeper.read(slot)?.as_ref() == Some(key) {
        Ok(())
    } else {
        Err(KeeperError::NotSaved)
    }
}

const AI_APPS_FILE: &str = "ai-apps-allowed";

pub struct KeyFile {
    dir: PathBuf,
}

impl KeyFile {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, slot: &KeySlot) -> PathBuf {
        self.dir.join(match slot {
            KeySlot::Current => "database.key".to_owned(),
            KeySlot::Locked(folder) => format!("{folder}.key"),
        })
    }
}

impl KeyKeeper for KeyFile {
    fn read(&self, slot: &KeySlot) -> Result<Option<DatabaseKey>, KeeperError> {
        let text = match fs::read_to_string(self.path(slot)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            text => text?,
        };
        DatabaseKey::from_recovery_key(&text)
            .map(Some)
            .map_err(|_| KeeperError::Damaged)
    }

    fn save(&self, slot: &KeySlot, key: &DatabaseKey) -> Result<(), KeeperError> {
        let path = self.path(slot);
        let unfinished = path.with_extension("key.new");
        remove_if_present(&unfinished)?;
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&unfinished)?;
        file.write_all(key.recovery_key().as_bytes())?;
        file.sync_all()?;
        fs::rename(&unfinished, &path)?;
        Ok(())
    }

    fn delete(&self, slot: &KeySlot) -> Result<(), KeeperError> {
        Ok(remove_if_present(&self.path(slot))?)
    }

    fn allows_ai_apps(&self) -> Result<bool, KeeperError> {
        Ok(self.dir.join(AI_APPS_FILE).try_exists()?)
    }

    fn allow_ai_apps(&self, allow: bool) -> Result<(), KeeperError> {
        let file = self.dir.join(AI_APPS_FILE);
        if allow {
            Ok(fs::write(file, "")?)
        } else {
            Ok(remove_if_present(&file)?)
        }
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
