use macos_audio::{Keychain, KeychainError};

use super::keeper::{KeeperError, KeyKeeper, KeySlot};
use super::key::DatabaseKey;

const AI_APPS_ACCOUNT: &str = "ai-apps-allowed";
const ALLOWED: [u8; 1] = [1];

pub struct KeychainKeeper(pub Keychain);

impl From<KeychainError> for KeeperError {
    fn from(KeychainError(status): KeychainError) -> Self {
        KeeperError::Keychain(status)
    }
}

fn account(slot: &KeySlot) -> &str {
    match slot {
        KeySlot::Current => "database-key",
        KeySlot::Locked(folder) => folder,
    }
}

impl KeyKeeper for KeychainKeeper {
    fn read(&self, slot: &KeySlot) -> Result<Option<DatabaseKey>, KeeperError> {
        Ok(self.0.read(account(slot))?.map(DatabaseKey::from_bytes))
    }

    fn save(&self, slot: &KeySlot, key: &DatabaseKey) -> Result<(), KeeperError> {
        Ok(self.0.save(account(slot), key.bytes())?)
    }

    fn delete(&self, slot: &KeySlot) -> Result<(), KeeperError> {
        Ok(self.0.delete(account(slot))?)
    }

    fn allows_ai_apps(&self) -> Result<bool, KeeperError> {
        Ok(self.0.read(AI_APPS_ACCOUNT)? == Some(ALLOWED))
    }

    fn allow_ai_apps(&self, allow: bool) -> Result<(), KeeperError> {
        if allow {
            Ok(self.0.save(AI_APPS_ACCOUNT, &ALLOWED)?)
        } else {
            Ok(self.0.delete(AI_APPS_ACCOUNT)?)
        }
    }
}
