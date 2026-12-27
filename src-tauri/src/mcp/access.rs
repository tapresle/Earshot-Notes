use crate::store::settings::LET_AI_APPS_READ;
use crate::store::{Store, StoreError};
use crate::vault::database_file::DatabaseFile;
use crate::vault::keeper::{KeeperError, KeySlot};
use crate::vault::open::DATABASE_FILE;
use crate::vault::place::Place;

#[derive(Debug, thiserror::Error)]
pub(super) enum AccessError {
    #[error(
        "Access for AI apps is off in Earshot Notes. The person can turn it on in Earshot Notes: Settings, then \"Let AI apps read your meetings\"."
    )]
    Off,
    #[error("Earshot Notes has no meetings here yet. Open Earshot Notes once, then try again.")]
    NoDatabase,
    #[error(
        "Earshot Notes must update its meetings first. Open Earshot Notes once, then try again."
    )]
    NeedsTheApp,
    #[error(
        "Earshot Notes was updated while this connection was open. Restart this AI app, then try again."
    )]
    NeedsARestart,
    #[error("The meetings are locked. Open Earshot Notes and follow the steps that it shows.")]
    Locked,
    #[error(
        "The key for the meetings can't be read right now ({0}). Unlock the Mac, open Earshot Notes, then try again."
    )]
    Key(KeeperError),
    #[error("The meetings can't be read right now. Try again. If that fails, open Earshot Notes.")]
    Unreadable,
}

pub(super) struct Access {
    place: Place,
}

impl Access {
    pub(super) fn new(place: Place) -> Self {
        Self { place }
    }

    pub(super) fn open(&self) -> Result<Store, AccessError> {
        let database = self.place.dir.join(DATABASE_FILE);
        match DatabaseFile::read(&database).map_err(|_| AccessError::Unreadable)? {
            DatabaseFile::Missing => return Err(AccessError::NoDatabase),
            DatabaseFile::Unencrypted => return Err(AccessError::NeedsTheApp),
            DatabaseFile::Encrypted => {}
        }
        let key = self
            .place
            .keeper
            .read(&KeySlot::Current)
            .map_err(AccessError::Key)?
            .ok_or(AccessError::Locked)?;
        let store = Store::open_read_only(&database, &key).map_err(from_store)?;
        let turned_on = store.switch(LET_AI_APPS_READ).map_err(from_store)?;
        if turned_on
            && self
                .place
                .keeper
                .allows_ai_apps()
                .map_err(AccessError::Key)?
        {
            Ok(store)
        } else {
            Err(AccessError::Off)
        }
    }
}

fn from_store(error: StoreError) -> AccessError {
    match error {
        StoreError::KeyDoesNotOpen => AccessError::Locked,
        StoreError::SchemaTooNew { .. } => AccessError::NeedsARestart,
        StoreError::SchemaTooOld { .. } => AccessError::NeedsTheApp,
        _ => AccessError::Unreadable,
    }
}

#[cfg(test)]
mod tests;
