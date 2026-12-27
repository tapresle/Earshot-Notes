use std::sync::Arc;

use macos_audio::{OwnerCheck, confirm_owner};
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::store::Store;
use crate::store::settings::LET_AI_APPS_READ;

const TURN_ON_REASON: &str = "let AI apps read your meetings";

fn set_ai_access_in(
    store: &Store,
    enabled: bool,
    confirm: impl FnOnce() -> OwnerCheck,
) -> CommandResult<bool> {
    if enabled {
        match confirm() {
            OwnerCheck::Confirmed => {}
            OwnerCheck::Declined => return Ok(store.switch(LET_AI_APPS_READ)?),
            OwnerCheck::Unavailable => return Err(no_mac_password()),
        }
    }
    store.set_switch(LET_AI_APPS_READ, enabled)?;
    log::info!(
        "access for AI apps turned {}",
        if enabled { "on" } else { "off" }
    );
    Ok(enabled)
}

fn no_mac_password() -> CommandError {
    CommandError {
        kind: ErrorKind::Unavailable,
        message: "set a password for your Mac account to let AI apps read your meetings".into(),
    }
}

#[tauri::command]
pub async fn ai_access(store: State<'_, Arc<Store>>) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || Ok(store.switch(LET_AI_APPS_READ)?)).await
}

#[tauri::command]
pub async fn set_ai_access(store: State<'_, Arc<Store>>, enabled: bool) -> CommandResult<bool> {
    let store = Arc::clone(&store);
    blocking(move || set_ai_access_in(&store, enabled, || confirm_owner(TURN_ON_REASON))).await
}

#[cfg(test)]
mod tests;
