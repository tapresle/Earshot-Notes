use std::path::Path;
use std::sync::Arc;

use macos_audio::{OwnerCheck, confirm_owner};
use serde::Serialize;
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::mcp::setup::{Setup, runs_from_a_temporary_folder};
use crate::store::Store;
use crate::store::settings::LET_AI_APPS_READ;
use crate::vault::keeper::KeyKeeper;
use crate::vault::state::Vault;

const TURN_ON_REASON: &str = "let AI apps read your meetings";

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum AiAccess {
    Off,
    OnFromTemporaryFolder,
    On { setup: Setup },
}

fn lets_ai_apps_read(store: &Store, keeper: &dyn KeyKeeper) -> CommandResult<bool> {
    if store.switch(LET_AI_APPS_READ)? {
        return Ok(keeper.allows_ai_apps()?);
    }
    if let Err(error) = keeper.allow_ai_apps(false) {
        log::warn!("couldn't remove the permission for AI apps: {error}");
    }
    Ok(false)
}

fn set_ai_access_in(
    store: &Store,
    keeper: &dyn KeyKeeper,
    enabled: bool,
    confirm: impl FnOnce() -> OwnerCheck,
) -> CommandResult<bool> {
    if enabled {
        match confirm() {
            OwnerCheck::Confirmed => {}
            OwnerCheck::Declined => return lets_ai_apps_read(store, keeper),
            OwnerCheck::Unavailable => return Err(no_mac_password()),
        }
    }
    if enabled {
        keeper.allow_ai_apps(true)?;
        store.set_switch(LET_AI_APPS_READ, true)?;
    } else {
        let setting = store.set_switch(LET_AI_APPS_READ, false);
        let permission = keeper.allow_ai_apps(false);
        setting?;
        permission?;
    }
    log::info!(
        "access for AI apps turned {}",
        if enabled { "on" } else { "off" }
    );
    lets_ai_apps_read(store, keeper)
}

fn no_mac_password() -> CommandError {
    CommandError {
        kind: ErrorKind::Unavailable,
        message: "set a password for your Mac account to let AI apps read your meetings".into(),
    }
}

fn access_for(on: bool, program: &Path) -> AiAccess {
    if !on {
        AiAccess::Off
    } else if runs_from_a_temporary_folder(program) {
        AiAccess::OnFromTemporaryFolder
    } else {
        AiAccess::On {
            setup: Setup::new(&program.to_string_lossy()),
        }
    }
}

fn describe(on: bool) -> CommandResult<AiAccess> {
    let program = std::env::current_exe().map_err(|error| CommandError {
        kind: ErrorKind::Internal,
        message: format!("couldn't find where Earshot Notes is installed: {error}"),
    })?;
    Ok(access_for(on, &program))
}

#[tauri::command]
pub async fn ai_access(
    store: State<'_, Arc<Store>>,
    vault: State<'_, Arc<Vault>>,
) -> CommandResult<AiAccess> {
    let (store, keeper) = (Arc::clone(&store), Arc::clone(&vault.place.keeper));
    blocking(move || describe(lets_ai_apps_read(&store, &*keeper)?)).await
}

#[tauri::command]
pub async fn set_ai_access(
    store: State<'_, Arc<Store>>,
    vault: State<'_, Arc<Vault>>,
    enabled: bool,
) -> CommandResult<AiAccess> {
    let (store, keeper) = (Arc::clone(&store), Arc::clone(&vault.place.keeper));
    blocking(move || {
        describe(set_ai_access_in(&store, &*keeper, enabled, || {
            confirm_owner(TURN_ON_REASON)
        })?)
    })
    .await
}

#[cfg(test)]
mod tests;
