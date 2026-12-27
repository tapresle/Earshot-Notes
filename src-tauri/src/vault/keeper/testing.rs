use std::collections::HashMap;
use std::sync::Mutex;

use super::{DatabaseKey, KeeperError, KeyKeeper, KeySlot};

#[derive(Default)]
pub(crate) struct FakeKeeper {
    keys: Mutex<HashMap<KeySlot, DatabaseKey>>,
    loses_keys: bool,
    fails_with: Mutex<Option<i32>>,
    keeps_deleted_keys: Mutex<bool>,
    allows_ai_apps: Mutex<bool>,
}

impl FakeKeeper {
    pub(crate) fn holding(key: DatabaseKey) -> Self {
        let keeper = Self::default();
        keeper.keys.lock().unwrap().insert(KeySlot::Current, key);
        keeper
    }

    pub(crate) fn that_loses_keys() -> Self {
        Self {
            loses_keys: true,
            ..Self::default()
        }
    }

    pub(crate) fn fail_with(&self, status: Option<i32>) {
        *self.fails_with.lock().unwrap() = status;
    }

    pub(crate) fn fail_deletes(&self, fail: bool) {
        *self.keeps_deleted_keys.lock().unwrap() = fail;
    }

    fn check(&self) -> Result<(), KeeperError> {
        match *self.fails_with.lock().unwrap() {
            Some(status) => Err(KeeperError::Keychain(status)),
            None => Ok(()),
        }
    }
}

impl KeyKeeper for FakeKeeper {
    fn read(&self, slot: &KeySlot) -> Result<Option<DatabaseKey>, KeeperError> {
        self.check()?;
        Ok(self.keys.lock().unwrap().get(slot).cloned())
    }

    fn save(&self, slot: &KeySlot, key: &DatabaseKey) -> Result<(), KeeperError> {
        self.check()?;
        if !self.loses_keys {
            self.keys.lock().unwrap().insert(slot.clone(), key.clone());
        }
        Ok(())
    }

    fn delete(&self, slot: &KeySlot) -> Result<(), KeeperError> {
        self.check()?;
        if *self.keeps_deleted_keys.lock().unwrap() {
            return Err(KeeperError::Keychain(-25308));
        }
        self.keys.lock().unwrap().remove(slot);
        Ok(())
    }

    fn allows_ai_apps(&self) -> Result<bool, KeeperError> {
        self.check()?;
        Ok(*self.allows_ai_apps.lock().unwrap())
    }

    fn allow_ai_apps(&self, allow: bool) -> Result<(), KeeperError> {
        self.check()?;
        *self.allows_ai_apps.lock().unwrap() = allow;
        Ok(())
    }
}
