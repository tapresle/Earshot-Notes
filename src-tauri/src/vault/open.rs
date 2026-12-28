use std::io;
use std::path::Path;

use super::convert::{ConvertError, convert};
use super::database_file::DatabaseFile;
use super::found_models;
use super::keeper::{KeeperError, KeySlot, save_and_check};
use super::key::{DatabaseKey, RecoveryKeyError};
use super::locked::finish_restores;
use super::place::Place;
use super::set_aside::{SetAsideError, finish_moves, set_aside};
use crate::models::unfinished_copies;
use crate::store::{Store, StoreError, encrypted};

pub const DATABASE_FILE: &str = "earshot.db";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LockedReason {
    NoKey,
    KeyDoesNotOpen,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the meeting database is locked")]
    Locked(LockedReason),
    #[error("the key for your meetings can't be read right now: {0}")]
    Key(#[from] KeeperError),
    #[error(transparent)]
    Convert(#[from] ConvertError),
    #[error(transparent)]
    SetAside(#[from] SetAsideError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the folder for your meetings can't be used: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum UnlockError {
    #[error(transparent)]
    RecoveryKey(#[from] RecoveryKeyError),
    #[error("this recovery key is for a different database")]
    OtherDatabase,
    #[error("the key couldn't be saved on this Mac: {0}")]
    Key(#[from] KeeperError),
    #[error(transparent)]
    Store(StoreError),
}

#[derive(Debug, thiserror::Error)]
pub enum ContinueError {
    #[error("the meeting database isn't locked")]
    NotLocked,
    #[error("the key for your meetings can't be read right now: {0}")]
    Key(#[from] KeeperError),
    #[error(transparent)]
    SetAside(#[from] SetAsideError),
}

pub fn open(place: &Place, on_converting: &dyn Fn()) -> Result<Store, OpenError> {
    std::fs::create_dir_all(&place.dir)?;
    finish_moves(&place.dir, &*place.keeper)?;
    let database = place.dir.join(DATABASE_FILE);
    let file = DatabaseFile::read(&database)?;
    let store = match (file, place.keeper.read(&KeySlot::Current)?) {
        (DatabaseFile::Missing, key) => create(place, &database, key)?,
        (DatabaseFile::Unencrypted, key) => {
            let key = key.map_or_else(|| make_key(place), Ok)?;
            on_converting();
            convert(&database, &key)?;
            Store::open(&database, &key)?
        }
        (DatabaseFile::Encrypted, None) => return Err(OpenError::Locked(LockedReason::NoKey)),
        (DatabaseFile::Encrypted, Some(key)) => {
            Store::open(&database, &key).map_err(locked_when_the_key_does_not_open)?
        }
    };
    found_models::find_moved(&store, &place.models_dir())?;
    if let Err(error) = unfinished_copies::delete_all(&place.models_dir(), &store) {
        log::warn!("couldn't delete unfinished copies of models: {error}");
    }
    if let Err(error) = finish_restores(place, &store) {
        log::error!("couldn't move the audio of restored meetings: {error}");
    }
    Ok(store)
}

fn create(
    place: &Place,
    database: &Path,
    saved_key: Option<DatabaseKey>,
) -> Result<Store, OpenError> {
    let key = saved_key.map_or_else(|| make_key(place), Ok)?;
    let store = Store::open(database, &key)?;
    if let Some(installed) = &place.installed_models
        && let Err(error) = found_models::copy_downloads(installed, &place.models_dir())
    {
        log::warn!("couldn't copy the models of the installed app: {error}");
    }
    Ok(store)
}

fn make_key(place: &Place) -> Result<DatabaseKey, OpenError> {
    let key = DatabaseKey::generate()?;
    save_and_check(&*place.keeper, &KeySlot::Current, &key)?;
    Ok(key)
}

fn locked_when_the_key_does_not_open(error: StoreError) -> OpenError {
    match error {
        StoreError::KeyDoesNotOpen => OpenError::Locked(LockedReason::KeyDoesNotOpen),
        error => error.into(),
    }
}

pub fn unlock(place: &Place, typed: &str) -> Result<(), UnlockError> {
    let key = DatabaseKey::from_recovery_key(typed)?;
    encrypted::connect_existing(&place.dir.join(DATABASE_FILE), &key).map_err(
        |error| match error {
            StoreError::KeyDoesNotOpen => UnlockError::OtherDatabase,
            error => UnlockError::Store(error),
        },
    )?;
    save_and_check(&*place.keeper, &KeySlot::Current, &key)?;
    Ok(())
}

pub fn continue_without_meetings(place: &Place, date: &str) -> Result<(), ContinueError> {
    if !is_locked(place)? {
        return Err(ContinueError::NotLocked);
    }
    set_aside(&place.dir, &*place.keeper, date)?;
    Ok(())
}

fn is_locked(place: &Place) -> Result<bool, KeeperError> {
    let database = place.dir.join(DATABASE_FILE);
    if !matches!(DatabaseFile::read(&database), Ok(DatabaseFile::Encrypted)) {
        return Ok(false);
    }
    Ok(match place.keeper.read(&KeySlot::Current)? {
        None => true,
        Some(key) => matches!(
            encrypted::connect_existing(&database, &key),
            Err(StoreError::KeyDoesNotOpen)
        ),
    })
}

#[cfg(test)]
mod tests;
