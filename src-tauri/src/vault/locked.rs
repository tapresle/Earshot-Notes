use std::io;

use super::keeper::{KeeperError, KeySlot};
use super::key::{DatabaseKey, RecoveryKeyError};
use super::open::DATABASE_FILE;
use super::place::Place;
use super::set_aside::{LOCKED_PREFIX, MOVING, RECORDINGS_DIR};
use crate::recordings::dir_size;
use crate::store::encrypted::connect_existing;
use crate::store::merge::UnfinishedRestore;
use crate::store::{Store, StoreError};

const DATE_LENGTH: usize = "2026-12-26".len();

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedMeetings {
    pub name: String,
    pub date: String,
    pub size_bytes: u64,
    pub needs_recovery_key: bool,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub meetings: usize,
    pub audio_moved: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum LockedError {
    #[error("those locked meetings don't exist")]
    NotFound,
    #[error("enter the recovery key of these meetings")]
    NeedsRecoveryKey,
    #[error(transparent)]
    RecoveryKey(#[from] RecoveryKeyError),
    #[error("this recovery key is for a different database")]
    OtherDatabase,
    #[error("the key can't be read right now: {0}")]
    Key(#[from] KeeperError),
    #[error("the locked meetings couldn't be moved or deleted: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Store(StoreError),
}

pub fn list(place: &Place, store: &Store) -> Result<Vec<LockedMeetings>, LockedError> {
    let restored = store.unfinished_restores()?;
    let mut locked = Vec::new();
    for entry in std::fs::read_dir(&place.dir)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let Some(date) = name.strip_prefix(LOCKED_PREFIX) else {
            continue;
        };
        let finished = !name.ends_with(MOVING);
        let still_locked = !restored.iter().any(|restore| restore.folder == name);
        if path.is_dir() && finished && still_locked {
            locked.push(LockedMeetings {
                date: date.chars().take(DATE_LENGTH).collect(),
                size_bytes: dir_size(&path)?,
                needs_recovery_key: !saved_key_opens(place, &name),
                name: name.into_owned(),
            });
        }
    }
    locked.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(locked)
}

fn saved_key_opens(place: &Place, name: &str) -> bool {
    let saved = place.keeper.read(&KeySlot::Locked(name.to_owned()));
    matches!(saved, Ok(Some(key)) if connect_existing(&place.dir.join(name).join(DATABASE_FILE), &key).is_ok())
}

pub fn restore(
    place: &Place,
    store: &Store,
    name: &str,
    typed: Option<&str>,
) -> Result<Restored, LockedError> {
    require_listed(place, store, name)?;
    let key = match typed {
        Some(typed) => DatabaseKey::from_recovery_key(typed)?,
        None => place
            .keeper
            .read(&KeySlot::Locked(name.to_owned()))?
            .ok_or(LockedError::NeedsRecoveryKey)?,
    };
    let database = place.dir.join(name).join(DATABASE_FILE);
    let merged = store.merge(&database, &key, name)?;
    let mut audio_moved = true;
    for restore in std::iter::once(&merged.restore).chain(&merged.carried) {
        if let Err(error) = finish_restore(place, store, restore) {
            log::error!("couldn't move the audio of restored meetings: {error}");
            audio_moved = false;
        }
    }
    Ok(Restored {
        meetings: merged.meetings,
        audio_moved,
    })
}

pub fn finish_restores(place: &Place, store: &Store) -> Result<(), LockedError> {
    let mut first_error = None;
    for restore in store.unfinished_restores()? {
        if let Err(error) = finish_restore(place, store, &restore) {
            log::error!("couldn't move the audio of restored meetings: {error}");
            first_error = first_error.or(Some(error));
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn finish_restore(
    place: &Place,
    store: &Store,
    restore: &UnfinishedRestore,
) -> Result<(), LockedError> {
    move_audio(place, store, restore)?;
    store.write_to_disk()?;
    remove_folder(place, &restore.folder)?;
    store.finish_restore(restore)?;
    Ok(())
}

fn move_audio(
    place: &Place,
    store: &Store,
    restore: &UnfinishedRestore,
) -> Result<(), LockedError> {
    let from = place.dir.join(&restore.folder).join(RECORDINGS_DIR);
    let to = place.dir.join(RECORDINGS_DIR);
    let entries = match std::fs::read_dir(&from) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    std::fs::create_dir_all(&to)?;
    for entry in entries {
        let entry = entry?;
        let Ok(old_id) = entry.file_name().to_string_lossy().parse::<i64>() else {
            continue;
        };
        let new_id = old_id + restore.meeting_offset;
        if !store.meeting_exists(new_id)? {
            continue;
        }
        std::fs::rename(entry.path(), to.join(new_id.to_string()))?;
    }
    Ok(())
}

pub fn delete(place: &Place, store: &Store, name: &str) -> Result<(), LockedError> {
    require_listed(place, store, name)?;
    remove_folder(place, name)
}

fn remove_folder(place: &Place, name: &str) -> Result<(), LockedError> {
    match std::fs::remove_dir_all(place.dir.join(name)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    Ok(place.keeper.delete(&KeySlot::Locked(name.to_owned()))?)
}

fn require_listed(place: &Place, store: &Store, name: &str) -> Result<(), LockedError> {
    if list(place, store)?.iter().any(|locked| locked.name == name) {
        Ok(())
    } else {
        Err(LockedError::NotFound)
    }
}

impl From<StoreError> for LockedError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::KeyDoesNotOpen => LockedError::OtherDatabase,
            error => LockedError::Store(error),
        }
    }
}

#[cfg(test)]
mod tests;
