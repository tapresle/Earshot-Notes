use std::sync::Arc;

use macos_audio::{OwnerCheck, confirm_owner};
use tauri::{AppHandle, State};

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::recording::Recorder;
use crate::startup::{open_meetings, show_status};
use crate::store::Store;
use crate::store::settings::RECOVERY_KEY_SAVED;
use crate::vault::keeper::{KeeperError, KeySlot};
use crate::vault::locked::{self, LockedError, LockedMeetings, Restored};
use crate::vault::open::{ContinueError, UnlockError, continue_without_meetings, unlock};
use crate::vault::state::{Status, Vault};

const SHOW_KEY_REASON: &str = "show your recovery key";

impl From<UnlockError> for CommandError {
    fn from(error: UnlockError) -> Self {
        let message = error.to_string();
        let kind = match error {
            UnlockError::RecoveryKey(_) | UnlockError::OtherDatabase => ErrorKind::Invalid,
            UnlockError::Key(_) => ErrorKind::Unavailable,
            UnlockError::Store(store) => return store.into(),
        };
        Self { kind, message }
    }
}

impl From<ContinueError> for CommandError {
    fn from(error: ContinueError) -> Self {
        Self {
            kind: match error {
                ContinueError::NotLocked => ErrorKind::Conflict,
                ContinueError::Key(_) | ContinueError::SetAside(_) => ErrorKind::Unavailable,
            },
            message: error.to_string(),
        }
    }
}

impl From<KeeperError> for CommandError {
    fn from(error: KeeperError) -> Self {
        Self {
            kind: ErrorKind::Unavailable,
            message: error.to_string(),
        }
    }
}

impl From<LockedError> for CommandError {
    fn from(error: LockedError) -> Self {
        let message = error.to_string();
        let kind = match error {
            LockedError::NeedsRecoveryKey
            | LockedError::RecoveryKey(_)
            | LockedError::OtherDatabase => ErrorKind::Invalid,
            LockedError::NotFound => ErrorKind::Conflict,
            LockedError::Key(_) | LockedError::Io(_) => ErrorKind::Unavailable,
            LockedError::Store(store) => return store.into(),
        };
        Self { kind, message }
    }
}

fn require_locked(vault: &Vault) -> CommandResult<()> {
    if vault.is_locked() {
        Ok(())
    } else {
        Err(ContinueError::NotLocked.into())
    }
}

fn status_after(error: &ContinueError) -> Option<Status> {
    match error {
        ContinueError::SetAside(error) => Some(Status::Failed {
            message: error.to_string(),
        }),
        ContinueError::NotLocked | ContinueError::Key(_) => None,
    }
}

fn stop_after_a_failed_move(app: &AppHandle, error: &ContinueError) {
    log::error!("couldn't continue without the meetings: {error}");
    if let Some(status) = status_after(error) {
        show_status(app, status);
    }
}

fn try_again(app: &AppHandle, vault: &Vault) {
    if vault.begin_again() {
        open_meetings(app);
    }
}

fn current_recovery_key(vault: &Vault) -> CommandResult<String> {
    let key = vault.place.keeper.read(&KeySlot::Current)?;
    key.map(|key| key.recovery_key())
        .ok_or_else(|| CommandError {
            kind: ErrorKind::Unavailable,
            message: "there's no saved key on this Mac".into(),
        })
}

fn recovery_key_to_save_in(store: &Store, vault: &Vault) -> CommandResult<Option<String>> {
    if store.switch(RECOVERY_KEY_SAVED)? {
        return Ok(None);
    }
    current_recovery_key(vault).map(Some)
}

fn recovery_key_after(check: OwnerCheck, vault: &Vault) -> CommandResult<Option<String>> {
    match check {
        OwnerCheck::Confirmed => current_recovery_key(vault).map(Some),
        OwnerCheck::Declined => Ok(None),
        OwnerCheck::Unavailable => Err(CommandError {
            kind: ErrorKind::Unavailable,
            message: "set a password for your Mac account to see the recovery key".into(),
        }),
    }
}

#[tauri::command]
pub fn vault_status(vault: State<'_, Arc<Vault>>) -> Status {
    vault.status()
}

#[tauri::command]
pub fn open_vault(app: AppHandle, vault: State<'_, Arc<Vault>>) {
    try_again(&app, &vault);
}

#[tauri::command]
pub async fn unlock_vault(
    app: AppHandle,
    vault: State<'_, Arc<Vault>>,
    recovery_key: String,
) -> CommandResult<()> {
    let vault = Arc::clone(&vault);
    blocking(move || {
        let _change = vault.change_alone();
        require_locked(&vault)?;
        unlock(&vault.place, &recovery_key)?;
        try_again(&app, &vault);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_vault_aside(app: AppHandle, vault: State<'_, Arc<Vault>>) -> CommandResult<()> {
    let vault = Arc::clone(&vault);
    blocking(move || {
        let _change = vault.change_alone();
        require_locked(&vault)?;
        let today = jiff::ZonedDateTime::now().date().to_string();
        continue_without_meetings(&vault.place, &today)
            .inspect_err(|error| stop_after_a_failed_move(&app, error))?;
        log::info!("set a locked meeting database aside");
        try_again(&app, &vault);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn recovery_key_to_save(
    store: State<'_, Arc<Store>>,
    vault: State<'_, Arc<Vault>>,
) -> CommandResult<Option<String>> {
    let (store, vault) = (Arc::clone(&store), Arc::clone(&vault));
    blocking(move || recovery_key_to_save_in(&store, &vault)).await
}

#[tauri::command]
pub async fn confirm_recovery_key_saved(store: State<'_, Arc<Store>>) -> CommandResult<()> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.set_switch(RECOVERY_KEY_SAVED, true)?)).await
}

#[tauri::command]
pub async fn show_recovery_key(vault: State<'_, Arc<Vault>>) -> CommandResult<Option<String>> {
    let vault = Arc::clone(&vault);
    blocking(move || recovery_key_after(confirm_owner(SHOW_KEY_REASON), &vault)).await
}

fn require_no_recording(recorder: &Recorder) -> CommandResult<()> {
    if recorder.active_meeting().is_some() {
        return Err(CommandError {
            kind: ErrorKind::Conflict,
            message: "stop recording to restore meetings".into(),
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn locked_meetings(
    store: State<'_, Arc<Store>>,
    vault: State<'_, Arc<Vault>>,
) -> CommandResult<Vec<LockedMeetings>> {
    let (store, vault) = (Arc::clone(&store), Arc::clone(&vault));
    blocking(move || Ok(locked::list(&vault.place, &store)?)).await
}

#[tauri::command]
pub async fn restore_locked_meetings(
    store: State<'_, Arc<Store>>,
    vault: State<'_, Arc<Vault>>,
    recorder: State<'_, Arc<Recorder>>,
    name: String,
    recovery_key: Option<String>,
) -> CommandResult<Restored> {
    let (store, vault) = (Arc::clone(&store), Arc::clone(&vault));
    let recorder = Arc::clone(&recorder);
    blocking(move || {
        require_no_recording(&recorder)?;
        restore_in(&vault, &store, &name, recovery_key.as_deref())
    })
    .await
}

fn restore_in(
    vault: &Vault,
    store: &Store,
    name: &str,
    typed: Option<&str>,
) -> CommandResult<Restored> {
    let _change = vault.change_alone();
    let restored = locked::restore(&vault.place, store, name, typed)?;
    log::info!("restored {} locked meetings", restored.meetings);
    Ok(restored)
}

#[tauri::command]
pub async fn delete_locked_meetings(
    store: State<'_, Arc<Store>>,
    vault: State<'_, Arc<Vault>>,
    name: String,
) -> CommandResult<()> {
    let (store, vault) = (Arc::clone(&store), Arc::clone(&vault));
    blocking(move || {
        let _change = vault.change_alone();
        locked::delete(&vault.place, &store, &name)?;
        log::info!("deleted locked meetings");
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
